import java.io.File
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Play's upload key, kept outside the tree: a properties file (storeFile,
// storePassword, keyAlias, keyPassword) at PIQUITO_UPLOAD or
// ~/.pktito-upload/upload.properties. Without one a release builds
// unsigned. Play signs what it installs with its own key (Play App
// Signing); this one only proves an upload is ours, and a lost one is
// replaced through Play's support, not by a new listing
val upload =
    File(
            System.getenv("PIQUITO_UPLOAD")
                ?: "${System.getProperty("user.home")}/.pktito-upload/upload.properties"
        )
        .takeIf { it.isFile }
        ?.let { f -> Properties().apply { f.inputStream().use { load(it) } } }

// the languages the app has words in, as BCP 47 tags: English, and each
// res/values-*/strings.xml's (values-pt-rBR's pt-BR, values-b+zh+Hans's
// zh-Hans), which Weblate writes; the screen's language is the first of the
// system's among them (Redo.screen)
val languages =
    listOf("en") +
        (file("src/main/res").listFiles() ?: emptyArray())
            .filter { it.name.startsWith("values-") && File(it, "strings.xml").isFile }
            .map {
                val q = it.name.removePrefix("values-")
                if (q.startsWith("b+")) q.removePrefix("b+").replace('+', '-')
                else q.replace("-r", "-")
            }
            .sorted()

android {
    namespace = "net.piquito.app"
    compileSdk = 37
    // the NDK native.sh builds with, whose llvm-strip strips the native
    // libraries Gradle packages (the bundle keeps them whole as its debug
    // symbols, below); without one they would go in unstripped. Gradle
    // takes an NDK only at the version it is told, so that is read from it
    (System.getenv("NDK") ?: System.getenv("ANDROID_NDK_HOME"))?.let { ndk ->
        ndkPath = ndk
        ndkVersion =
            Properties()
                .apply { File(ndk, "source.properties").inputStream().use { load(it) } }
                .getProperty("Pkg.Revision")
    }

    defaultConfig {
        applicationId = "net.pktito.app"
        // Android 10: a foreground service's type, and the NDK's media
        // key native/decode_android.c sets (a decoder's PCM encoding,
        // Android 9), with no older path beside them; native.sh builds for
        // the same
        minSdk = 29
        // Android 17: an app targeting 37 runs as untrusted_app, which the
        // Googlebook's DSP HAL serves; one targeting 34 to 36 runs as
        // untrusted_app_34, which its SELinux policy leaves out, and so
        // reaches no NPU there (2026-11-03)
        targetSdk = 37
        versionCode = 29
        versionName = "1.2.0"
        // the two native.sh builds the library for: without this AndroidX's
        // graphics-path library (Compose's) brought armeabi-v7a and x86 too,
        // and a 32-bit phone that Play offered the app to would have had
        // no libpiquito_app.so for it
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        buildConfigField("String", "LANGUAGES", "\"${languages.joinToString(",")}\"")
    }
    // Android 13's language for the app alone (Settings, Apps, Piquito,
    // Language), offering the languages its res/values-* have
    // (res/resources.properties names the one in res/values)
    androidResources { generateLocaleConfig = true }

    signingConfigs {
        if (upload != null)
            create("upload") {
                storeFile = file(upload.getProperty("storeFile"))
                storePassword = upload.getProperty("storePassword")
                keyAlias = upload.getProperty("keyAlias")
                keyPassword = upload.getProperty("keyPassword")
            }
    }

    buildTypes {
        // an app of its own beside Play's (net.pktito.app.dev, "Piquito dev"
        // in src/debug), so a prerelease installs over adb without
        // replacing what Play keeps updated: the two are signed by different
        // keys, and a package name takes one signer
        debug {
            applicationIdSuffix = ".dev"
        }
        // R8's shrinking and its rules (proguard-rules.pro), signed by the
        // upload key where there is one
        release {
            if (upload != null) signingConfig = signingConfigs.getByName("upload")
            isMinifyEnabled = true
            // the native libraries' symbols and debug information, unstripped,
            // in the bundle (BUNDLE-METADATA), for Play to symbolicate a
            // native crash with; what the phone installs is stripped
            ndk { debugSymbolLevel = "FULL" }
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    // Qualcomm's QNN libraries beside libpiquito_app.so, where a QNN build
    // put them (the encoder on a Snapdragon's NPU): extracted on install, as
    // when the NPU's skels were among them (they are in the assets now,
    // android/native.sh; packaged in place is untried), and packaged as
    // Qualcomm built them, unstripped
    packaging {
        jniLibs {
            useLegacyPackaging = true
            keepDebugSymbols += "**/libQnn*.so"
        }
    }
    // the screens drawn on the JVM (src/test, Shots), with the app's fonts
    testOptions {
        unitTests.isIncludeAndroidResources = true
        // Robolectric sets up its file descriptors through the JDK's internals
        unitTests.all { it.jvmArgs("--add-exports=java.base/jdk.internal.access=ALL-UNNAMED") }
    }
}

// what the release build packages from Maven, each module and its file, for
// notices.py's list of licenses: what resolves to a file, so neither a
// BOM nor a multiplatform module's metadata, whose code is its -android's
tasks.register("packaged") {
    val modules =
        configurations
            .named("releaseRuntimeClasspath")
            .flatMap { it.incoming.artifacts.resolvedArtifacts }
            .map { all ->
                all.map { "${it.id.componentIdentifier.displayName}\t${it.file}" }
                    .distinct()
                    .sorted()
            }
    val out = layout.buildDirectory.file("notices/packaged.txt")
    inputs.property("modules", modules)
    outputs.file(out)
    doLast { out.get().asFile.writeText(modules.get().joinToString("\n", postfix = "\n")) }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-ktx:1.19.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.17")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
