// Android packaging for OpenBill. Gradle compiles the Java helpers in
// mobile/java, builds the Rust library with cargo (see app/build.gradle.kts),
// and pulls in Google Play services for Google Drive sign-in.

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

rootProject.name = "OpenBill"
include(":app")
