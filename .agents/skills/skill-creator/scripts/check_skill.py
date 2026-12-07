#!/usr/bin/env python3
"""Check project skills against the Agent Skills specification and Ingenious rules.

Usage: check_skill.py [<name> ...]   (no name checks every skill)

Spec rules (https://agentskills.io/specification) and Ingenious rules
(docs/agent-skills/standards.md) are both checked; every message is
explained in docs/agent-skills/validation.md. Errors fail (exit 1);
warnings are advice and do not fail.

The frontmatter parser accepts a strict subset of YAML (top-level keys,
plain/quoted/block scalars and a one-level `metadata` map) so the check needs
only the Python standard library. It rejects constructs that look like valid
YAML scalar types — booleans, numbers, dates, sexagesimal — so that
plain-scalar values in that subset are unambiguously strings.  Anything
outside the subset is reported as an error rather than silently accepted.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Union

# Fields the Agent Skills specification defines. Any other top-level key fails.
SPEC_FIELDS = ("name", "description", "license", "compatibility", "metadata", "allowed-tools")
REQUIRED_FIELDS = ("name", "description")

NAME_MAX = 64
DESCRIPTION_MAX = 1024
COMPATIBILITY_MAX = 500
BODY_LINES_MAX = 500  # spec: keep SKILL.md under 500 lines
BODY_TOKENS_MAX = 5000  # spec: < 5000 tokens recommended; estimated as chars / 4

# Lowercase letters, digits and single hyphens; no leading, trailing or double hyphen.
NAME_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")

# Built-in agent commands and bundled skills a project skill must not shadow.
RESERVED = {
    "init", "review", "code-review", "security-review", "simplify", "loop",
    "schedule", "run", "compact", "clear", "config", "memory", "help",
    "agents", "hooks", "mcp", "model", "status", "doctor", "cost",
    "resume", "login", "logout", "plugin", "skills", "context", "export",
    "permissions",
}

# Plain YAML scalars that a YAML parser would not read as a string (YAML 1.1 & 1.2).
NON_STRING_PLAIN = re.compile(
    r"^(?:~|null|Null|NULL|true|True|TRUE|false|False|FALSE|yes|Yes|YES|no|No|NO"
    r"|on|On|ON|off|Off|OFF"
    r"|[-+]?(?:\d[\d_]*)(?:\.\d*)?(?:[eE][-+]?\d+)?"  # integer / float
    r"|[-+]?\.\d+"                                      # float starting with .
    r"|0x[0-9a-fA-F]+"                                  # hexadecimal
    r"|0o[0-7]+"                                        # octal
    r"|0b[01]+"                                         # binary (YAML 1.1)
    r"|[-+]?\.(?:inf|Inf|INF)"                          # infinity
    r"|\.(?:nan|NaN|NAN)"                               # NaN
    r"|[0-9]{4}-[0-9]{1,2}-[0-9]{1,2}"                 # date (YAML 1.1)
    r"|\d+:[0-5]?[0-9](?::[0-5]?[0-9])?"               # sexagesimal (YAML 1.1)
    r")$"
)

Value = Union[str, Dict[str, str]]


class FrontmatterError(ValueError):
    """The frontmatter is missing or outside the YAML subset this checker reads."""


# --------------------------------------------------------------------------
# Frontmatter parsing
# --------------------------------------------------------------------------

def split_frontmatter(text: str) -> Tuple[List[str], str]:
    """Return the frontmatter lines and the body. Raise if there is no frontmatter."""
    # Normalise CRLF so the parser never sees bare \r.
    lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    if not lines or lines[0].rstrip() != "---":
        raise FrontmatterError("SKILL.md must start with a '---' frontmatter line")
    for i in range(1, len(lines)):
        if lines[i].rstrip() == "---":
            return lines[1:i], "\n".join(lines[i + 1:])
    raise FrontmatterError("frontmatter has no closing '---' line")


def _plain_scalar(raw: str, where: str) -> str:
    """Validate a plain (unquoted) scalar and return it."""
    value = raw.strip()
    if value == "-":
        raise FrontmatterError(f"{where}: bare '-' is a list indicator; quote the value")
    if value[:1] in set("[]{}>|*&!%@`#,") or value[:2] in ("- ", "? ", ": "):
        raise FrontmatterError(f"{where}: value starts with '{value[0]}'; quote it")
    if ": " in value or value.endswith(":"):
        raise FrontmatterError(f"{where}: unquoted value contains ': '; quote it or use '>'")
    if re.search(r"[ \t]#", value):
        raise FrontmatterError(f"{where}: unquoted value contains ' #' (a YAML comment); quote it")
    return value


def _quoted_scalar(raw: str, where: str) -> str:
    """Parse a single-line single- or double-quoted scalar."""
    value = raw.strip()
    quote = value[0]
    if len(value) < 2 or value[-1] != quote:
        raise FrontmatterError(f"{where}: quoted value must open and close on one line")
    inner = value[1:-1]
    if quote == "'":
        if re.search(r"(?<!')'(?!')", inner.replace("''", "")):
            raise FrontmatterError(f"{where}: stray ' inside single-quoted value; write ''")
        return inner.replace("''", "'")
    escapes = {"\\": "\\", '"': '"', "n": "\n", "t": "\t", "/": "/", "0": "\0"}
    out, i = [], 0
    while i < len(inner):
        ch = inner[i]
        if ch == '"':
            raise FrontmatterError(f'{where}: stray " inside double-quoted value; write \\"')
        if ch == "\\":
            nxt = inner[i + 1:i + 2]
            if nxt not in escapes:
                raise FrontmatterError(f"{where}: unsupported escape '\\{nxt}'")
            out.append(escapes[nxt])
            i += 2
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def _block_scalar(indicator: str, block: List[str], where: str) -> str:
    """Fold ('>') or keep ('|') an indented block scalar, honouring '-' chomping."""
    if indicator not in (">", ">-", "|", "|-"):
        raise FrontmatterError(f"{where}: block indicator '{indicator}' not supported; use > or |")
    content = [ln for ln in block if ln.strip()]
    if not content:
        raise FrontmatterError(f"{where}: block scalar is empty")
    indent = min(len(ln) - len(ln.lstrip(" ")) for ln in content)
    lines = [ln[indent:] if ln.strip() else "" for ln in block]
    while lines and lines[-1] == "":
        lines.pop()
    if indicator.startswith("|"):
        text = "\n".join(lines)
    else:
        paragraphs, current = [], []
        for ln in lines:
            if ln == "":
                paragraphs.append(" ".join(current))
                current = []
            else:
                current.append(ln)
        paragraphs.append(" ".join(current))
        text = "\n".join(paragraphs)
    return text if indicator.endswith("-") else text + "\n"


def _scalar(first: str, continuation: List[str], where: str) -> str:
    """Read the scalar that starts with `first` and may continue on indented lines."""
    first = first.strip()
    if first in (">", ">-", "|", "|-") or first[:1] in (">", "|"):
        return _block_scalar(first, continuation, where)
    if first[:1] in ("'", '"'):
        if any(ln.strip() for ln in continuation):
            raise FrontmatterError(f"{where}: quoted value must open and close on one line")
        return _quoted_scalar(first, where)
    parts = [_plain_scalar(first, where)]
    parts += [_plain_scalar(ln, where) for ln in continuation if ln.strip()]
    return " ".join(parts)


def parse_frontmatter(lines: List[str]) -> Dict[str, Value]:
    """Parse frontmatter lines into a dict. Raise FrontmatterError outside the subset."""
    data: Dict[str, Value] = {}
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip() or line.lstrip().startswith("#"):
            i += 1
            continue
        if "\t" in line[: len(line) - len(line.lstrip())]:
            raise FrontmatterError(f"line {i + 2}: tab indentation is not allowed in YAML")
        if line[0] == " ":
            raise FrontmatterError(f"line {i + 2}: unexpected indentation")
        match = re.match(r"^([A-Za-z0-9_-]+):(?:[ ]+(.*))?$", line.rstrip())
        if not match:
            raise FrontmatterError(f"line {i + 2}: expected 'key: value', got {line.strip()!r}")
        key, first = match.group(1), (match.group(2) or "").strip()
        if key in data:
            raise FrontmatterError(f"line {i + 2}: duplicate key '{key}'")
        j = i + 1
        while j < len(lines) and (not lines[j].strip() or lines[j][0] == " "):
            j += 1
        block = lines[i + 1:j]
        while block and not block[-1].strip():
            block.pop()
        where = f"'{key}'"
        if first and not first.startswith("#"):
            data[key] = _scalar(first, block, where)
        elif not any(ln.strip() for ln in block):
            raise FrontmatterError(f"{where}: value is empty")
        elif all(ln.strip().startswith("- ") or ln.strip() == "-" for ln in block if ln.strip()):
            raise FrontmatterError(f"{where}: lists are not allowed; the spec fields are strings")
        else:
            mapping: Dict[str, str] = {}
            meta_indent: Optional[int] = None
            for ln in block:
                if not ln.strip():
                    continue
                this_indent = len(ln) - len(ln.lstrip())
                if meta_indent is None:
                    meta_indent = this_indent
                elif this_indent != meta_indent:
                    raise FrontmatterError(
                        f"{where}: metadata key indentation is inconsistent "
                        f"(expected {meta_indent} spaces, got {this_indent})"
                    )
                sub = re.match(r"^ +([A-Za-z0-9_.-]+):[ ]+(.+)$", ln.rstrip())
                if not sub:
                    raise FrontmatterError(f"{where}: expected '  key: value' lines, got {ln.strip()!r}")
                sub_key, sub_raw = sub.group(1), sub.group(2)
                sub_where = f"'{key}.{sub_key}'"
                if sub_key in mapping:
                    raise FrontmatterError(f"{sub_where}: duplicate key")
                if sub_raw[:1] not in ("'", '"') and NON_STRING_PLAIN.match(sub_raw.strip()):
                    raise FrontmatterError(f"{sub_where}: '{sub_raw.strip()}' is not a string; quote it")
                mapping[sub_key] = _scalar(sub_raw, [], sub_where)
            data[key] = mapping
        if isinstance(data[key], str) and first[:1] not in ("'", '"', ">", "|") \
                and NON_STRING_PLAIN.match(str(data[key])):
            raise FrontmatterError(f"{where}: '{data[key]}' is not a string; quote it")
        i = j
    return data


# --------------------------------------------------------------------------
# Link extraction
# --------------------------------------------------------------------------

LINK_RE = re.compile(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")


def relative_links(markdown: str) -> List[Tuple[int, str]]:
    """Return (line number, target) for relative Markdown links outside code."""
    found, in_fence = [], False
    for number, line in enumerate(markdown.split("\n"), 1):
        if line.lstrip().startswith(("```", "~~~")):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        line = re.sub(r"`[^`]*`", "", line)
        for target in LINK_RE.findall(line):
            if re.match(r"^(?:[a-z][a-z0-9+.-]*:|#|/)", target, re.I):
                continue
            found.append((number, target.split("#", 1)[0]))
    return [(n, t) for n, t in found if t]


# --------------------------------------------------------------------------
# Checker
# --------------------------------------------------------------------------

class SkillChecker:
    """Validates skills in <repo>/.agents/skills against the spec and project rules."""

    def __init__(self, repo_root: Path):
        self.repo_root = repo_root
        self.errors = 0
        self.warnings = 0

    def ok(self, msg: str) -> None:
        print(f"  ✅ {msg}")

    def warn(self, msg: str) -> None:
        print(f"  ⚠️  {msg}")
        self.warnings += 1

    def fail(self, msg: str) -> None:
        print(f"  ❌ {msg}")
        self.errors += 1

    # -- spec ---------------------------------------------------------------

    def check_name(self, name: str) -> bool:
        """The folder name must be a valid spec name and not shadow a built-in."""
        valid = True
        if len(name) > NAME_MAX or not NAME_RE.match(name):
            self.fail(f"name '{name}' must be 1-{NAME_MAX} lowercase letters, digits and "
                      "single hyphens, not starting or ending with a hyphen")
            valid = False
        else:
            self.ok("name is valid")
        if name in RESERVED:
            self.fail(f"name '{name}' clashes with a built-in agent command")
            valid = False
        return valid

    def load(self, skill_dir: Path) -> Optional[Tuple[Dict[str, Value], str]]:
        """Read and parse SKILL.md, reporting a failure if that is not possible."""
        skill_md = skill_dir / "SKILL.md"
        if not skill_md.is_file():
            self.fail(f"{skill_md.relative_to(self.repo_root).as_posix()} not found")
            return None
        try:
            lines, body = split_frontmatter(skill_md.read_text(encoding="utf-8"))
            return parse_frontmatter(lines), body
        except FrontmatterError as exc:
            self.fail(f"frontmatter: {exc}")
            return None

    def check_frontmatter(self, name: str, fm: Dict[str, Value]) -> bool:
        """Apply the specification's field rules."""
        valid = True
        unknown = [k for k in fm if k not in SPEC_FIELDS]
        if unknown:
            self.fail(f"fields not in the spec: {', '.join(unknown)} "
                      "(put extra data under 'metadata')")
            valid = False
        else:
            self.ok("only spec fields")
        for key in REQUIRED_FIELDS:
            if key not in fm:
                self.fail(f"required field '{key}' is missing")
                valid = False

        fm_name = fm.get("name")
        if "name" in fm:
            if fm_name == name:
                self.ok("name matches folder")
            else:
                self.fail(f"name '{fm_name}' does not match folder '{name}'")
                valid = False

        desc = fm.get("description")
        if "description" in fm:
            if not isinstance(desc, str) or not desc.strip():
                self.fail("description must be a non-empty string")
                valid = False
            elif len(desc) > DESCRIPTION_MAX:
                self.fail(f"description is {len(desc)} characters (max {DESCRIPTION_MAX})")
                valid = False
            else:
                self.ok(f"description is {len(desc)} characters")
                if not desc.startswith("Use when"):
                    self.warn('description should start with "Use when" (Ingenious convention)')

        for key in ("license", "compatibility", "allowed-tools"):
            if key in fm and (not isinstance(fm[key], str) or not str(fm[key]).strip()):
                self.fail(f"'{key}' must be a non-empty string")
                valid = False
        compat = fm.get("compatibility")
        if isinstance(compat, str) and len(compat) > COMPATIBILITY_MAX:
            self.fail(f"compatibility is {len(compat)} characters (max {COMPATIBILITY_MAX})")
            valid = False
        if "metadata" in fm and not isinstance(fm["metadata"], dict):
            self.fail("'metadata' must be a map of string keys to string values")
            valid = False
        return valid

    def check_body(self, body: str) -> bool:
        """The body must hold instructions; size limits are spec advice."""
        if not body.strip():
            self.fail("SKILL.md has no instructions after the frontmatter")
            return False
        lines = len(body.strip("\n").split("\n"))
        tokens = len(body) // 4
        if lines > BODY_LINES_MAX:
            self.warn(f"body is {lines} lines (spec advises under {BODY_LINES_MAX}); "
                      "move detail into references/")
        elif tokens > BODY_TOKENS_MAX:
            self.warn(f"body is about {tokens} tokens (spec advises under {BODY_TOKENS_MAX}); "
                      "move detail into references/")
        else:
            self.ok(f"body is {lines} lines, about {tokens} tokens")
        return True

    def check_links(self, skill_dir: Path) -> bool:
        """Every relative link in the skill's Markdown files must resolve."""
        broken = []
        for md in sorted(skill_dir.rglob("*.md")):
            text = md.read_text(encoding="utf-8")
            if md.name == "SKILL.md" and md.parent == skill_dir:
                try:
                    text = split_frontmatter(text)[1]
                except FrontmatterError:
                    pass
            for number, target in relative_links(text):
                if not (md.parent / target).exists():
                    broken.append(f"{md.relative_to(skill_dir)}:{number}: {target}")
        for item in broken:
            self.fail(f"broken relative link {item} (paths are relative to the file)")
        if not broken:
            self.ok("relative links resolve")
        return not broken

    # -- Ingenious ------------------------------------------------------------

    def check_symlink(self, name: str) -> bool:
        """`.claude/skills/<name>` must link to `../../.agents/skills/<name>`."""
        link = self.repo_root / ".claude" / "skills" / name
        expected = f"../../.agents/skills/{name}"
        if not link.is_symlink():
            self.fail(f".claude/skills/{name} symlink is missing")
            return False
        target = os.readlink(link)
        if target != expected:
            self.fail(f".claude/skills/{name} points to '{target}', expected '{expected}'")
            return False
        if not (link / "SKILL.md").exists():
            self.fail(f".claude/skills/{name} does not resolve")
            return False
        self.ok(f".claude/skills/{name} resolves")
        return True

    def notice_entry(self, rel: str) -> Optional[str]:
        """Return this skill's NOTICE entry, whitespace-normalised, or None.

        An entry starts with a line '- <rel>/ ...' at column 0 and runs over
        the indented lines that follow it."""
        notice_file = self.repo_root / "NOTICE"
        if not notice_file.exists():
            return None
        lines = notice_file.read_text(encoding="utf-8").split("\n")
        for i, line in enumerate(lines):
            if line.startswith(f"- {rel}/ "):
                entry = [line]
                for nxt in lines[i + 1:]:
                    if not nxt[:1].isspace() or not nxt.strip():
                        break
                    entry.append(nxt)
                return re.sub(r"\s+", " ", " ".join(entry)).strip()
        return None

    def is_in_house(self, skill_dir: Path, license_field: Optional[str]) -> bool:
        """Ingenious's own skill: Apache-2.0, a LICENSE identical to the root
        LICENSE, and no NOTICE entry. A NOTICE entry marks third-party
        material, which is checked as such even when its licence text matches."""
        license_file = skill_dir / "LICENSE"
        root_license = self.repo_root / "LICENSE"
        if license_field != "Apache-2.0" or not license_file.exists() or not root_license.exists():
            return False
        if license_file.read_bytes() != root_license.read_bytes():
            return False
        return self.notice_entry(skill_dir.relative_to(self.repo_root).as_posix()) is None

    def check_license(self, skill_dir: Path, license_field: Optional[str]) -> bool:
        """A license field needs a LICENSE file, and third-party ones a NOTICE entry."""
        license_file = skill_dir / "LICENSE"
        rel = skill_dir.relative_to(self.repo_root).as_posix()
        if not license_field:
            if license_file.exists():
                self.fail(f"{rel}/LICENSE exists but frontmatter has no license field")
                return False
            self.ok("no license field (covered by the root Apache-2.0 LICENSE)")
            return True
        if not license_file.exists():
            self.fail(f"license '{license_field}' set but {rel}/LICENSE is missing")
            return False
        self.ok(f"license '{license_field}' has {rel}/LICENSE")
        if self.is_in_house(skill_dir, license_field):
            self.ok("Ingenious's own Apache-2.0 licence (no NOTICE entry needed)")
            return True

        entry = self.notice_entry(rel)
        if entry is None:
            self.fail(f"NOTICE has no entry for {rel}/ (needed for third-party licence "
                      f"'{license_field}')")
            return False
        names = []
        for part in (p.strip() for p in license_field.split("AND")):
            names += [part, part.replace("Apache-2.0", "Apache License, Version 2.0"),
                      part.replace("Apache-2.0", "Apache License Version 2.0"),
                      part.replace("MIT", "MIT License")]
        missing = []
        if not entry.startswith(f"- {rel}/ is derived from https://"):
            missing.append("'is derived from https://…'")
        if "Copyright (c)" not in entry:
            missing.append("'Copyright (c) …'")
        if not any(f"under the {n}" in entry for n in names):
            missing.append(f"'under the {license_field}'")
        if f"See {rel}/LICENSE" not in entry:
            missing.append(f"'See {rel}/LICENSE.'")
        if missing:
            self.fail(f"NOTICE entry for {rel}/ lacks {', '.join(missing)}")
            return False
        self.ok("NOTICE entry present")
        return True

    def check_agents_md(self, name: str) -> bool:
        """The skill must have a bullet under .agents/skills/ in AGENTS.md."""
        agents_md = self.repo_root / "AGENTS.md"
        if not agents_md.exists():
            self.fail("AGENTS.md not found")
            return False
        if re.search(rf"^ +- `{re.escape(name)}/`: ", agents_md.read_text(), re.MULTILINE):
            self.ok("registered in AGENTS.md")
            return True
        self.fail(f"no `{name}/` bullet under .agents/skills/ in AGENTS.md")
        return False

    # -- driver ---------------------------------------------------------------

    def check_skill(self, name: str) -> bool:
        """Run every check for one skill; return True when none failed."""
        print(f"Skill: {name}")
        skill_dir = self.repo_root / ".agents" / "skills" / name
        if not skill_dir.is_dir():
            self.fail(f".agents/skills/{name} does not exist")
            print()
            return False
        before = self.errors
        self.check_name(name)
        loaded = self.load(skill_dir)
        license_field = None
        if loaded:
            fm, body = loaded
            self.check_frontmatter(name, fm)
            self.check_body(body)
            lic = fm.get("license")
            license_field = lic if isinstance(lic, str) else None
        self.check_links(skill_dir)
        self.check_symlink(name)
        self.check_license(skill_dir, license_field)
        self.check_agents_md(name)
        print()
        return self.errors == before


