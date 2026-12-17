# Package registry format

A registry is a folder, or a git repository, that the host reads to find
packages (PRD 2.0 §4.1). Name it with `--registry <folder or git URL>` or
the `INGENIOUS_REGISTRY` environment variable. A git registry is cloned
once into the data folder and updated with a fast-forward pull on each use.

```text
index.json
packages/<id>/<version>/ingenious.package.json
```

`index.json` lists each package once, so a search reads one file:

```json
{
  "format": 1,
  "packages": [
    {
      "id": "dev.ingenious.dot-matrix",
      "name": "@ingenious/dot-matrix",
      "description": "Dot matrix loaders",
      "versions": ["1.0.0", "1.2.0"]
    }
  ]
}
```

| Field | Rule |
| :--- | :--- |
| `format` | `1`. A host refuses a format it does not read. |
| `packages[].id` | The package's reverse-domain id; also its folder name. |
| `packages[].versions` | Every published version, as SemVer. |

Each version's folder holds its [manifest](manifest.md). The host checks
that the manifest's `id` and `version` are the ones the index lists.

## Commands

| Command | What it shows |
| :--- | :--- |
| `ingenious search <text>` | Matching packages, with the newest version and description. |
| `ingenious info <id or name>` | Every version, newest first, with its permissions and dependencies. |
| `ingenious list` | The installed packages, from `<data folder>/packages`. |
