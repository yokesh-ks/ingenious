# 0028. Keep secrets in the OS keychain with the encrypted store as fallback

- **Status:** Proposed
- **Date:** 2026-12-17
- **PRD:** 2.0 §15 Settings, §22 Security
- **Related:** 0008

## Context

ADR 0008 encrypts provider keys and connector secrets with AES-256-GCM in
the SQLite database, with the key in `secret.key` beside it. Anyone who can
read the user's files can read both. Issue #571 asks that secrets move to
the operating system's keychain where one is available, fall back to the
encrypted store where not, reach tools only at runtime, and never appear in
transcripts or exports.

## Decision

- A `Keychain` trait in `services::secrets` stores, reads and removes a
  value by name. The OS implementation uses the `keyring` crate with its
  native backends only: the macOS Keychain and the Windows Credential
  Manager. Each entry's service is `Ingenious` and its account is the
  secret's name followed by a short hash of the key file's path, so two
  hosts with different data folders on one machine do not collide.
- At start the host checks the keychain with a write, read and delete of a
  probe entry. When that works, secrets kept in the encrypted store are
  moved to the keychain: each value is written, read back and compared
  before its row is changed to `location = 'keychain'` with an empty nonce
  and ciphertext. A secret that cannot be moved stays in the store.
- New secrets go to the keychain when it works, and to the encrypted store
  when it does not, so a keychain failure never loses a saved key.
- The `secrets` table keeps a row for every secret, wherever its value
  lives, so names can be listed for exports and settings.
- A backup copies keychain values into the snapshot's `secrets` table,
  encrypted with the same key file, so a backup still restores every
  secret. After a restore they move to the keychain again at the next start.
- Tools receive secrets only when they are launched: the host reads them
  from the store and passes them as environment variables; they are never
  written to configuration files. Every stored value is masked in session
  events (#482) and redacted in exports (#570).

## Simpler option considered

Keep ADR 0008's encrypted store alone. It needs no new dependency, but the
key file sits beside the database, so it does not meet the outcome the PRD
asks for on systems that have a keychain.

Linux is left on the encrypted store for now. Its keychain, the Secret
Service, is reached over D-Bus, which would make `libdbus` a build and run
requirement of the host; the kernel keyring that needs nothing extra is
cleared at reboot. Linux can join once a D-Bus backend without a native
library is chosen.

## Consequences

- `keyring` is a new dependency, built only for macOS and Windows.
- The probe and moves run at start; they are logged, never shown with
  values.
- Removing a secret removes its keychain entry too.
