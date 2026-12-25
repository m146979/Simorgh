buildscript {
    repositories {
        // Local patch: dl.google.com unreachable here; Aliyun Google mirror.
        maven { url = uri("https://maven.aliyun.com/repository/google") }
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.5.2")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")
    }
}

allprojects {
    repositories {
        // Local patch: dl.google.com unreachable here; Aliyun Google mirror.
        maven { url = uri("https://maven.aliyun.com/repository/google") }
        mavenCentral()
    }
}

tasks.register("clean").configure {
    delete("build")
}

