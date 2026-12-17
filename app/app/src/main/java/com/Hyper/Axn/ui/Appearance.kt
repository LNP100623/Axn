package com.Hyper.Axn.ui

import android.content.Context
import android.net.Uri

/** 主题模式 */
enum class ThemeMode { FollowSystem, Light, Dark }

/** 背景类型 */
enum class BgMode { None, Gradient, Image }

/**
 * 外观设置。持久化在 SharedPreferences，不引 DataStore——
 * 只存十来个标量，DataStore 会多带一个依赖和协程流样板代码。
 */
data class Appearance(
    val themeMode: ThemeMode = ThemeMode.FollowSystem,
    /** 组件底色不透明度：0=全透明，1=不透明 */
    val glassAlpha: Float = 0.58f,
    /** 背景模糊开关 */
    val blurEnabled: Boolean = true,
    /** 背景模糊半径（dp） */
    val blurRadius: Float = 24f,
    /** 低栏模糊（半透明叠加） */
    val barBlur: Boolean = true,
    /**
     * 默认纯色背景。
     *
     * 早期默认是三分色渐变，但那个渐变偏亮、和浅色系统叠在一起
     * 会发灰，卡片的玻璃质感也被压住。纯色更干净，也更省电
     * （渐变不需要每帧重新光栅化大面积色块）。
     * 想要渐变的人可以在设置页自己切。
     */
    val bgMode: BgMode = BgMode.None,
    /** 自定义背景图，存 URI 字符串 */
    val bgImageUri: String? = null,
)

object AppearanceStore {
    private const val PREF = "appearance"

    fun load(ctx: Context): Appearance {
        val p = ctx.getSharedPreferences(PREF, Context.MODE_PRIVATE)
        val d = Appearance()
        return Appearance(
            themeMode = runCatching {
                ThemeMode.valueOf(p.getString("theme_mode", null) ?: "")
            }.getOrDefault(d.themeMode),
            glassAlpha = p.getFloat("glass_alpha", d.glassAlpha),
            blurEnabled = p.getBoolean("blur_enabled", d.blurEnabled),
            blurRadius = p.getFloat("blur_radius", d.blurRadius),
            barBlur = p.getBoolean("bar_blur", d.barBlur),
            bgMode = runCatching {
                BgMode.valueOf(p.getString("bg_mode", null) ?: "")
            }.getOrDefault(d.bgMode),
            bgImageUri = p.getString("bg_image", null),
        )
    }

    fun save(ctx: Context, a: Appearance) {
        ctx.getSharedPreferences(PREF, Context.MODE_PRIVATE).edit().apply {
            putString("theme_mode", a.themeMode.name)
            putFloat("glass_alpha", a.glassAlpha)
            putBoolean("blur_enabled", a.blurEnabled)
            putFloat("blur_radius", a.blurRadius)
            putBoolean("bar_blur", a.barBlur)
            putString("bg_mode", a.bgMode.name)
            putString("bg_image", a.bgImageUri)
            apply()
        }
    }

    /**
     * 把选中的图片复制进应用私有目录并返回新 URI。
     * 直接持有外部 content:// URI 会在重启或权限回收后失效。
     *
     * 文件名带时间戳：写死同一个文件名时，连续选两张图返回的 URI 完全相同，
     * `remember(uri)` 认不出变化，界面就一直显示第一张。
     * 旧图顺手删掉，不然每换一次背景就多留一份。
     */
    fun importBgImage(ctx: Context, src: Uri): String? = runCatching {
        val dir = ctx.filesDir
        val dst = java.io.File(dir, "bg_${System.currentTimeMillis()}.img")
        ctx.contentResolver.openInputStream(src)?.use { input ->
            dst.outputStream().use { output -> input.copyTo(output) }
        }
        // 清理旧背景（保留刚写的这个），顺带带走早期固定名 bg_image
        dir.listFiles { f -> f.name.startsWith("bg_") && f.name != dst.name }
            ?.forEach { it.delete() }
        Uri.fromFile(dst).toString()
    }.getOrNull()
}
