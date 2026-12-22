import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

val play = providers.gradleProperty("nightglassPlay").orNull == "true"

android {
    sourceSets.getByName("main").java.srcDir(if (play) "src/play/java" else "src/direct/java")
    if (play) {
        sourceSets.getByName("main").res.srcDir("src/play/res")
        sourceSets.getByName("test").java.srcDir("src/playTest/java")
    }
    if (play) sourceSets.getByName("release").manifest.srcFile("src/play/AndroidManifest.xml")
    compileSdk = 36
    namespace = "dev.marcdown.nightglass"
    defaultConfig {
        // IPTV panels serve their playlists and streams over plain http: release builds must play them too.
        manifestPlaceholders["usesCleartextTraffic"] = "true"
        val migration = providers.gradleProperty("nightglassMigration").orNull == "true"
        require(!play || !migration)
        buildConfigField("boolean", "PLAY_STORE", play.toString())
        applicationId = if (migration) "com.marcdownhq.nightglass" else "dev.marcdown.nightglass"
        manifestPlaceholders["migration"] = migration
        manifestPlaceholders["appLabel"] = if (migration) "Nightglass Migration" else "@string/app_name"
        minSdk = 24
        targetSdk = 36
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt() + if (play) 4 else 0
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

// The build scripts of wry, tauri and the app write these files after the time Cargo compares them with. Unless they
// look older, Cargo compiles all three again when Gradle asks for the library tauri has just built.
tasks.withType<BuildTask>().configureEach {
    val generated = files(
        fileTree("src/main/java/dev/marcdown/nightglass/generated"),
        "tauri.build.gradle.kts",
        "../tauri.settings.gradle",
        fileTree("../../../binaries"),
    )
    doFirst { generated.forEach { it.setLastModified(1_000_000_000_000) } }
}

// The JVM verifier is called through JNI. Keep it in sync with the Rust dependency.
repositories {
    maven {
        url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
        content { includeModule("org.rustls", "rustls-platform-verifier") }
    }
}
val verifierVersion = providers.fileContents(layout.projectDirectory.file("../../../../Cargo.lock"))
    .asText.get().lineSequence()
    .dropWhile { it != "name = \"rustls-platform-verifier-android\"" }
    .first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')

dependencies {
    if (play) {
        implementation("com.android.billingclient:billing:9.2.1")
        implementation("androidx.work:work-runtime:2.10.1")
    }
    implementation("org.rustls:rustls-platform-verifier:$verifierVersion")
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-exoplayer-hls:1.5.1")
    implementation("androidx.media3:media3-exoplayer-dash:1.5.1")
    implementation("androidx.media3:media3-ui:1.5.1")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
