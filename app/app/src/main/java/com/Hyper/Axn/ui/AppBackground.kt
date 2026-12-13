package com.Hyper.Axn.ui

import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/**
 * 应用背景层。
 *
 * 模糊用 Compose 的 [Modifier.blur]（内部走系统 RenderEffect，API 31+），
 * 低版本自动降级为不模糊，不引 miuix-blur——那会明显增大包体。
 */
@Composable
fun AppBackground(appearance: Appearance, content: @Composable () -> Unit) {
    val dark = LocalIsDark.current
    val ctx = LocalContext.current

    // 背景图只解码一次，避免每帧重建
    val bitmap: ImageBitmap? = remember(appearance.bgImageUri) {
        appearance.bgImageUri?.let { uri ->
            runCatching {
                ctx.contentResolver.openInputStream(Uri.parse(uri))?.use { input ->
                    BitmapFactory.decodeStream(input).asImageBitmap()
                }
            }.getOrNull()
        }
    }

    val blurRadius = if (appearance.blurEnabled) appearance.blurRadius.dp else 0.dp
    // 模糊会使边缘半透明，放大一点点避免露边
    val blurModifier = if (appearance.blurEnabled && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        Modifier.blur(blurRadius)
    } else {
        Modifier
    }

    Box(modifier = Modifier.fillMaxSize().clipToBounds()) {
        when {
            appearance.bgMode == BgMode.Image && bitmap != null -> {
                Image(
                    bitmap = bitmap,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize().then(blurModifier),
                )
            }
            appearance.bgMode == BgMode.Gradient -> {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.linearGradient(listOf(BrandPurple, BrandBlue, BrandCyan))
                        )
                        .then(blurModifier)
                )
            }
            // 纯色（以及图片解码失败）铺一层中性底色。
            // 不铺的话这层是透明的，会透出窗口底色，在浅色系统下看起来就是纯黑。
            else -> {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(if (dark) SolidBgDark else SolidBgLight)
                )
            }
        }

        // 主题遮罩：保证前景文字对比度。glassAlpha 越小越透出背景。
        // 纯色背景不需要遮罩——底色本身已经是中性色，再叠一层只会发灰。
        if (appearance.bgMode != BgMode.None) {
            val veil = if (dark) Color.Black else Color(0xFFFEFFFF)
            val raw = (1f - appearance.glassAlpha).coerceIn(0f, 1f)
            val a = if (dark) raw else raw * 0.42f
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.verticalGradient(
                            listOf(veil.copy(alpha = (a - 0.10f).coerceAtLeast(0f)), veil.copy(alpha = a))
                        )
                    )
            )
        }

        content()
    }
}
