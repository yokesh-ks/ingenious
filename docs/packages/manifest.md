# Package manifest

Every Ingenious package ships an `ingenious.package.json` at its root
([PRD](../PRD.md) §4.1). The host reads it with the `packages` crate
(`server/crates/packages`) and refuses a package whose manifest is invalid.
It lists every problem at once, each with the field it is about.

## Example

```json
{
  "name": "@ingenious/agent-ui-core",
  "id": "dev.ingenious.agent-ui-core",
  "version": "1.2.3",
  "description": "Headless agent UI state",
  "author": "Ingenious",
  "license": "Apache-2.0",
  "capabilities": ["agent-ui", "ui"],
  "permissions": ["network"],
  "dependencies": { "dev.ingenious.dot-matrix": "^1.0" },
  "entrypoints": { "main": "dist/index.js" },
  "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
  "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
}
```

## Fields

Every field is required except `patterns`.

| Field | Type | Rule |
| --- | --- | --- |
| `name` | string | A lowercase package name, optionally scoped: `name` or `@scope/name`. |
| `id` | string | A stable reverse-domain id of two or more lowercase parts: `dev.example.tool`. |
| `version` | string | A SemVer version, `MAJOR.MINOR.PATCH`. Published versions never change. |
| `description` | string | Not empty. |
| `author` | string | Not empty. |
| `license` | string | An SPDX licence expression, such as `Apache-2.0`. |
| `capabilities` | string[] | Each from the list below, at most once. |
| `permissions` | string[] | Each from the list below, at most once. May be empty. |
| `dependencies` | object | Package id to a SemVer range, such as `"^1.0"`. May be empty. |
| `entrypoints` | object | At least one name to a path inside the package; no absolute paths and no `..`. |
| `patterns` | object | Optional. Each lowercase pattern name to a non-empty list of distinct paths inside the package, which `ingenious add` copies. |
| `compatibility` | object | `ingenious`: the SemVer range of host versions it runs on. |
| `integrity` | string | The archive's digest: `sha256-<base64>` or `sha512-<base64>`. |

## Patterns

A UI package can offer source patterns that developers copy into their own
project and then own, in the way shadcn/ui and Rust/UI do (PRD §19.1,
§19.2). Each pattern lists the files it copies:

```json
"patterns": {
  "dot-matrix": ["src/dot_matrix.rs", "tests/dot_matrix.rs"]
}
```

`ingenious add ai-elements/dot-matrix` copies those files from the
installed package into the project, at the same relative paths. The
package can be named by its id, its name, or the last part of either.

- Every file is checked first, so a refused copy writes nothing.
- A file already in the project is replaced only with `--force`, unless it
  is the same as the copy, so patterns can share a file such as a string
  helper.
- Copied files keep their licence header. A source file without one gets a
  two-line header naming the package's licence and where it came from.
- `ingenious lint` reports a pattern file that is not in the package.

## Capabilities

What a package provides, one per package type in PRD §4.2: `ui`,
`agent-ui`, `tool`, `connector`, `provider`, `skill`, `scanner`,
`bot-engine`, `backend`, `template`, `playbook`, `remote-control`,
`harness`.

## Permissions

What a package may ask to do. The user answers each one before the package loads:
`fs.read`, `fs.write`, `network`, `shell`, `git`, `browser`, `secrets`,
`notifications`, `remote-control`.

### Granting permissions

The host loads an installed package only after the user allows every
permission it asks for. Until then, Settings → Extensions shows an approval
card with Allow and Deny for each permission. A denied permission keeps the
package unloaded, so none of its capabilities are registered. Answers are
stored per package and permission, and **Ask again** takes one back.
Each package also has an on and off switch, and **Uninstall** asks for
confirmation before it removes the package.

| Route | What it does |
| :--- | :--- |
| `GET /api/packages` | Installed packages with each permission's state and whether the package is loaded. |
| `POST /api/packages/{id}/permissions/{permission}` | Records `{ "granted": true }` or `false` for a permission the package asks for. |
| `DELETE /api/packages/{id}/permissions/{permission}` | Forgets the answer, so the host asks again. |
| `PUT /api/packages/{id}/enabled` | Switches a package on or off with `{ "enabled": false }`. A package that is off keeps its answers but does not load. The change applies at once, with no restart. |
| `DELETE /api/packages/{id}` | Uninstalls a package and forgets its answers. Refused with 409 while another installed package needs it. |

## Errors

A refused manifest gives one line per problem, by field path:

```text
ingenious.package.json is invalid:
- version: `1.2` is not a SemVer version (unexpected end of input while parsing minor version number)
- capabilities[1]: unknown capability `teleport`
- license: is required
```
