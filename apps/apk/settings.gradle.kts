// Each repository is asked only for its own packages, so an outage of one does not hide the others.
pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("androidx?\\..*")
                includeGroupByRegex("com\\.(android|google)\\b.*")
            }
        }
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google {
            content {
                includeGroupByRegex("androidx?\\..*")
                includeGroupByRegex("com\\.(android|google)\\b.*")
            }
        }
        mavenCentral()
    }
}

rootProject.name = "rolodex-android"
include(":app")
