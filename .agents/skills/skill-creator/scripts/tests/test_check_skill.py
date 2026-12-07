#!/usr/bin/env python3
"""Tests for check_skill.py: spec frontmatter rules and Ingenious rules."""

import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import check_skill as cs  # noqa: E402

GOOD_DESC = "Use when testing the checker."


def fm(text: str):
    """Parse a frontmatter block given without the --- lines."""
    return cs.parse_frontmatter(text.strip("\n").split("\n"))


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    (tmp_path / "LICENSE").write_text("Apache License\n")
    (tmp_path / "NOTICE").write_text("Ingenious\n")
    (tmp_path / "AGENTS.md").write_text("- `.agents/skills/`:\n  - `demo/`: a demo.\n")
    (tmp_path / ".claude" / "skills").mkdir(parents=True)
    return tmp_path


def make_skill(repo: Path, name: str = "demo", frontmatter: str = None,
               body: str = "# Demo\n\nDo the thing.\n", link: bool = True) -> Path:
    skill = repo / ".agents" / "skills" / name
    skill.mkdir(parents=True, exist_ok=True)
    if frontmatter is None:
        frontmatter = f"name: {name}\ndescription: {GOOD_DESC}\n"
    (skill / "SKILL.md").write_text(f"---\n{frontmatter}---\n{body}")
    if link:
        os.symlink(f"../../.agents/skills/{name}", repo / ".claude" / "skills" / name)
    return skill


def run(repo: Path, name: str = "demo"):
    checker = cs.SkillChecker(repo)
    ok = checker.check_skill(name)
    return ok, checker


# -- parser ----------------------------------------------------------------

def test_parse_plain_quoted_and_metadata():
    data = fm('''
name: demo
description: "Use when issue #42: needs a quote"
license: MIT
metadata:
  author: example-org
  version: "1.0"
''')
    assert data["description"] == "Use when issue #42: needs a quote"
    assert data["metadata"] == {"author": "example-org", "version": "1.0"}


def test_parse_folded_block():
    data = fm("description: >-\n  Use when one\n  and two.\n")
    assert data["description"] == "Use when one and two."


def test_parse_single_quotes_escape():
    assert fm("description: 'it''s fine'")["description"] == "it's fine"


@pytest.mark.parametrize("text, message", [
    ("description: Use when issue #42 is open", "' #'"),
    ("description: Use when X\t# comment", "' #'"),   # tab before #
    ("description: Triggers: research X", "': '"),
    ("triggers:\n  - one\n  - two", "lists are not allowed"),
    ("metadata:\n  version: 1.0", "not a string"),
    ("name: demo\nname: other", "duplicate key"),
    ("description: \"unterminated", "open and close"),
    ("  name: demo", "unexpected indentation"),
    ("description:", "empty"),
    ("description: -", "list indicator"),           # bare dash
    ("description: 2024-01-15", "not a string"),    # date
    ("description: 1:30", "not a string"),          # sexagesimal
    ("description: 0b101", "not a string"),         # binary
    ("metadata:\n  a: x\n   b: y", "inconsistent"),  # uneven indent
])
def test_parse_rejects(text, message):
    with pytest.raises(cs.FrontmatterError, match=message):
        fm(text)


def test_split_requires_frontmatter():
    with pytest.raises(cs.FrontmatterError):
        cs.split_frontmatter("# no frontmatter\n")
    with pytest.raises(cs.FrontmatterError):
        cs.split_frontmatter("---\nname: x\n")


def test_split_normalises_crlf():
    fm_lines, body = cs.split_frontmatter("---\r\nname: demo\r\n---\r\nbody\r\n")
    assert fm_lines == ["name: demo"]
    assert "body" in body


def test_parser_agrees_with_pyyaml_on_accepted_input():
    yaml = pytest.importorskip("yaml")
    text = ('name: demo\ndescription: "Use when \\"quoted\\" #1: ok"\n'
            "license: Apache-2.0 AND MIT\ncompatibility: Requires git.\n"
            "metadata:\n  author: me\n  version: \"2\"\n")
    assert fm(text) == yaml.safe_load(text)


# -- name ------------------------------------------------------------------

@pytest.mark.parametrize("name", ["demo", "pdf-processing", "a1", "x" * 64])
def test_valid_names(repo, name):
    assert cs.SkillChecker(repo).check_name(name)


@pytest.mark.parametrize("name", ["Demo", "-demo", "demo-", "de--mo", "de_mo", "x" * 65, "review"])
def test_invalid_names(repo, name):
    assert not cs.SkillChecker(repo).check_name(name)


# -- whole skill -------------------------------------------------------------

def test_minimal_skill_passes(repo):
    make_skill(repo)
    ok, checker = run(repo)
    assert ok and checker.warnings == 0


def test_unknown_field_fails(repo):
    make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\nversion: \"1.0.0\"\n")
    ok, _ = run(repo)
    assert not ok


def test_missing_description_fails(repo):
    make_skill(repo, frontmatter="name: demo\n")
    assert not run(repo)[0]


def test_name_mismatch_fails(repo):
    make_skill(repo, frontmatter=f"name: other\ndescription: {GOOD_DESC}\n")
    assert not run(repo)[0]


