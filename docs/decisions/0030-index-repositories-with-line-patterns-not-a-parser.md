# 0030. Index repositories with line patterns, not a parser

- **Status:** Proposed
- **Date:** 2026-12-17
- **PRD:** §8.4 Code intelligence
- **Related:** 0014

## Context

Issue #509 asks the host to record, for each repository, its files, the
symbols they define and the files they import, for Rust, TypeScript and
Python; to keep that up to date as files change; and to answer symbol
lookup and "who imports this file". Principle VIII asks for the simplest
option that meets this, and for any new dependency to be justified.

## Decision

- **Symbols and imports come from line patterns**, with the `regex` crate
  the host already uses (ADR 0014). Each language has a short list of
  patterns for its definitions (`fn`, `struct`, `class`, `def`,
  `interface` and the like) and for its imports (`use`, `mod x;`,
  `import … from`, `require(…)`, `from x import`). Lines inside comments
  are skipped.
- **Imports are resolved to repository files** by each language's rules:
  relative paths with the usual extensions and `index` files for
  TypeScript, dotted modules and `__init__.py` for Python, and `crate::`,
  `self::` and `super::` module paths for Rust. Imports of packages from
  outside the repository stay unresolved.
- **The index lives in SQLite** (`code_files`, `code_symbols`,
  `code_imports`) and is brought up to date whenever it is read: files
  are listed (through `git ls-files` in a repository, so ignored files
  stay out), only files whose size or modification time changed are read
  again, gone files are dropped, and imports are resolved again when files
  come or go.

## Alternatives considered

- **tree-sitter with a grammar per language.** Exact, and the usual
  choice for editors, but it adds a C toolchain to the build and one
  grammar crate per language. The lookups #509 asks for need names,
  kinds, lines and import paths, which line patterns give for ordinary
  code; tree-sitter can replace the extractor later behind the same
  tables if precision becomes the limit.
- **Language servers (rust-analyzer, tsserver, pyright).** The most
  precise, but each is a separate runtime the user must install, slow to
  start, and unable to answer for languages they lack.
- **Indexing on every file event.** Keeps the index fresh without a scan,
  but the host does not watch files outside a session's own edits; the
  stat-based refresh costs one directory listing per read.

## Consequences

- A definition written across several lines, or produced by a macro, can
  be missed, and a string that looks like an import can be recorded.
- Workspace crates imported by name (`db::…`) are not yet resolved to
  their files.
