package com.Hyper.Axn.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.captionBar
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.Hyper.Axn.AppState
import com.Hyper.Axn.Paths
import top.yukonga.miuix.kmp.basic.SnackbarHost
import top.yukonga.miuix.kmp.basic.SnackbarHostState
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.blur.rememberLayerBackdrop
import top.yukonga.miuix.kmp.glass.GlassNavigationBar
import top.yukonga.miuix.kmp.glass.GlassNavigationItem
import top.yukonga.miuix.kmp.material.GlassShape

private enum class Tab(val label: String) {
    Home("主页"),
    Apps("应用"),
    Log("日志"),
    Settings("设置"),
}

@Composable
fun AppRoot(app: AppState) {
    var tab by remember { mutableStateOf(Tab.Home) }
    // 设置页内部的子页面；null 表示停在设置主页
    var showAbout by remember { mutableStateOf(false) }
    val appearance = app.appearance

    // 应用页需要用设备已装应用填列表，首次切过去时拉一次
    LaunchedEffect(tab) {
        if (tab == Tab.Apps) app.loadApps()
    }

    // 操作结果反馈：AppState.message 是一次性的，播完就清，
    // 否则同一句提示在下次重组时还会再弹一次。
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(app.message) {
        val m = app.message ?: return@LaunchedEffect
        snackbar.showSnackbar(m)
        app.clearMessage()
    }

    // 返回键 / 侧边滑动：先退子页面，再回主页，只有主页才真的退出。
    // 不加这个的话，在设置页或应用页滑一下就整个 App 退到桌面了。
    BackHandler(enabled = showAbout || tab != Tab.Home) {
        when {
            showAbout -> showAbout = false
            else -> tab = Tab.Home
        }
    }

    // 背景与页面录进同一个 layer，供低栏采样。低栏本身必须在记录层之外，
    // 否则会把上一次的自己录进 backdrop，采样出递归的模糊结果。
    val backdrop = rememberLayerBackdrop()

    Box(modifier = Modifier.fillMaxSize()) {
        Box(modifier = Modifier.fillMaxSize().layerBackdrop(backdrop)) {
            AppBackground(appearance) {
                when (tab) {
                    Tab.Home -> HomePage(
                        state = app.state,
                        root = app.root,
                        device = app.device,
                        onToggleLock = { on -> app.toggleFlag(Paths.LOCK_ENABLED, on) },
                        onToggleKeepOrient = { on -> app.toggleFlag(Paths.KEEP_ORIENT_LOCK, on) },
                        onToggleDebug = { on -> app.toggleFlag(Paths.DEBUG_FLAG, on) },
                        onForceFps = { fps -> app.setForceFps(fps) },
                        onToggleDiehot = { on -> app.setFpsDiehot(on) },
                        onRestart = { app.restartLockd() },
                        onRefresh = { app.refreshAsync() },
                    )
                    Tab.Apps -> AppListPage(
                        games = app.state.games,
                        fetch = app.apps,
                        loading = app.appsLoading,
                        onPick = { pkg, uid -> app.addGame(pkg, uid) },
                        onRemove = { pkg, uid -> app.removeGame(pkg, uid) },
                        onSaveDirection = { pkg, uid, dir -> app.setGameDirection(pkg, uid, dir) },
                        onReload = { app.loadApps(force = true) },
                    )
                    Tab.Settings -> if (showAbout) {
                        AboutPage(app.state.version) { showAbout = false }
                    } else {
                        SettingsPage(app) { showAbout = true }
                    }
                    Tab.Log -> LogPage(
                        tailLog = { n -> app.tailLog(n) },
                        onExport = { app.exportLog { } },
                        exporting = app.exporting,
                    )
                }
            }
        }

        // 提示条浮在导航栏上方，避开手势条
        SnackbarHost(
            state = snackbar,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(horizontal = 16.dp)
                .padding(bottom = 88.dp)
                .windowInsetsPadding(
                    WindowInsets.navigationBars.union(WindowInsets.captionBar)
                        .only(WindowInsetsSides.Bottom)
                ),
        )

        val items = listOf(
            GlassNavigationItem(NavIcons.Home, Tab.Home.label, Tab.Home.label),
            GlassNavigationItem(NavIcons.Apps, Tab.Apps.label, Tab.Apps.label),
            GlassNavigationItem(NavIcons.Log, Tab.Log.label, Tab.Log.label),
            GlassNavigationItem(NavIcons.Settings, Tab.Settings.label, Tab.Settings.label),
        )

        GlassNavigationBar(
            items = items,
            selectedIndex = tab.ordinal,
            onSelect = { tab = Tab.entries[it]; showAbout = false },
            // 关掉模糊时传 null：改走主题实色填充，不再采样背景
            backdrop = if (appearance.barBlur) backdrop else null,
            // miuix 默认会在胶囊下多留 20dp 的空，看起来没贴边；
            // 关掉它，底部只让出系统手势条/导航条的高度
            defaultWindowInsetsPadding = false,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(horizontal = 24.dp)
                // 悬浮胶囊不贴底，抬一层免得压在手势条上
                .padding(bottom = 16.dp)
                .windowInsetsPadding(
                    WindowInsets.navigationBars.union(WindowInsets.captionBar)
                        .only(WindowInsetsSides.Bottom)
                ),
            shape = GlassShape(CornerSize(50), CornerSize(50), CornerSize(50), CornerSize(50)),
            // 玻璃材质自带色调，设置里的不透明度直接当材质透明度倍数用
            alpha = appearance.glassAlpha,
            selectedColor = BrandBlue,
        )
    }
}
