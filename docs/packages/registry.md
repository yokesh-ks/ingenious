# Package registry format

A registry is a folder, or a git repository, that the host reads to find
packages (PRD 2.0 §4.1). Name it with `--registry <folder or git URL>` or
the `INGENIOUS_REGISTRY` environment variable. A git registry is cloned
once into the data folder and updated with a fast-forward pull on each use.

```text
index.json
packages/<id>/<version>/ingenious.package.json
packages/<id>/<version>/package.tar.gz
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

Each version's folder holds its [manifest](manifest.md) and its archive, a
gzipped tar of the package's files. The host checks that the manifest's
`id` and `version` are the ones the index lists, and that the archive's
digest is the manifest's `integrity` before unpacking anything.

## Installing

Installed packages live in `<data folder>/packages`, one folder per id,
beside an `ingenious.lock` that records each package's exact version and
integrity. An install:

1. resolves the package and what it needs, keeping installed packages at
   their locked versions;
2. fetches each new or changed archive and refuses it unless its digest
   matches the published integrity;
3. unpacks it into a folder beside the others, refusing links, special
   files, paths that leave the folder and archives over 256 MiB;
4. only then replaces the installed folders and writes the lockfile.

A refused archive leaves the installed packages and the lockfile as they
were.

## Commands

| Command | What it shows |
| :--- | :--- |
| `ingenious search <text>` | Matching packages, with the newest version and description. |
| `ingenious info <id or name>` | Every version, newest first, with its permissions and dependencies. |
| `ingenious list` | The installed packages, from `<data folder>/packages`. |
| `ingenious install <id or name>[@range]` | Installs the newest version the range allows (any, when left out) and what it needs. |
| `ingenious update [id or name]` | Moves one package, or all, to the newest version compatible with the installed one (`^installed`). |
| `ingenious remove <id>` | Removes a package and its lockfile entry, unless another installed package needs it. |