def test_description_too_long_fails(repo):
    make_skill(repo, frontmatter=f"name: demo\ndescription: Use when {'x' * 1020}\n")
    assert not run(repo)[0]


def test_compatibility_too_long_fails(repo):
    make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\ncompatibility: {'y' * 501}\n")
    assert not run(repo)[0]


def test_metadata_and_allowed_tools_pass(repo):
    make_skill(repo, frontmatter=(f"name: demo\ndescription: {GOOD_DESC}\n"
                                  "allowed-tools: Bash(git:*) Read\nmetadata:\n  owner: team\n"))
    assert run(repo)[0]


def test_description_without_use_when_warns(repo):
    make_skill(repo, frontmatter="name: demo\ndescription: Helps with demos.\n")
    ok, checker = run(repo)
    assert ok and checker.warnings == 1


def test_empty_body_fails(repo):
    make_skill(repo, body="\n")
    assert not run(repo)[0]


def test_long_body_warns(repo):
    make_skill(repo, body="line\n" * 501)
    ok, checker = run(repo)
    assert ok and checker.warnings == 1


def test_missing_skill_md_fails(repo):
    (repo / ".agents" / "skills" / "demo").mkdir(parents=True)
    os.symlink("../../.agents/skills/demo", repo / ".claude" / "skills" / "demo")
    assert not run(repo)[0]


# -- links -------------------------------------------------------------------

def test_links_resolve_relative_to_file(repo):
    skill = make_skill(repo, body="See [x](references/x.md) and [y](../../../AGENTS.md).\n")
    (skill / "references").mkdir()
    (skill / "references" / "x.md").write_text("Back to [skill](../SKILL.md).\n")
    assert run(repo)[0]


def test_repo_root_link_fails(repo):
    make_skill(repo, body="See [agents](AGENTS.md).\n")
    assert not run(repo)[0]


def test_links_in_code_and_urls_are_ignored(repo):
    make_skill(repo, body=("`[a](missing.md)` and [web](https://example.com) [anchor](#x)\n"
                           "```\n[b](missing.md)\n```\n"))
    assert run(repo)[0]


def test_broken_link_in_reference_file_fails(repo):
    skill = make_skill(repo)
    (skill / "references").mkdir()
    (skill / "references" / "x.md").write_text("[gone](nope.md)\n")
    assert not run(repo)[0]


# -- Ingenious rules -----------------------------------------------------------

def test_missing_symlink_fails(repo):
    make_skill(repo, link=False)
    assert not run(repo)[0]


def test_absolute_symlink_fails(repo):
    skill = make_skill(repo, link=False)
    os.symlink(skill, repo / ".claude" / "skills" / "demo")
    assert not run(repo)[0]


def test_missing_agents_bullet_fails(repo):
    (repo / "AGENTS.md").write_text("nothing\n")
    make_skill(repo)
    assert not run(repo)[0]


def test_license_without_file_fails(repo):
    make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\nlicense: MIT\n")
    assert not run(repo)[0]


def test_license_file_without_field_fails(repo):
    skill = make_skill(repo)
    (skill / "LICENSE").write_text("MIT License\n")
    assert not run(repo)[0]


def test_in_house_apache_needs_no_notice(repo):
    skill = make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\nlicense: Apache-2.0\n")
    (skill / "LICENSE").write_bytes((repo / "LICENSE").read_bytes())
    assert run(repo)[0]


def test_third_party_needs_notice(repo):
    skill = make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\nlicense: MIT\n")
    (skill / "LICENSE").write_text("MIT License\n")
    assert not run(repo)[0]
    (repo / "NOTICE").write_text(
        "- .agents/skills/demo/ is derived from https://github.com/x/y,\n"
        "  Copyright (c) 2025 X, under the MIT License. See\n  .agents/skills/demo/LICENSE.\n")
    assert run(repo)[0]


def test_apache_copy_with_notice_entry_is_third_party(repo):
    skill = make_skill(repo, frontmatter=f"name: demo\ndescription: {GOOD_DESC}\nlicense: Apache-2.0\n")
    (skill / "LICENSE").write_bytes((repo / "LICENSE").read_bytes())
    (repo / "NOTICE").write_text("- .agents/skills/demo/ is derived from https://github.com/x/y.\n"
                                 "  See .agents/skills/demo/LICENSE.\n"
                                 "- other/ Copyright (c) Z, under the Apache-2.0.\n")
    ok, checker = run(repo)
    assert not ok  # copyright and licence must be inside this skill's own entry


# -- CLI -----------------------------------------------------------------------

def test_main_checks_every_folder(repo, monkeypatch, capsys):
    make_skill(repo)
    (repo / ".agents" / "skills" / "stray").mkdir()
    monkeypatch.setattr(cs, "find_repo_root", lambda: repo)
    assert cs.main([]) == 1
    out = capsys.readouterr().out
    assert "Skills: 2" in out and "stray/SKILL.md not found" in out


def test_main_named_skill_passes(repo, monkeypatch):
    make_skill(repo)
    monkeypatch.setattr(cs, "find_repo_root", lambda: repo)
    assert cs.main(["demo"]) == 0
