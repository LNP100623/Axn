package com.Hyper.Axn.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.Hyper.Axn.DeviceInfo
import com.Hyper.Axn.GameConfig
import com.Hyper.Axn.ModuleState
import com.Hyper.Axn.Paths
import com.Hyper.Axn.RootState
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TopAppBar
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun HomePage(
    state: ModuleState,
    root: RootState,
    device: DeviceInfo,
    onToggleLock: (Boolean) -> Unit,
    onToggleKeepOrient: (Boolean) -> Unit,
    onToggleDebug: (Boolean) -> Unit,
    onForceFps: (Int) -> Unit,
    onToggleDiehot: (Boolean) -> Unit,
    onRestart: () -> Unit,
    onRefresh: () -> Unit,
) {
    Scaffold(
        containerColor = androidx.compose.ui.graphics.Color.Transparent,
        topBar = {
            TopAppBar(
                title = "Hyper Axn",
                color = androidx.compose.ui.graphics.Color.Transparent,
            )
        },
    ) { inner ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(inner),
            contentPadding = PaddingValues(bottom = 120.dp),
        ) {
            if (root != RootState.Granted) {
                item { RootWarning(resolved = root == RootState.Granted) }
            }

            item { DeviceCard(device) }

            item { GroupTitle("总开关") }
            item {
                Card(colors = glassCardColors()) {
                    ToggleRow(
                        title = "方向锁定",
                        summary = if (state.lockEnabled) "已启用：进游戏自动锁横屏" else "已关闭",
                        checked = state.lockEnabled,
                        onCheckedChange = onToggleLock,
                    )
                }
            }

            item { GroupTitle("行为") }
            item {
                Card(colors = glassCardColors()) {
                    ToggleRow(
                        title = "退出游戏后保持方向锁定",
                        summary = "开启后退出游戏自动关闭自动旋转，手机不会随手一晃就转屏",
                        checked = state.keepOrientLock,
                        onCheckedChange = onToggleKeepOrient,
                    )
                }
            }

            item { GroupTitle("运行状态") }
            item { StatusCard(state, onRestart, onRefresh) }

            item { GroupTitle("强锁帧率") }
            item {
                Card(colors = glassCardColors()) {
                    ToggleRow(
                        title = "强制锁帧",
                        summary = if (state.forceFps > 0)
                            "已开启：持续压住 ${state.forceFps} Hz，被调低就压回来"
                        else "关闭时不干预刷新率（游戏内仍按各自配置锁）",
                        checked = state.forceFps > 0,
                        onCheckedChange = { on ->
                            onForceFps(if (on) (state.supportedFps.firstOrNull() ?: 120) else 0)
                        },
                    )
                }
            }
            if (state.forceFps > 0) {
                item {
                    Card(colors = glassCardColors()) {
                        FpsChooser(
                            supported = state.supportedFps,
                            selected = state.forceFps,
                            onSelect = onForceFps,
                        )
                    }
                }
                item {
                    Card(colors = glassCardColors()) {
                        ToggleRow(
                            title = "烫死机主不掉帧",
                            summary = if (state.fpsDiehot)
                                "不管温度与系统降频，每 1.5 秒无条件重压一次"
                            else "正常：检测到被改低才压回来",
                            checked = state.fpsDiehot,
                            onCheckedChange = onToggleDiehot,
                        )
                    }
                }
            }

            if (state.games.isNotEmpty()) {
                item { GroupTitle("已配置游戏（${state.games.size}）") }
                items(state.games) { g -> GameRow(g) }
            }

            item { GroupTitle("调试") }
            item {
                Card(colors = glassCardColors()) {
                    ToggleRow(
                        title = "详细日志",
                        summary = "记录每条命令的执行结果，排查问题时开启",
                        checked = state.debug,
                        onCheckedChange = onToggleDebug,
                    )
                }
            }
        }
    }
}

@Composable
private fun DeviceCard(device: DeviceInfo) {
    val title = listOf(device.brand, device.marketName.ifBlank { device.model })
        .filter { it.isNotBlank() }
        .joinToString(" ")
    Card(
        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
        colors = glassCardColors(),
    ) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = if (title.isBlank()) "设备信息" else title,
                    style = MiuixTheme.textStyles.body1,
                )
                if (device.rooted) {
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "ROOT",
                        style = MiuixTheme.textStyles.footnote1,
                        color = MiuixTheme.colorScheme.primary,
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            InfoLine("系统", device.rom.ifBlank { "—" })
            InfoLine("安卓", listOf(device.android, "SDK ${device.sdk}")
                .filter { it.isNotBlank() && !it.endsWith(" ") }
                .joinToString(" · ").ifBlank { "—" })
            InfoLine("代号", listOf(device.device, device.model)
                .filter { it.isNotBlank() }
                .joinToString("（").let { if (it.contains('（')) "$it）" else it }
                .ifBlank { "—" })
            InfoLine("平台", listOf(device.soc, device.abi)
                .filter { it.isNotBlank() }.joinToString(" / ").ifBlank { "—" })
            if (device.romFamily.isNotBlank() && device.romFamily != "AOSP") {
                InfoLine("适配", device.romFamily)
            }
        }
    }
}

