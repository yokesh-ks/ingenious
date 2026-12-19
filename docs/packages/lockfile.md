# Dependency resolution and `ingenious.lock`

A package's `dependencies` give SemVer ranges ([PRD](../PRD.md) §4.1).
Installing it resolves each range to an exact version with the `packages`
crate (`server/crates/packages`, `resolve`) and records the result in
`ingenious.lock`, beside the manifest.

## Resolution

- For every package needed, directly or through another package, the
  resolver picks the **highest published version that every range on it
  allows**.
- One version of each package is installed. When no version meets every
  range, resolution fails and lists each range with who asked for it:

  ```text
  no version of `dev.ingenious.dot-matrix` meets every range on it:
  - dev.ingenious.agent-ui-core 1.2.3 needs ^1
  - dev.ingenious.trace 2.0.0 needs ^2
  ```

- A range on a package that no index publishes is an error too.

## The lockfile

```json
{
  "lockfileVersion": 1,
  "packages": [
    {
      "id": "dev.ingenious.dot-matrix",
      "version": "1.4.2",
      "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
    }
  ]
}
```

Packages are sorted by id so the file diffs cleanly. A lockfile with another
`lockfileVersion`, or one that lists a package twice, is refused.

## Published versions are immutable

When an install resolves a version that the lockfile already holds, its
integrity must match the locked one. A different integrity for the same
version means the package was changed after publishing, and the install
fails. A newer version is a new release and is fine.
