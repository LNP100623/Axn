package com.Hyper.Axn.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.theme.darkColorScheme
import top.yukonga.miuix.kmp.theme.lightColorScheme

/** 品牌蓝与渐变三色，与模块 WebUI 一致 */
val BrandBlue = Color(0xFF5C6DF6)
val BrandPurple = Color(0xFF8B5CF6)
val BrandCyan = Color(0xFF22D3EE)

/**
 * 纯色背景的底色。
 *
 * 不用 `MiuixTheme.colorScheme.surface`：那是给卡片用的，直接铺满整屏
 * 会和卡片同色、玻璃层次糊成一片。这里取比 surface 略深/略浅一档的中性色，
 * 让卡片浮起来但不刺眼。
 */
val SolidBgDark = Color(0xFF111114)
val SolidBgLight = Color(0xFFF4F5F8)

/** 当前外观设置，供各页面取玻璃透明度等参数 */
val LocalAppearance = staticCompositionLocalOf { Appearance() }

/** 当前是否深色（由 ThemeMode 解析后的结果），供页面决定遮罩颜色 */
val LocalIsDark = staticCompositionLocalOf { true }

@Composable
fun HyperAxnTheme(appearance: Appearance, content: @Composable () -> Unit) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (appearance.themeMode) {
        ThemeMode.FollowSystem -> systemDark
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }

    val scheme = if (dark) {
        darkColorScheme(primary = BrandBlue, primaryVariant = BrandBlue)
    } else {
        lightColorScheme(primary = BrandBlue, primaryVariant = BrandBlue)
    }

    CompositionLocalProvider(
        LocalAppearance provides appearance,
        LocalIsDark provides dark,
    ) {
        MiuixTheme(colors = scheme, content = content)
    }
}
