// The Android companion (PRD §17, ADR 0033): `core` is plain Kotlin on the
// JVM and holds everything that can be tested without a phone; `app` is the
// Jetpack Compose app on top of it.

pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "ingenious-android"
include(":core", ":app")
