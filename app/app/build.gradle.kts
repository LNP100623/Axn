import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.Hyper.Axn"
    // miuix 0.9.5 依赖 Compose 1.13，要求 compileSdk ≥ 37.1；SDK 只有 37.2 目录，故用次版本号指定
    compileSdk = 37
    compileSdkMinor = 2

    defaultConfig {
        applicationId = "com.Hyper.Axn"
        minSdk = 28
        targetSdk = 37
        versionCode = 10
        versionName = "1.6.1"
        resourceConfigurations += listOf("zh", "en")
    }

    signingConfigs {
        create("release") {
            val f = rootProject.file("signing.properties")
            if (f.exists()) {
                val p = Properties().apply { f.inputStream().use { load(it) } }
                storeFile = rootProject.file(p.getProperty("storeFile"))
                storePassword = p.getProperty("storePassword")
                keyAlias = p.getProperty("keyAlias")
                keyPassword = p.getProperty("keyPassword")
            }
        }
    }

    // 设备只有 arm64，其它架构的 native 库全部不要
    defaultConfig {
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { compose = true }

    packaging {
        resources {
            // 这些是构建期元数据，运行期完全用不到
            excludes += setOf(
                // 依赖的许可证副本：每个依赖一份 3.5KB，运行期完全用不到
                "META-INF/**/LICENSE.txt",
                "META-INF/LICENSE*",
                "META-INF/*.version",
                "META-INF/**/*.version",
                "META-INF/*.kotlin_module",
                "META-INF/**/*.kotlin_module",
                "META-INF/AL2.0",
                "META-INF/LGPL2.1",
                "DebugProbesKt.bin",
                "kotlin/**",
                "**/*.kotlin_metadata",
                "**/*.kotlin_builtins",
            )
        }
    }

}

dependencies {
    // 不引 compose-bom：miuix 自带 Compose 1.12 传递依赖，bom 会把版本压低导致冲突
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.9.3")

    // miuix：UI + glass（悬浮毛玻璃低栏）。glass 0.9.5 起才有，故一并升级
    implementation("top.yukonga.miuix.kmp:miuix-ui:0.9.5-rc03")
    implementation("top.yukonga.miuix.kmp:miuix-glass:0.9.5-rc03")

    // 协程：用 Android 自带 core 版本即可，不额外引 kotlinx-coroutines-android 全量
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")

    // 不要 okhttp：执行 root 命令走 Runtime.exec 即可
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}
