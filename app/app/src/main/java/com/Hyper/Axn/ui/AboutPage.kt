package com.Hyper.Axn.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import com.Hyper.Axn.R
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TopAppBar
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.theme.MiuixTheme

/** 关于页入口在设置页里，这里只负责渲染子页面本身 */

/** 作者署名与社群链接。集中在一处，改地址只改这里。 */
const val ABOUT_AUTHOR = "李桑乂"
const val ABOUT_QQ_GROUP =
    "https://qun.qq.com/universal-share/share?ac=1&authKey=vF6XC%2FhElvXDXUKWBo2FQ5%2BwiFfwjiWHzkVJQI6dFjcyFzS8UK%2FDBACkAAT%2Bo6SD&busi_data=eyJncm91cENvZGUiOiIyMzI1NTEyMzEiLCJ0b2tlbiI6Ik9HUTc5bStSVnQvNWpwblVSTDdqZlkrVm5Cb2grUHREZnd1UGZ2WlVYUkNSYUZFdVVySERVT0ZsUnN6VjNBRzMiLCJ1aW4iOiIyMTMzMjI5MTg1In0%3D&data=nHHwQ6sULeQZfR4kDSas6u5Kbns_KOKmNWEcefkLTpwHZEV_IGnAdfxPxomLd38xLy7Fh6VMhqwCJpsz3MP-8w&svctype=4&tempid=h5_group_info"
const val ABOUT_COOLAPK = "https://www.coolapk.com/u/26391189"
const val ABOUT_TELEGRAM = "https://t.me/+96nTjO8c5zQ4Mzg1"
const val ABOUT_GITHUB = "https://github.com/LNP100623/Axn"

/**
 * 关于子页面。
 *
 * 独立成一个页面而不是直接铺进设置页：这块是品牌与联系方式，
 * 和设置项混在一起会让设置页变得很长且不好扫。
 */
@Composable
fun AboutPage(moduleVersion: String?, onBack: () -> Unit) {
    val ctx = LocalContext.current

    fun open(url: String) {
        runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
    }

    Scaffold(
        containerColor = androidx.compose.ui.graphics.Color.Transparent,
        topBar = {
            TopAppBar(
                title = "关于",
                color = androidx.compose.ui.graphics.Color.Transparent,
                navigationIcon = {
                    TextButton(text = "返回", onClick = onBack)
                },
            )
        },
    ) { inner ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(inner),
            contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 120.dp),
        ) {
            item {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(
                        modifier = Modifier
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(Brush.linearGradient(listOf(BrandPurple, BrandBlue, BrandCyan))),
                        contentAlignment = Alignment.Center,
                    ) {
                        Image(
                            painter = painterResource(R.drawable.ic_launcher_foreground),
                            contentDescription = null,
                            modifier = Modifier.size(64.dp),
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    Text(text = "Hyper Axn", style = MiuixTheme.textStyles.title3)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = moduleVersion?.let { "模块 $it" } ?: "模块未安装",
                        style = MiuixTheme.textStyles.footnote1,
                        color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    )
                }
            }

            item { GroupTitle("作者") }
            item {
                Card(colors = glassCardColors()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(text = ABOUT_AUTHOR, style = MiuixTheme.textStyles.body1)
                            Spacer(Modifier.height(3.dp))
                            Text(
                                text = "游戏方向与满帧锁定模块开发者",
                                style = MiuixTheme.textStyles.footnote1,
                                color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                            )
                        }
                    }
                }
            }

            item { GroupTitle("反馈与交流") }
            item {
                Card(colors = glassCardColors()) {
                    LinkRow("QQ 群") { open(ABOUT_QQ_GROUP) }
                    LinkRow("酷安主页") { open(ABOUT_COOLAPK) }
                    LinkRow("Telegram 群组") { open(ABOUT_TELEGRAM) }
                    LinkRow("GitHub 项目") { open(ABOUT_GITHUB) }
                }
            }

            item { GroupTitle("技术信息") }
            item {
                Card(colors = glassCardColors()) {
                    InfoRow("模块 ID", "axn_lock")
                    InfoRow("数据目录", "/data/adb/rotate_lock_right")
                    InfoRow("守护进程", "lockd（Rust 实现）")
                }
            }
        }
    }
}

@Composable
private fun LinkRow(label: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(text = label, style = MiuixTheme.textStyles.body1)
        Text(
            text = "›",
            style = MiuixTheme.textStyles.title3,
            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
        )
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = label, style = MiuixTheme.textStyles.body1, modifier = Modifier.weight(1f))
        Text(
            text = value,
            style = MiuixTheme.textStyles.footnote1,
            color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
        )
    }
}
