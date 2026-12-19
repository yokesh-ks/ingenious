# Package registry format

A registry is a folder, or a git repository, that the host reads to find
packages (PRD 2.0 §4.1). Name it with `--registry <folder or git URL>` or
the `INGENIOUS_REGISTRY` environment variable. A git registry is cloned
once into the data folder and updated with a fast-forward pull on each use.

```text
index.json
packages/<id>/<version>/ingenious.package.json
packages/<id>/<version>/package.tar.gz
packages/<id>/<version>/ingenious.package.sig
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

## Signatures

`ingenious.package.sig` is the publisher's Ed25519 signature over the
manifest's exact bytes. The manifest holds the archive's integrity, so the
signature covers the files, permissions and dependencies together.

```json
{ "format": 1, "key": "<public key, base64>", "signature": "<base64>" }
```

The keys a user trusts are listed, with a name for each, in
`<data folder>/trusted-keys.json`. An install refuses a package whose
signature does not match its manifest, and a package signed by a key that
is not trusted until the user runs `ingenious trust <key> --name <who>`.
A package with no signature installs only with `--allow-unsigned`.

## Installing

Installed packages live in `<data folder>/packages`, one folder per id,
beside an `ingenious.lock` that records each package's exact version and
integrity. An install:

1. resolves the package and what it needs, keeping installed packages at
   their locked versions;
2. fetches each new or changed archive and refuses it unless its digest
   matches the published integrity;
3. checks the signature against the trusted keys;
4. unpacks it into a folder beside the others, refusing links, special
   files, paths that leave the folder and archives over 256 MiB;
5. only then replaces the installed folders and writes the lockfile.

Each installed folder keeps its archive and signature in `.ingenious/`, so
`ingenious verify` can check it again later.

A refused archive leaves the installed packages and the lockfile as they
were.

## Publishing

`ingenious init <name> --type <type>` starts a package in a new folder: a
valid manifest and an entry file for its type (`SKILL.md` for a skill,
`PLAYBOOK.md` for a playbook, `template/` for a template, and a Rust crate
for the other types). `ingenious lint` reports every manifest problem and
every entry file that is missing.

`ingenious publish --registry <folder> [--key <file>]` lints the package,
packs every file except the manifest, `.git` and `.ingenious` into a
gzipped tar that is the same bytes for the same files, writes the archive
and the manifest with the archive's integrity into
`packages/<id>/<version>/`, signs the manifest when a key is given, and
adds the version to `index.json`. It refuses a version the registry
already has. A git registry is published into its checked-out folder;
committing and pushing it stays with the publisher.

`ingenious keygen <file>` makes an Ed25519 signing key, readable only by
its owner, and prints the public key that users pass to `ingenious trust`.

## Commands

| Command | What it shows |
| :--- | :--- |
| `ingenious search <text>` | Matching packages, with the newest version and description. |
| `ingenious info <id or name>` | Every version, newest first, with its permissions and dependencies. |
| `ingenious add <package>/<pattern> [--dir <folder>] [--force]` | Copies a pattern's source files into the project; see [Patterns](manifest.md#patterns). |
| `ingenious list` | The installed packages, from `<data folder>/packages`. |
| `ingenious install <id or name>[@range] [--allow-unsigned]` | Installs the newest version the range allows (any, when left out) and what it needs. |
| `ingenious update [id or name]` | Moves one package, or all, to the newest version compatible with the installed one (`^installed`). |
| `ingenious verify <id>` | Checks that every installed file matches the kept archive, the archive matches the integrity, and the signer is trusted. |
| `ingenious trust [key] --name <who>` | Trusts a publisher's key; with no key, lists the trusted keys. |
| `ingenious init <name> [--type] [--id] [--author] [--dir]` | Starts a package in a new folder. |
| `ingenious lint [folder]` | Lists what would stop the package being published. |
| `ingenious publish [folder] --registry <folder> [--key <file>]` | Packs and publishes the package into a registry folder. |
| `ingenious keygen <file>` | Makes a signing key and prints its public key. |
| `ingenious remove <id>` | Removes a package and its lockfile entry, unless another installed package needs it. |
