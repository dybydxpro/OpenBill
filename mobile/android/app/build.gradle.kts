import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.KeyStore

plugins {
    id("com.android.application")
}

// ABIs the Rust library is built for. Phones are arm64; add the x86_64
// emulator with `-PrustAbis=arm64-v8a,x86_64` (each ABI is a full build).
val rustAbis: List<String> = ((findProperty("rustAbis") as String?) ?: "arm64-v8a")
    .split(',').map { it.trim() }.filter { it.isNotEmpty() }
val rustTriples = mapOf(
    "arm64-v8a" to "aarch64-linux-android",
    "x86_64" to "x86_64-linux-android",
)
val minApi = 26
// The Cargo workspace (OpenBill/), two levels above mobile/android.
val workspaceDir = rootDir.resolve("../..").canonicalFile
// Where the built libOpenBill.so files go, per build type and ABI.
fun rustOut(profile: String): File = layout.buildDirectory.dir("rust/$profile").get().asFile

android {
    namespace = "com.OpenBill.app"
    compileSdk = 35
    // NDK 29 supports API levels up to 35, so the app targets API 35.
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "com.OpenBill.app"
        minSdk = minApi
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += rustAbis }
    }

    sourceSets {
        getByName("main") {
            java.directories.add("../../java")
            res.directories.add("../res")
        }
        getByName("debug") { jniLibs.directories.add(rustOut("debug").path) }
        getByName("release") { jniLibs.directories.add(rustOut("release").path) }
    }

    // Release key from the environment, so no path or password is in git
    // (the same variables the cargo-apk build used). Like cargo-apk, a
    // keystore with a single key needs no alias.
    val keystore = System.getenv("CARGO_APK_RELEASE_KEYSTORE")
    fun onlyAlias(path: String, password: String?): String? = runCatching {
        val store = KeyStore.getInstance(KeyStore.getDefaultType())
        File(path).inputStream().use { store.load(it, password?.toCharArray()) }
        store.aliases().toList().singleOrNull()
    }.getOrNull()
    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("CARGO_APK_RELEASE_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("OPENBILL_KEY_ALIAS")
                    ?: onlyAlias(keystore, storePassword)
                    ?: "OpenBill"
                keyPassword = System.getenv("OPENBILL_KEY_PASSWORD")
                    ?: System.getenv("CARGO_APK_RELEASE_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
            if (keystore != null) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // Google Drive sign-in (AuthorizationClient).
    implementation("com.google.android.gms:play-services-auth:22.0.0")
}

// --- The Rust library ------------------------------------------------------
//
// cargo builds libOpenBill.so for each ABI with the NDK's clang as linker and
// C compiler (SQLite, ring and the activity glue contain C), and the result is
// copied where the jniLibs of that build type are picked up.

val ndkDir = androidComponents.sdkComponents.ndkDirectory
val windows = System.getProperty("os.name").lowercase().contains("win")
val hostTag = when {
    windows -> "windows-x86_64"
    System.getProperty("os.name").lowercase().contains("mac") -> "darwin-x86_64"
    else -> "linux-x86_64"
}

for (profile in listOf("debug", "release")) {
    val profileTitle = profile.replaceFirstChar { it.uppercase() }
    val perAbi = rustAbis.map { abi ->
        val triple = rustTriples[abi] ?: error("No Rust target for ABI $abi")
        val abiTitle = abi.split('-', '_').joinToString("") { it.replaceFirstChar(Char::uppercase) }
        val outDir = rustOut(profile).resolve(abi)
        tasks.register<Exec>("cargo$profileTitle$abiTitle") {
            group = "rust"
            description = "Builds libOpenBill.so ($profile) for $abi"
            workingDir = workspaceDir
            commandLine(
                buildList {
                    addAll(listOf("cargo", "build", "-p", "app-mobile", "--lib", "--target", triple))
                    if (profile == "release") add("--release")
                }
            )
            // cargo decides what to rebuild.
            outputs.upToDateWhen { false }
            doFirst {
                val ndk = ndkDir.get().asFile
                val bin = ndk.resolve("toolchains/llvm/prebuilt/$hostTag/bin")
                val script = if (windows) ".cmd" else ""
                val exe = if (windows) ".exe" else ""
                val clang = bin.resolve("$triple$minApi-clang$script").path
                val clangxx = bin.resolve("$triple$minApi-clang++$script").path
                val key = triple.replace('-', '_')
                environment("CARGO_TARGET_${key.uppercase()}_LINKER", clang)
                environment("CC_$key", clang)
                environment("CXX_$key", clangxx)
                environment("AR_$key", bin.resolve("llvm-ar$exe").path)
                environment("ANDROID_NDK_ROOT", ndk.path)
                environment("ANDROID_NDK_HOME", ndk.path)
            }
            doLast {
                val built = workspaceDir.resolve("target/$triple/$profile/libOpenBill.so")
                val dest = outDir
                dest.mkdirs()
                Files.copy(
                    built.toPath(),
                    dest.resolve("libOpenBill.so").toPath(),
                    StandardCopyOption.REPLACE_EXISTING,
                )
            }
        }
    }
    tasks.register("cargo$profileTitle") {
        group = "rust"
        description = "Builds libOpenBill.so ($profile) for every ABI in rustAbis"
        dependsOn(perAbi)
    }
}

tasks.configureEach {
    when (name) {
        "mergeDebugJniLibFolders" -> dependsOn("cargoDebug")
        "mergeReleaseJniLibFolders" -> dependsOn("cargoRelease")
    }
}
