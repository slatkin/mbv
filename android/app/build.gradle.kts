plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Optional single-ABI CMake build, used by the fast emulator/TV deploy targets.
// Unset means CMake builds every ABI listed in `ndk.abiFilters`.
val snapclientAbi: String? = providers.gradleProperty("mbv.snapclientAbi").orNull

android {
    namespace = "io.github.slatkin.mbv"
    compileSdk {
        version = release(37) {
            minorApiLevel = 2
        }
    }
    buildToolsVersion = "36.0.0"
    ndkVersion = "27.0.12077973"

    defaultConfig {
        applicationId = "io.github.slatkin.mbv"
        minSdk = 26
        targetSdk = 35
        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
        externalNativeBuild {
            cmake {
                arguments += listOf(
                    "-DANDROID_STL=c++_static",
                    "-DBUILD_SERVER=OFF",
                    "-DBUILD_TESTS=OFF",
                    "-DBUILD_WITH_SSL=OFF",
                    "-DBUILD_WITH_AVAHI=OFF",
                )
                snapclientAbi?.let { abiFilters += it }
            }
        }
    }

    buildFeatures {
        prefab = true
    }

    externalNativeBuild {
        cmake {
            path = file("../snapcast/CMakeLists.txt")
            version = "4.4.5"
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        abortOnError = true
        checkReleaseBuilds = true
    }
}

dependencies {
    implementation("dev.jdtech.mpv:libmpv:1.1.0")
    implementation("com.github.badaix:oboe:1.9.0@aar")
    implementation("com.github.badaix:boost:1.85.0@aar")
    implementation("com.github.badaix:flac:1.4.2@aar")
    implementation("com.github.badaix:ogg:1.3.5@aar")
    implementation("com.github.badaix:opus:1.1.2@aar")
    implementation("com.github.badaix:soxr:0.1.3@aar")
    implementation("com.github.badaix:tremor:1.0.1@aar")
    implementation("com.github.badaix:vorbis:1.3.7@aar")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.tv:tv-material:1.1.0")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
}
