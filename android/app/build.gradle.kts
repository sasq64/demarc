plugins {
    id("com.android.application")
}

android {
    namespace = "com.demarc.c64"
    compileSdk = 36

    // Without this AGP cannot find llvm-strip and packages the .so unstripped.
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "se.minnberg.demarc"
        // Matches the `-P` handed to cargo-ndk in scripts/run-android.sh.
        minSdk = 26
        targetSdk = 36
        // Play rejects an upload whose versionCode it has seen: -PversionCode=N.
        versionCode = project.findProperty("versionCode")?.toString()?.toInt() ?: 1
        versionName = "0.2.1"
        ndk {
            abiFilters += listOf(project.findProperty("abi")?.toString() ?: "arm64-v8a")
        }
    }

    // The Play upload key; its location and password live in ~/.gradle/gradle.properties.
    val uploadStore = project.findProperty("demarcUploadStoreFile")?.toString()
    signingConfigs {
        // Checked in, so every machine signs the .dev build alike.
        getByName("debug") {
            storeFile = rootProject.file("debug.keystore")
        }
        if (uploadStore != null) {
            create("upload") {
                storeFile = file(uploadStore)
                storePassword = project.property("demarcUploadStorePassword").toString()
                keyAlias = project.property("demarcUploadKeyAlias").toString()
                keyPassword = storePassword
            }
        }
    }

    buildFeatures {
        buildConfig = true
    }

    // The crate of a flavour, as the name of its library.
    fun com.android.build.api.dsl.ApplicationProductFlavor.library(name: String) {
        manifestPlaceholders["library"] = name
        buildConfigField("String", "LIBRARY", "\"$name\"")
    }

    flavorDimensions += "device"
    productFlavors {
        create("phone") {
            dimension = "device"
            library("minimarc")
        }
        // The VR app, see docs/QUEST.md. Installs beside the panel.
        create("quest") {
            dimension = "device"
            applicationIdSuffix = ".quest"
            library("demarc_vr")
            // The newest an immersive app may target.
            targetSdk = 34
        }
    }

    buildTypes {
        // Installs beside the Play version; the native code is optimized too.
        debug {
            applicationIdSuffix = ".dev"
            versionNameSuffix = "-dev"
            isJniDebuggable = true
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("upload") ?: signingConfigs.getByName("debug")
        }
    }

    androidResources {
        // The VR models, mapped straight out of the APK.
        noCompress += "pack"
    }

    packaging {
        jniLibs {
            // Uncompressed, so the libretro core can be dlopen'd straight out
            // of the APK rather than extracted first.
            useLegacyPackaging = false
        }
    }
}

// MiniActivity extends the platform NativeActivity: no AndroidX needed.
dependencies {
    "questImplementation"("org.khronos.openxr:openxr_loader_for_android:1.1.65")
}
