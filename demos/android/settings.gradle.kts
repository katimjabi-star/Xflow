pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "xvoice-android-build"

include(":xvoice-android")
include(":ime")
include(":app")

project(":xvoice-android").projectDir = file("../../bindings/android")
project(":ime").projectDir = file("../../ime/android")
project(":app").projectDir = file("app")
