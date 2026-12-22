// The Android app: the web app in a WebView, served by the trusted Python client inside the same
// app. `apps/apk/README.md` explains the parts.
plugins {
    id("com.android.application")
    id("com.chaquo.python")
}

android {
    namespace = "com.host39.rolodex"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.host39.rolodex"
        minSdk = 33
        targetSdk = 36
        versionCode = 1
        versionName = "0.0.0"
        // Phones are arm64. The emulator check passes `-Pabi=x86_64`.
        ndk { abiFilters += providers.gradleProperty("abi").getOrElse("arm64-v8a") }
    }

    buildTypes {
        release {
            // Python finds Java classes by name, and the runtime outweighs the code R8 would remove.
            isMinifyEnabled = false
            // Android installs only signed APKs. App signing is out of scope (DotMCP app
            // distribution), so a release carries the build machine's debug key.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        warningsAsErrors = true
        abortOnError = true
        textReport = true
        // Dependabot follows versions, the app is for phones, and it does without Kotlin extensions.
        disable +=
            setOf(
                "OldTargetApi",
                "GradleDependency",
                "AndroidGradlePluginVersion",
                "ChromeOsAbiSupport",
                "UseKtx",
            )
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
}

// The shared client without its command line tools, the phone's own cipher and image decoder in
// place of the packages that have no Android build, and the built web app as package data.
val phonePython = layout.buildDirectory.dir("phone-python")
val gatherPython = tasks.register<Sync>("gatherPython") {
    val web = file("../../web/dist")
    from("../../client") {
        include("rolodex/*.py")
        exclude("**/cli.py", "**/mcp_server.py", "**/phone.py", "**/sealing.py", "**/images.py")
    }
    from("src/main/python")
    from(web) { into("rolodex_web") }
    into(phonePython)
    doFirst {
        check(web.resolve("index.html").isFile) {
            "Build the web app first: pnpm --filter @rolodex/web build"
        }
    }
}

chaquopy {
    defaultConfig { version = "3.12" }
    sourceSets.named("main") { setSrcDirs(listOf(phonePython)) }
}

tasks.configureEach {
    if (name.startsWith("merge") && name.endsWith("PythonSources")) dependsOn(gatherPython)
}
