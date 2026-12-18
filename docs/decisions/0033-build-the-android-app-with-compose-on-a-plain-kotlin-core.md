# 0033. Build the Android app with Compose on a plain Kotlin core

- **Status:** Proposed
- **Date:** 2026-12-18
- **PRD:** §5.1 Stacks, §17 Android App
- **Related:** 0026, 0031

## Context

PRD §17 makes the Android app a paired companion: it pairs with the host
by QR code, connects over the same capability-negotiated protocol as the
other surfaces (docs/pairing.md) and has no backend of its own. Issues
#585 to #596 and #653 cover the scaffold, pairing, the connection, chat,
approvals, sessions, the inbox and its notifications, usage, a terminal
view, an offline queue, a release APK and strings from the shared
catalogue. The PRD names Kotlin, Jetpack Compose, Material 3, Navigation
Compose, ViewModel and Flow, OkHttp, Kotlinx Serialization and the Android
Keystore, and lists Hilt or Koin, Room, DataStore and JUnit 5 among the
tools to consider.

Most of what these stories ask is protocol and state: reading the pairing
link, the handshake and which screens a grant opens, reconnecting with
backoff, the agent event stream, what to queue while the host is away and
what to do when an approval went stale. All of that can be tested without
a phone or an emulator.

## Decision

- **Two Gradle modules.** `apps/android/core` is plain Kotlin on the JVM
  with Kotlinx Serialization and coroutines: models of the host's JSON,
  the pairing link, the handshake, the host client over an interface,
  backoff, the server-sent event parser, the offline queue and the
  catalogue lookup. `apps/android/app` is the Compose app on top of it:
  screens, the Android Keystore, the camera scanner, notifications and
  the OkHttp transport. Tests live in `core` and run with `./gradlew
  test` on any JDK.
- **The PRD's stack, trimmed to what the stories use.** Compose,
  Material 3, Navigation Compose, ViewModel and Flow, OkHttp for HTTP,
  server-sent events and WebSockets, and Kotlinx Serialization. No
  dependency injection framework: one small container builds the
  objects, which is enough for a dozen screens. JUnit 4, the Android
  default, instead of JUnit 5, so plain `./gradlew test` works for both
  modules without extra plugins.
- **Storage without a database.** The device token is encrypted with an
  AES-GCM key kept in the Android Keystore and stored in private
  preferences. The offline queue is a short list kept as JSON in private
  storage. Room and DataStore wait until a story needs a real cache.
- **Notifications by polling.** WorkManager polls the inbox about every
  15 minutes, the shortest Android allows, and raises new events as
  notifications in one channel per kind of event (#592). A foreground
  service holding a socket open would be faster but shows a notice the
  whole time and drains the battery; push needs a cloud relay the host
  doesn't have.
- **QR scanning by ZXing.** `zxing-android-embedded` reads the pairing QR
  code without Google Play services. The user can also paste the link or
  type the code, as in the extension.
- **The shared tokens and catalogue.** The palette is copied from
  `docs/design/tokens.css` and a test compares the two. The strings are
  generated from `locales/` into Android string resources at build time
  (ADR 0026); none are written by hand.
- **No publishing.** CI builds a debug APK on every change and a release
  APK as a workflow artefact. Putting the app in the Play Store needs the
  maintainer's account and is out of scope (epic #416).

## Consequences

- `core` holds the rules, so a change to the protocol is tested in
  seconds; the `app` module stays thin and is checked by the build.
- The Gradle wrapper (8.14.3) is committed, so `./gradlew` works with only
  a JDK and the Android SDK. The Android Gradle Plugin is 8.7 and Kotlin
  2.1.
- Without Hilt or Room the app has fewer moving parts; adding either
  later touches the container and the stores, not the screens.
- Detekt, ktlint, Glance widgets, voice input, biometrics and Baseline
  Profiles from the PRD's list are left for later stories.
