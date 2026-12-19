pluginManagement {
    repositories {
        google()
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        ivy {
            name = "snapcastDeps"
            url = uri("https://github.com/snapcast/snapcast-deps/releases/download/")
            patternLayout {
                artifact("v0.29.0/[module]-[revision].[ext]")
            }
            metadataSources {
                artifact()
            }
            content {
                includeGroup("com.github.badaix")
            }
        }
    }
}

rootProject.name = "mbv-android"

include(":app")
