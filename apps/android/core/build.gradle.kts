// Plain Kotlin on the JVM: the protocol, state and rules the app follows,
// tested without an emulator (ADR 0033).

plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    api(libs.kotlinx.coroutines.core)
    api(libs.kotlinx.serialization.json)
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(kotlin("test-junit"))
}

tasks.test {
    // Tests read the shared tokens and catalogue from the repository.
    systemProperty("repo.root", rootProject.projectDir.resolve("../..").canonicalPath)
}
