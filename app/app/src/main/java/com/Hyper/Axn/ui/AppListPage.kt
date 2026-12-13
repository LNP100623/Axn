package com.Hyper.Axn.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.Hyper.Axn.AppEntry
import com.Hyper.Axn.AppFetchResult
import com.Hyper.Axn.GameConfig
import com.Hyper.Axn.InstalledApps
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TopAppBar
import top.yukonga.miuix.kmp.theme.MiuixTheme

/** 列表筛选：只看用户应用 / 只看系统应用 / 全部 */
private enum class AppFilter(val label: String) {
    User("用户应用"),
    System("系统应用"),
    All("全部"),
}

@Composable
fun AppListPage(
    games: List<GameConfig>,
    fetch: AppFetchResult?,
    loading: Boolean,
    onPick: (String, Int) -> Unit,
    onRemove: (String, Int) -> Unit,
    onSaveDirection: (String, Int, Int) -> Unit,
    onReload: () -> Unit,
) {
    var filter by remember { mutableStateOf(AppFilter.User) }
    // 搜索词：同时匹配应用名与包名（都不区分大小写）。
    // 用 String 版 TextField 而不是 rememberTextFieldState：后者会把 Compose
    // 新的文本输入框架（TextFieldState/选区/手柄）整块带进 dex，实测 +340KB。
    var query by remember { mutableStateOf("") }
    // 正在编辑方向的应用实例；null 表示对话框关闭
    var editing by remember { mutableStateOf<Pair<String, Int>?>(null) }

    // 已配置行、可添加行与弹窗都要查图标/名称，提到列表外面算一次
    val entries = fetch?.apps.orEmpty().associateBy { it.key }


    Scaffold(
        containerColor = Color.Transparent,
        topBar = {
            TopAppBar(
                title = "应用列表",
                color = Color.Transparent,
                actions = {
                    TextButton(
                        text = if (loading) "加载中" else "刷新",
                        onClick = { if (!loading) onReload() },
                    )
                },
            )
        },
    ) { inner ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(inner),
            contentPadding = PaddingValues(bottom = 120.dp),
        ) {
            item {
                Card(colors = glassCardColors()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        AppFilter.entries.forEach { f ->
                            val active = f == filter
                            FilterChip(
                                label = f.label,
                                active = active,
                                modifier = Modifier.weight(1f),
                                onClick = { filter = f },
                            )
                        }
                    }
                }
            }

            item {
                Card(colors = glassCardColors()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        BasicTextField(
                            value = query,
                            onValueChange = { query = it },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                            textStyle = MiuixTheme.textStyles.body2.copy(
                                color = MiuixTheme.colorScheme.onSurfaceContainer,
                            ),
                            cursorBrush = androidx.compose.ui.graphics.SolidColor(
                                MiuixTheme.colorScheme.primary,
                            ),
                            // 用 BasicTextField 而不是 miuix 的 TextField：后者会把整套
                            // 文本输入状态框架带进 dex，实测 +300KB 以上，这里只需一行搜索
                            decorationBox = { inner ->
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(MiuixTheme.colorScheme.secondaryContainer)
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                ) {
                                    if (query.isEmpty()) {
                                        Text(
                                            text = "搜索应用名或包名",
                                            style = MiuixTheme.textStyles.body2,
                                            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                                        )
                                    }
                                    inner()
                                }
                            },
                        )
                        if (query.isNotEmpty()) {
                            TextButton(text = "清除", onClick = { query = "" })
                        }
                    }
                }
            }

            fetch?.problem?.let { msg ->
                item { GroupTitle("提示") }
                item {
                    Card(colors = glassCardColors()) {
                        Text(
                            text = msg,
                            style = MiuixTheme.textStyles.body2,
                            color = MiuixTheme.colorScheme.error,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            }

            // 搜索命中：应用名或包名包含关键词即算（都不区分大小写）
            fun matches(pkg: String, label: String?): Boolean {
                if (query.isEmpty()) return true
                val q = query.lowercase()
                return pkg.lowercase().contains(q) || label.orEmpty().lowercase().contains(q)
            }

            val shownGames = games.filter { g ->
                val entry = entries["${g.pkg}@${g.userId}"]
                matches(g.pkg, entry?.label)
            }

            item { GroupTitle("已配置（${shownGames.size}${if (query.isNotEmpty()) " / ${games.size}" else ""}）") }
            if (shownGames.isEmpty()) {
                item {
                    Card(colors = glassCardColors()) {
                        Text(
                            text = if (query.isNotEmpty()) "没有匹配「$query」的已配置应用。"
                            else "还没有添加应用。在下方列表里点一下即可加入。",
                            style = MiuixTheme.textStyles.footnote1,
                            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            }
            items(shownGames) { g ->
                val entry = entries["${g.pkg}@${g.userId}"]
                GameEntryRow(
                    label = entry?.label ?: g.pkg,
                    pkg = g.pkg,
                    icon = entry?.icon,
                    subtitle = describeDirection(g, entry?.userLabel),
                    trailing = {
                        TextButton(text = "移除", onClick = { onRemove(g.pkg, g.userId) })
                    },
                    onClick = { editing = g.pkg to g.userId },
                )
            }

            val candidates = fetch?.apps.orEmpty().filter { app ->
                val passFilter = when (filter) {
                    AppFilter.User -> !app.system
                    AppFilter.System -> app.system
                    AppFilter.All -> true
                }
                passFilter && matches(app.pkg, app.label)
            }

            item { GroupTitle("可添加（${candidates.size}）") }
            if (loading) {
                item {
                    Box(modifier = Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                        Text("正在读取应用列表…", style = MiuixTheme.textStyles.footnote1)
                    }
                }
            }
            items(candidates, key = { it.key }) { app ->
                val conf = com.Hyper.Axn.AppState.configFor(games, app.pkg, app.userId)
                AppPickRow(
                    app = app,
                    added = conf != null,
                    subtitle = conf?.let { describeDirection(it, app.userLabel) }
                        ?: "${app.userLabel} · ${app.pkg}",
                    onClick = {
                        if (conf == null) onPick(app.pkg, app.userId)
                        else editing = app.pkg to app.userId
                    },
                )
            }
        }

        // 弹窗写在这里会因为取不到 Scaffold 宿主而完全不显示，
        // 而 miuix 的 OverlayDialog 又需要 NavigationEventDispatcher 宿主，
        // 本项目用普通 ComponentActivity 没有提供；维护最小依赖，直接用覆盖层自绘
        val targetKey = editing
        val target = targetKey?.let {
            com.Hyper.Axn.AppState.configFor(games, it.first, it.second)
        }
        if (targetKey != null && target != null) {
            val targetEntry = entries[targetKey.first + "@" + targetKey.second]
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.45f))
                    .clickable(indication = null, interactionSource = remember {
                        androidx.compose.foundation.interaction.MutableInteractionSource()
                    }) { editing = null },
                contentAlignment = Alignment.BottomCenter,
            ) {
                Card(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 12.dp, end = 12.dp, bottom = 96.dp)
                        .clickable(enabled = false) {},
                    // 弹层要盖住下面的列表，用不透明的容器色；
                    // 跟卡片统一用玻璃色会透出底下的应用名，字叠字看不清
                    colors = top.yukonga.miuix.kmp.basic.CardDefaults.defaultColors(
                        color = MiuixTheme.colorScheme.surfaceContainer,
                    ),
                ) {
                    Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                        Text(
                            text = "屏幕方向",
                            style = MiuixTheme.textStyles.title4,
                            modifier = Modifier.padding(top = 12.dp),
                        )
                        Text(
                            text = targetEntry?.userLabel?.let { "${target.pkg} · $it" } ?: target.pkg,
                            style = MiuixTheme.textStyles.footnote1,
                            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.padding(bottom = 4.dp),
                        )
                        DirectionOption(
                            label = GameConfig.DIRECTION_NAMES[0],
                            hint = GameConfig.DIRECTION_HINTS[0],
                            selected = target.direction == 0,
                            onClick = {
                                onSaveDirection(target.pkg, targetKey.second, 0)
                                editing = null
                            },
                        )
                        DirectionOption(
                            label = GameConfig.DIRECTION_NAMES[1],
                            hint = GameConfig.DIRECTION_HINTS[1],
                            selected = target.direction == 1,
                            onClick = {
                                onSaveDirection(target.pkg, targetKey.second, 1)
                                editing = null
                            },
                        )
                        DirectionOption(
                            label = GameConfig.DIRECTION_NAMES[2],
                            hint = GameConfig.DIRECTION_HINTS[2] + "（本机按竖屏处理）",
                            selected = target.direction == 2,
                            onClick = {
                                onSaveDirection(target.pkg, targetKey.second, 2)
                                editing = null
                            },
                        )
                        DirectionOption(
                            label = GameConfig.DIRECTION_NAMES[3],
                            hint = GameConfig.DIRECTION_HINTS[3],
                            selected = target.direction == 3,
                            onClick = {
                                onSaveDirection(target.pkg, targetKey.second, 3)
                                editing = null
                            },
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                            horizontalArrangement = Arrangement.End,
                        ) {
                            TextButton(text = "取消", onClick = { editing = null })
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun FilterChip(
    label: String,
    active: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Card(
        modifier = modifier,
        colors = top.yukonga.miuix.kmp.basic.CardDefaults.defaultColors(
            color = (if (active) MiuixTheme.colorScheme.primary
            else MiuixTheme.colorScheme.secondaryContainer).copy(alpha = 0.9f),
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onClick)
                .padding(vertical = 10.dp),
            contentAlignment = Alignment.Center,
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

@Composable
private fun DirectionOption(
    label: String,
    hint: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(text = label, style = MiuixTheme.textStyles.body1)
            Text(
                text = hint,
                style = MiuixTheme.textStyles.footnote1,
                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            )
        }
        if (selected) {
            Text(
                text = "已选",
                style = MiuixTheme.textStyles.footnote1,
                color = MiuixTheme.colorScheme.primary,
            )
        }
    }
}

@Composable
private fun AppPickRow(
    app: AppEntry,
    added: Boolean,
    subtitle: String,
    onClick: () -> Unit,
) {
    GameEntryRow(
        label = app.label,
        pkg = app.pkg,
        icon = app.icon,
        subtitle = subtitle,
        trailing = {
            Text(
                text = if (added) "已添加" else "添加",
                style = MiuixTheme.textStyles.footnote1,
                color = if (added) MiuixTheme.colorScheme.primary
                else MiuixTheme.colorScheme.onSurfaceVariantSummary,
            )
        },
        onClick = onClick,
    )
}

@Composable
private fun GameEntryRow(
    label: String,
    pkg: String,
    icon: android.graphics.drawable.Drawable?,
    subtitle: String,
    trailing: @Composable () -> Unit,
    onClick: () -> Unit,
) {
    Card(modifier = Modifier.padding(horizontal = 12.dp, vertical = 3.dp), colors = glassCardColors()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onClick)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AppIcon(icon)
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = label,
                    style = MiuixTheme.textStyles.body1,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = subtitle,
                    style = MiuixTheme.textStyles.footnote1,
                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(Modifier.width(8.dp))
            trailing()
        }
    }
}

/**
 * 应用图标。
 *
 * Drawable -> Bitmap 的转换放进 remember：列表滚动时每帧重组都会走到这里，
 * 每帧重解码一台设备上几百个图标会明显掉帧。
 */
@Composable
private fun AppIcon(icon: android.graphics.drawable.Drawable?) {
    val bmp: ImageBitmap? = remember(icon) {
        icon?.let { InstalledApps.toBitmap(it, 96) }
    }
    Box(
        modifier = Modifier
            .size(40.dp)
            .clip(RoundedCornerShape(10.dp)),
        contentAlignment = Alignment.Center,
    ) {
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = null,
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            // 取不到图标时用一块半透明底色占位，保证行高与对齐不跳
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(RoundedCornerShape(10.dp))
                    .background(MiuixTheme.colorScheme.secondaryContainer.copy(alpha = 0.6f)),
            )
        }
    }
}

private fun describeDirection(g: GameConfig, userLabel: String?): String {
    val dir = g.directionLabel
    val fps = if (g.fps > 0) "${g.fps}Hz" else "跟随全局"
    val who = userLabel ?: if (g.userId >= 0) "用户 ${g.userId}" else "全部用户"
    return "$who · $dir · $fps · ${g.pkg}"
}
