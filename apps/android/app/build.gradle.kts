plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// The release version follows the workspace version in server/Cargo.toml,
// or the version CI passes (#596).
val workspaceVersion: String = (findProperty("ingenious.version") as String?)
    ?: rootProject.projectDir.resolve("../../server/Cargo.toml").readLines()
        .first { it.startsWith("version = ") }
        .substringAfter('"').substringBefore('"')

// The strings come from the shared catalogue in locales/ (ADR 0026, #653):
// tools/strings.mjs writes them as Android resources before every build.
val catalogueRes = layout.buildDirectory.dir("generated/catalogue/res")
val generateCatalogueStrings by tasks.registering(Exec::class) {
    val script = rootProject.file("tools/strings.mjs")
    val locales = rootProject.file("../../locales")
    inputs.file(script)
    inputs.dir(locales)
    outputs.dir(catalogueRes)
    commandLine("node", script.path, catalogueRes.get().asFile.path, locales.path)
}

tasks.named("preBuild") {
    dependsOn(generateCatalogueStrings)
}

fun versionCodeOf(version: String): Int {
    val (major, minor, patch) = version.substringBefore('-').split('.').map { it.toInt() }
    return major * 1_000_000 + minor * 1_000 + patch
}

android {
    namespace = "dev.ingenious.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.ingenious.android"
        minSdk = 26
        targetSdk = 35
        versionName = workspaceVersion
        versionCode = versionCodeOf(workspaceVersion).coerceAtLeast(1)
    }

    // CI signs the release APK only when it has a key (#596,
    // .github/workflows/android.yml); otherwise the APK is left unsigned.
    val keystore = System.getenv("ANDROID_KEYSTORE")?.takeIf { it.isNotBlank() }
    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    sourceSets["main"].res.srcDir(catalogueRes)

    buildFeatures {
        compose = true
        buildConfig = true
    }
}

dependencies {
    implementation(project(":core"))
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.process)
    implementation(libs.androidx.work.runtime)
    implementation(libs.androidx.navigation.compose)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons.core)
    implementation(libs.okhttp)
    implementation(libs.zxing.android.embedded)
    testImplementation(libs.junit)
}
