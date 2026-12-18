# apps/android — Android companion

The Android companion and remote-control app (PRD §17, ADR 0033), written
in Kotlin with Jetpack Compose. It pairs with the host over the same
capability-negotiated protocol as the web UI (docs/pairing.md) and has no
backend of its own. Work is tracked by epic #416.

## Build and test

You need a JDK 17 or newer and the Android SDK (set `ANDROID_HOME`, or
`sdk.dir` in `local.properties`).

```sh
cd apps/android
./gradlew test assembleDebug
```

`scripts/check-android.sh` runs the same from the repository root, and the
`android` job in `.github/workflows/build.yml` runs it in CI.

## Layout

- `core/` — plain Kotlin on the JVM: the host's JSON, pairing, the
  connection and the rules the screens follow. Its tests run on any JDK.
- `app/` — the Compose app: screens, storage, the QR scanner and
  notifications.
- `gradle/libs.versions.toml` — every dependency's version.

The app's version follows the workspace version in `server/Cargo.toml`.

## Strings

Every string the app shows comes from the shared catalogue in `locales/`
(ADR 0026). Add a key starting with `android.` to `locales/en.json`, with
letters and digits in each part, and use it as
`R.string.android_<area>_<name>` through `tr(…)`, or a counted one
(`.one`, `.other`) as `R.plurals.…` through `trn(…)`. Before each build
`tools/strings.mjs` (Node 22) writes the resources into
`app/build/generated/catalogue/res`; nothing there is edited by hand. The
catalogue check in `apps/ui/app/tests/catalogue.rs` covers these keys.

The app follows the language chosen on the host: the connection reads it
on every handshake and applies it as the app's own language.
