package com.Hyper.Axn.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.Hyper.Axn.Paths
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TopAppBar
import top.yukonga.miuix.kmp.theme.MiuixTheme

/** 运行日志查看 */
@Composable
fun LogPage(
    tailLog: suspend (Int) -> String,
    onExport: () -> Unit = {},
    exporting: Boolean = false,
) {
    var lines by remember { mutableStateOf<List<String>>(emptyList()) }
    var busy by remember { mutableStateOf(true) }
    val scope = rememberCoroutineScope()

    suspend fun reload() {
        busy = true
        lines = tailLog(400).lineSequence().filter { it.isNotBlank() }.toList()
        busy = false
    }

    LaunchedEffect(Unit) { reload() }

    Scaffold(
        containerColor = androidx.compose.ui.graphics.Color.Transparent,
        topBar = {
            TopAppBar(
                title = "运行日志",
                color = androidx.compose.ui.graphics.Color.Transparent,
                actions = {
                    TextButton(
                        text = if (busy) "读取中" else "刷新",
                        onClick = { if (!busy) scope.launch { reload() } },
                    )
                },
            )
        },
    ) { inner ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(inner),
            contentPadding = PaddingValues(bottom = 96.dp),
        ) {
            item {
                Card(colors = glassCardColors()) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Text(
                            text = "导出诊断包",
                            style = MiuixTheme.textStyles.body1,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = "一次收集设备信息、方向与帧率状态、配置和最近日志，" +
                                "并自动附上能看出来的问题。报障只发这一个文件就够。",
                            style = MiuixTheme.textStyles.footnote1,
                            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                        )
                        Spacer(Modifier.height(10.dp))
                        TextButton(
                            text = if (exporting) "正在导出…" else "导出到 Download/HyperAxn",
                            onClick = { if (!exporting) onExport() },
                        )
                    }
                }
            }
            if (lines.isEmpty()) {
                item {
                    Card(colors = glassCardColors()) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(20.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = if (busy) "读取中…" else "暂无日志。开启「详细日志」后会产生记录。",
                                style = MiuixTheme.textStyles.body2,
                                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                            )
                        }
                    }
                }
            } else {
                item {
                    Card(modifier = Modifier.padding(horizontal = 8.dp), colors = glassCardColors()) {
                        Column(modifier = Modifier.padding(12.dp)) {
                            lines.reversed().forEach { line ->
                                Text(
                                    text = line,
                                    fontSize = 11.sp,
                                    fontFamily = FontFamily.Monospace,
                                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                                    modifier = Modifier.padding(vertical = 1.dp),
                                )
                            }
                        }
                    }
                }
            }
            item { Spacer(Modifier.height(8.dp)) }
            item {
                Text(
                    text = "日志位置：${Paths.DATA_DIR}/rotate.log（需 root 读取）",
                    style = MiuixTheme.textStyles.footnote1,
                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
                )
            }
        }
    }
}
