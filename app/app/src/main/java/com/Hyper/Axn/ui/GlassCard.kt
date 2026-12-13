package com.Hyper.Axn.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import top.yukonga.miuix.kmp.basic.CardColors
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.SmallTitle
import top.yukonga.miuix.kmp.theme.MiuixTheme

/**
 * 半透明卡片配色。
 *
 * 卡片默认用不透明的 surfaceContainer，会完全盖住背景图/渐变，
 * 用户设了背景却看不到。这里按 appearance.glassAlpha 给卡片也上透明度，
 * 让背景能透上来；文字色仍取主题前景色，保证对比度。
 */
@Composable
fun glassCardColors(): CardColors {
    val appearance = LocalAppearance.current
    val dark = LocalIsDark.current
    val scheme = MiuixTheme.colorScheme
    val alpha = (appearance.glassAlpha * 0.85f).coerceIn(0.25f, 0.92f)
    val base = if (dark) scheme.surfaceContainer else Color.White
    val color = base.copy(alpha = alpha)
    return CardDefaults.defaultColors(color = color, contentColor = scheme.onSurfaceContainer)
}

/**
 * 分组小标题。
 *
 * miuix 默认用低对比的前景色，直接叠在渐变背景上几乎看不清，
 * 这里改用随明暗切换的高对比色。
 */
@Composable
fun GroupTitle(text: String) {
    val dark = LocalIsDark.current
    val scheme = MiuixTheme.colorScheme
    SmallTitle(
        text = text,
        textColor = if (dark) Color.White.copy(alpha = 0.92f) else scheme.onSurfaceContainer,
    )
}