import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.xvoice.android"
    compileSdk = 36

    defaultConfig {
        minSdk = 26
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

val syncGeneratedBindings by tasks.registering(Copy::class) {
    from(layout.projectDirectory.file("generated/uniffi/xvoice_ffi/xvoice_ffi.kt"))
    into(layout.projectDirectory.dir("src/main/kotlin/uniffi/xvoice_ffi"))
}

tasks.named("preBuild") {
    dependsOn(syncGeneratedBindings)
}

dependencies {
    api("net.java.dev.jna:jna:5.17.0@aar")
    implementation("androidx.annotation:annotation:1.9.1")
}
