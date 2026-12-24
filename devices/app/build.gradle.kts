plugins {
    alias(libs.plugins.android.application)
    // AGP 9 provides built-in Kotlin; do not apply org.jetbrains.kotlin.android.
    alias(libs.plugins.compose.compiler)
}

val releaseKeystore = System.getenv("ANDROID_KEYSTORE_PATH")
val releaseKeystorePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
val releaseKeyAlias = System.getenv("ANDROID_KEY_ALIAS")
val releaseKeyPassword = System.getenv("ANDROID_KEY_PASSWORD")

// A bundled bridge is a separate executable, not a JNI library. Android must
// install it in the read-only nativeLibraryDir (never execute a writable copy).
val bridgeAbis = setOf("arm64-v8a", "x86_64")
val bridgeName = "libciacco_ytm_bridge.so"
val bridgeJniRoot = file("src/main/jniLibs")
val bridgeAssets = file("src/main/assets/plugins/yt-music")
val bridgePresent = bridgeAbis.any { bridgeJniRoot.resolve("$it/$bridgeName").isFile }
val bridgeRequired = System.getenv("CIACCO_REQUIRE_YTM_BRIDGE") == "1"

android {
    namespace = "io.ciacco.app"
    // Compose 1.13 requires compileSdk 37.1 (API 37 minor 1).
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "io.ciacco.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 50001
        versionName = "5.0.1"

        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }

        buildConfigField("String", "UPDATE_REPO", "\"dbqp01/ciacco\"")
    }

    flavorDimensions += "channel"
    productFlavors {
        create("github") {
            dimension = "channel"
        }
        create("play") {
            dimension = "channel"
        }
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = releaseKeystorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            // Use the release keystore whenever configured (CI / signed builds).
            // For local release profiling on a real device without a keystore, fall back
            // to the debug signing key so `adb install -r` preserves user data.
            signingConfig = signingConfigs.findByName("release")
                ?: if (System.getenv("CI") == null) signingConfigs.getByName("debug") else null
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            // Compressed JNI entries make AGP set extractNativeLibs=true when
            // the standalone sidecar is bundled. Core-only APKs keep mmap packaging.
            useLegacyPackaging = bridgePresent || bridgeRequired
            // Do not strip/change the executable after its build hash was recorded.
            keepDebugSymbols += "**/libciacco_ytm_bridge.so"
        }
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }

    lint {
        abortOnError = true
        checkReleaseBuilds = true
    }
}

// Fail early instead of shipping an APK whose native core silently never loads.
val checkNativeLibs = tasks.register("checkNativeLibs") {
    doFirst {
        val stagedBridge = bridgeAbis.filter { bridgeJniRoot.resolve("$it/$bridgeName").isFile }.toSet()
        if (bridgeRequired || stagedBridge.isNotEmpty() || bridgeAssets.exists()) {
            if (stagedBridge != bridgeAbis) {
                throw GradleException("Bundled bridge requires both Android ABIs; found $stagedBridge")
            }
            val metadata = listOf("manifest.json", "LICENSE", "NOTICE", "source.json")
            if (metadata.any { !bridgeAssets.resolve(it).isFile }) {
                throw GradleException("Missing bundled GPL bridge metadata. Run devices/tools/prepare-ytm-bridge.py.")
            }
        }
        val jniRoot = file("src/main/jniLibs")
        val found = jniRoot.walkTopDown()
            .filter { it.isFile && it.name == "libciacco_android_ffi.so" }
            .map { it.parentFile.name }
            .toSet()
        if (found.isEmpty()) {
            throw GradleException(
                "Missing Rust JNI libraries. Run devices/tools/build-native.sh " +
                    "(or devices/tools/build-native.ps1) before assembling the APK."
            )
        }
        if ((System.getenv("CI") != null || bridgeRequired || stagedBridge.isNotEmpty()) &&
            !found.containsAll(bridgeAbis)
        ) {
            throw GradleException(
                "CI or bundled bridge APK must package both core ABIs; found only ${found.joinToString()}. " +
                    "Run cargo ndk with -t arm64-v8a -t x86_64."
            )
        }
    }
}
tasks.named("preBuild") { dependsOn(checkNativeLibs) }

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.extended)

    implementation(libs.androidx.camera.core)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.camera.compose)
    implementation(libs.androidx.camera.view)
    implementation(libs.androidx.camera.mlkit.vision)
    implementation(libs.mlkit.barcode.scanning)
    implementation(libs.androidx.media3.session)

    implementation(libs.androidx.work.runtime.ktx)
    implementation(libs.kotlinx.coroutines.android)

    implementation("net.java.dev.jna:jna:5.17.0@aar")

    testImplementation(libs.junit)
    testImplementation("org.json:json:20240303")
}
