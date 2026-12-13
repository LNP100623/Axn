package com.Hyper.Axn.ui

import android.app.Activity
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import com.Hyper.Axn.AppState
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Slider
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TopAppBar
import top.yukonga.miuix.kmp.theme.MiuixTheme

/** 作者与社群链接已移到 AboutPage，这里只保留设置项 */

@Composable
fun SettingsPage(app: AppState, onOpenAbout: () -> Unit) {
    val a = app.appearance
    val ctx = LocalContext.current

    // 卸载确认弹窗。不进 if(show)：OverlayDialog 靠 show 参数跑进出场动画
    var showUninstall by remember { mutableStateOf(false) }

    val pickImage = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) {
            val saved = AppearanceStore.importBgImage(ctx, uri)
            if (saved != null) {
                app.updateAppearance(a.copy(bgMode = BgMode.Image, bgImageUri = saved))
            }
        }
    }

    Scaffold(
        containerColor = androidx.compose.ui.graphics.Color.Transparent,
        topBar = {
            TopAppBar(
                title = "外观设置",
                color = androidx.compose.ui.graphics.Color.Transparent,
            )
        },
    ) { inner ->
        Box(modifier = Modifier.fillMaxSize()) {
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(inner),
                contentPadding = PaddingValues(bottom = 120.dp),
            ) {
                item { GroupTitle("主题") }
                item {
                    Card(colors = glassCardColors()) {
                        SegmentedRow(
                            options = listOf(
                                ThemeMode.FollowSystem to "跟随系统",
                                ThemeMode.Light to "浅色",
                                ThemeMode.Dark to "深色",
                            ),
                            selected = a.themeMode,
                            onSelect = { app.updateAppearance(a.copy(themeMode = it)) },
                        )
                    }
                }

                item { GroupTitle("背景") }
                item {
                    Card(colors = glassCardColors()) {
                        SegmentedRow(
                            options = listOf(
                                BgMode.None to "纯色",
                                BgMode.Gradient to "渐变",
                                BgMode.Image to "图片",
                            ),
                            selected = a.bgMode,
                            onSelect = { mode ->
                                if (mode == BgMode.Image) {
                                    pickImage.launch(arrayOf("image/*"))
                                } else {
                                    app.updateAppearance(a.copy(bgMode = mode))
                                }
                            },
                        )
                        if (a.bgMode == BgMode.Image) {
                            ActionRow("重新选择图片") {
                                pickImage.launch(arrayOf("image/*"))
                            }
                        }
                    }
                }

                item { GroupTitle("模糊与透明度") }
                item {
                    Card(colors = glassCardColors()) {
                        ToggleRow(
                            title = "背景模糊",
                            summary = if (a.blurEnabled) "模糊半径 ${a.blurRadius.toInt()} dp" else "已关闭",
                            checked = a.blurEnabled,
                            onChange = { app.updateAppearance(a.copy(blurEnabled = it)) },
                        )
                        if (a.blurEnabled) {
                            SliderRow(
                                label = "模糊半径",
                                value = a.blurRadius,
                                range = 0f..40f,
                                onChange = { app.updateAppearance(a.copy(blurRadius = it)) },
                            )
                        }
                        SliderRow(
                            label = "界面不透明度",
                            value = a.glassAlpha,
                            range = 0.3f..1f,
                            onChange = { app.updateAppearance(a.copy(glassAlpha = it)) },
                        )
                    }
                }

                item { GroupTitle("底部导航栏") }
                item {
                    Card(colors = glassCardColors()) {
                        ToggleRow(
                            title = "低栏毛玻璃",
                            summary = if (a.barBlur) "实时采样背后内容做玻璃模糊" else "关闭后改用主题实色填充",
                            checked = a.barBlur,
                            onChange = { app.updateAppearance(a.copy(barBlur = it)) },
                        )
                    }
                }

                item { GroupTitle("其他") }
                item {
                    Card(colors = glassCardColors()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenAbout() }
                                .padding(horizontal = 16.dp, vertical = 15.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(text = "关于", style = MiuixTheme.textStyles.body1)
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    text = "作者、反馈渠道与技术信息",
                                    style = MiuixTheme.textStyles.footnote1,
                                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                                )
                            }
                            Text(
                                text = "›",
                                style = MiuixTheme.textStyles.title3,
                                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                            )
                        }
                    }
                }

                item { GroupTitle("卸载") }
                item {
                    Card(colors = glassCardColors()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !app.uninstalling) { showUninstall = true }
                                .padding(horizontal = 16.dp, vertical = 15.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "卸载模块",
                                    style = MiuixTheme.textStyles.body1,
                                    color = MiuixTheme.colorScheme.error,
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    text = "停止守护进程、恢复系统旋转设置，并删除全部配置与本应用",
                                    style = MiuixTheme.textStyles.footnote1,
                                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                                )
                            }
                        }
                    }
                }
            }

            // 弹窗放在 LazyColumn 外、Scaffold 内容内：OverlayDialog 靠 Scaffold 的
            // MiuixPopupHost 渲染，放进列表会被裁剪、放外面弹不出来。
            UninstallDialog(
                show = showUninstall,
                busy = app.uninstalling,
                onDismiss = { showUninstall = false },
                onConfirm = {
                    showUninstall = false
                    app.uninstallAll()
                },
            )
        }
    }
}