def find_repo_root() -> Path:
    """Return the Git top-level folder, or the current folder outside Git."""
    try:
        return Path(subprocess.check_output(
            ["git", "rev-parse", "--show-toplevel"], stderr=subprocess.DEVNULL, text=True
        ).strip())
    except (subprocess.CalledProcessError, FileNotFoundError):
        return Path.cwd()


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        description="Check project skills against the Agent Skills spec and Ingenious rules.",
        epilog="Exit codes: 0 no errors, 1 at least one error, 2 no skills folder.",
    )
    parser.add_argument("skills", nargs="*", help="skill names (default: every skill)")
    args = parser.parse_args(argv)

    repo_root = find_repo_root()
    skills_dir = repo_root / ".agents" / "skills"
    names = [n.rstrip("/").split("/")[-1] for n in args.skills]
    if not names:
        if not skills_dir.is_dir():
            print(f"No skills folder at {skills_dir}", file=sys.stderr)
            return 2
        names = sorted(d.name for d in skills_dir.iterdir() if d.is_dir())
    checker = SkillChecker(repo_root)
    for name in names:
        checker.check_skill(name)
    print(f"Skills: {len(names)}  Errors: {checker.errors}  Warnings: {checker.warnings}")
    return 1 if checker.errors else 0


if __name__ == "__main__":
    sys.exit(main())