@Composable
private fun InfoLine(label: String, value: String) {
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 1.dp)) {
        Text(
            text = label,
            style = MiuixTheme.textStyles.footnote1,
            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            modifier = Modifier.width(48.dp),
        )
        Text(
            text = value,
            style = MiuixTheme.textStyles.footnote1,
            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun FpsChooser(
    supported: List<Int>,
    selected: Int,
    onSelect: (Int) -> Unit,
) {
    // 只展示设备真支持的档位，选哪项锁哪项；设备不支持的（144/165/185）不出现
    val options = supported.ifEmpty { listOf(120, 90, 60) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        options.forEach { fps ->
            val active = fps == selected
            Card(
                modifier = Modifier.weight(1f),
                colors = top.yukonga.miuix.kmp.basic.CardDefaults.defaultColors(
                    color = (if (active) MiuixTheme.colorScheme.primary
                    else MiuixTheme.colorScheme.secondaryContainer).copy(alpha = 0.9f),
                ),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onSelect(fps) }
                        .padding(vertical = 10.dp),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = "$fps",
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
private fun RootWarning(resolved: Boolean) {
    Card(modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp), colors = glassCardColors()) {
        Column(modifier = Modifier.padding(16.dp)) {
            Text(
                text = if (resolved) "root 未授权" else "正在检测 root 权限",
                style = MiuixTheme.textStyles.body1,
                color = MiuixTheme.colorScheme.error,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = "请在 KernelSU / Magisk 管理器中允许本应用使用 root，" +
                    "否则所有开关都无法生效。",
                style = MiuixTheme.textStyles.footnote1,
                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            )
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    summary: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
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
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun StatusCard(state: ModuleState, onRestart: () -> Unit, onRefresh: () -> Unit) {
    Card(colors = glassCardColors()) {
        StatusRow("模块", if (state.installed) state.version ?: "已安装" else "未安装")
        StatusRow("守护进程", if (state.lockdRunning) "运行中" else "已停止")
        if (state.lockdUptime != null) StatusRow("已运行", state.lockdUptime)
        StatusRow(
            "当前锁定",
            state.lockedPkg?.let { shortPkg(it) } ?: "未锁定",
        )
        StatusRow("屏幕方向", state.rotationText)
        StatusRow("刷新率", state.refreshRate?.let { fmtRate(it) } ?: "未知")
        StatusRow("全局档位", if (state.defaultFps > 0) "${state.defaultFps} Hz" else "跟随系统")

        if (state.installed) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.End,
            ) {
                TextButton(text = "刷新", onClick = onRefresh)
                Spacer(Modifier.width(4.dp))
                TextButton(text = "重启守护", onClick = onRestart)
            }
        }
    }
}

/** 120.00 -> 120 Hz */
private fun fmtRate(raw: String): String {
    val n = raw.toFloatOrNull() ?: return raw
    return if (n % 1f == 0f) "${n.toInt()} Hz" else "%.1f Hz".format(n)
}

private fun shortPkg(pkg: String): String =
    if (pkg.length <= 28) pkg else pkg.take(25) + "…"

@Composable
private fun StatusRow(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, style = MiuixTheme.textStyles.body1, modifier = Modifier.weight(1f))
        Text(
            text = value,
            style = MiuixTheme.textStyles.body1,
            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun GameRow(game: GameConfig) {
    Card(modifier = Modifier.padding(horizontal = 12.dp, vertical = 3.dp), colors = glassCardColors()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = game.pkg,
                    style = MiuixTheme.textStyles.body1,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                val dirText = if (game.direction == 1) "充电口朝左" else "充电口朝右"
                val fpsText = if (game.fps > 0) "${game.fps}Hz" else "跟随全局"
                val userText = when {
                    game.userId == 0 -> "主空间"
                    game.userId > 0 -> "分身 ${game.userId}"
                    else -> "全部用户"
                }
                Text(
                    text = "$dirText · $fpsText · $userText",
                    style = MiuixTheme.textStyles.footnote1,
                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                )
            }
        }
    }
}