/**
 * 卸载确认弹窗。
 *
 * 不用 miuix 的 OverlayDialog / WindowDialog：这两个都要靠 Scaffold 的弹窗宿主
 * 或独立窗口层，在本 App 的 layerBackdrop 录制层里弹不出来（实测点了没反应）。
 * 这里直接用 Compose 原生 Box 叠一层遮罩，水滴感用 scaleIn 的过冲曲线模拟。
 * 15s 内不操作自动取消。
 */
@Composable
private fun UninstallDialog(
    show: Boolean,
    busy: Boolean,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    var remain by remember(show) { mutableStateOf(15) }

    LaunchedEffect(show) {
        if (!show) return@LaunchedEffect
        remain = 15
        while (remain > 0) {
            delay(1000)
            remain--
        }
        onDismiss()
    }

    AnimatedVisibility(
        visible = show,
        enter = fadeIn(tween(180)) + scaleIn(
            initialScale = 0.82f,
            animationSpec = tween(260, easing = androidx.compose.animation.core.CubicBezierEasing(0.2f, 1.3f, 0.4f, 1f)),
        ),
        exit = fadeOut(tween(160)) + scaleOut(
            targetScale = 0.9f,
            animationSpec = tween(160),
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                // 点遮罩关闭。用 pointerInput 而不是 clickable：不会抢子卡片的手势
                .pointerInput(busy) {
                    if (!busy) {
                        detectTapGestures { onDismiss() }
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            // 遮罩底色：不挡背景渐变，只压暗一层
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer { alpha = 0.42f }
                    .background(Color.Black),
            )

            // 弹窗卡片。外层 clickable 空实现，挡住点击穿透到遮罩
            Card(
                modifier = Modifier
                    .padding(horizontal = 32.dp)
                    .clickable(enabled = false) {},
                colors = glassCardColors(),
            ) {
                Column(modifier = Modifier.padding(20.dp)) {
                    Text(
                        text = "卸载模块？",
                        style = MiuixTheme.textStyles.title3,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "将停止方向锁定、恢复系统旋转与刷新率设置，删除 games.conf 等全部配置，" +
                            "最后卸载本应用。此操作不可撤销，完成后需重启手机才能彻底移除模块。",
                        style = MiuixTheme.textStyles.body2,
                        color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    )
                    if (!busy) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = "${remain} 秒后自动取消",
                            style = MiuixTheme.textStyles.footnote1,
                            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        TextButton(
                            text = "取消",
                            onClick = onDismiss,
                            enabled = !busy,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(
                            text = if (busy) "卸载中…" else "确认卸载",
                            onClick = onConfirm,
                            enabled = !busy,
                            colors = ButtonDefaults.textButtonColors(
                                color = MiuixTheme.colorScheme.error,
                            ),
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}


/** 三段式选择，用于主题与背景类型 */
@Composable
private fun <T> SegmentedRow(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        options.forEach { (value, label) ->
            val active = value == selected
            Card(
                modifier = Modifier.weight(1f),
                colors = top.yukonga.miuix.kmp.basic.CardDefaults.defaultColors(
                    color = (if (active) MiuixTheme.colorScheme.primary
                    else MiuixTheme.colorScheme.secondaryContainer)
                        .copy(alpha = if (active) 0.92f else LocalAppearance.current.glassAlpha),
                ),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onSelect(value) }
                        .padding(vertical = 12.dp),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = label,
                        style = MiuixTheme.textStyles.body2,
                        color = if (active) MiuixTheme.colorScheme.onPrimary
                        else MiuixTheme.colorScheme.onSurfaceContainer,
                    )
                }
            }
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    summary: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(text = title, style = MiuixTheme.textStyles.body1)
            Spacer(Modifier.height(2.dp))
            Text(
                text = summary,
                style = MiuixTheme.textStyles.footnote1,
                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            )
        }
        Spacer(Modifier.width(12.dp))
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

@Composable
private fun SliderRow(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = label,
                style = MiuixTheme.textStyles.body1,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = if (range.endInclusive <= 1f) "${(value * 100).toInt()}%"
                else "${value.toInt()} dp",
                style = MiuixTheme.textStyles.footnote1,
                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            )
        }
        Slider(
            value = value,
            onValueChange = onChange,
            valueRange = range,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun ActionRow(label: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.End,
    ) {
        TextButton(text = label, onClick = onClick)
    }
}
