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

rootProject.name = "xflow-android-build"

include(":xflow-android")
include(":ime")
include(":app")

project(":xflow-android").projectDir = file("../../bindings/android")
project(":ime").projectDir = file("../../ime/android")
project(":app").projectDir = file("app")
