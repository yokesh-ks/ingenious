package dev.ingenious.core

import java.io.File

/** The repository's root, which the build passes to the tests. */
val repoRoot: File = File(System.getProperty("repo.root") ?: "../..")
