package com.Hyper.Axn

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.drawable.Drawable
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * 设备上已安装的应用。
 *
 * 图标按需解码并缓存：一次列出几百个应用时，若在这里一次性把 Drawable
 * 全部转成 Bitmap，内存会瞬间高出几十兆。所以只存 Drawable 引用，界面
 * 真正画到某个图标时再转 Bitmap。
 */
data class AppEntry(
    val pkg: String,
    val label: String,
    val system: Boolean,
    val icon: Drawable?,
    /** 所在的安卓用户：0 为主空间，分身空间是 998/999 这类独立用户 */
    val userId: Int = 0,
    /** 用户可读名，主空间为「主空间」，分身取其空间名 */
    val userLabel: String = "主空间",
) {
    /** 列表项的唯一键：同一应用在主空间与分身各算一条 */
    val key: String get() = "$pkg@$userId"
}

data class AppFetchResult(
    val apps: List<AppEntry>,
    /** 调起列表前需要提示的问题，如缺少 QUERY_ALL_PACKAGES 导致的列表为空 */
    val problem: String? = null,
)

object InstalledApps {

    /**
     * 列出可启动的应用。系统应用与用户应用都返回，由界面按 system 字段筛选。
     *
     * 高版本 Android 不声明 QUERY_ALL_PACKAGES 时只能看到部分应用，
     * 这里把情况读出来交给界面提示，而不是静默返回空列表。
     */
    suspend fun load(ctx: Context): AppFetchResult = withContext(Dispatchers.IO) {
        val pm = ctx.packageManager
        val launchable = withContext(Dispatchers.IO) {
            runCatching {
                pm.getInstalledApplications(PackageManager.GET_META_DATA)
            }.getOrDefault(emptyList())
        }

        // 只有带启动入口的才算「游戏」；没有 launcher intent 的应用点进去也无意义。
        // 不用 queryIntentActivities 批量查：部分 ROM 上它返回空表，
        // 逐个包名问 getLaunchIntentForPackage 反而稳定。
        val all = launchable.filter { it.packageName != ctx.packageName }

        // 先只留带启动入口的；全被过滤掉时退回全部应用，
        // 否则一旦启动入口探测失效，列表就成了空的，用户什么也选不了。
        val withLauncher = all.filter { pm.getLaunchIntentForPackage(it.packageName) != null }
        val picked = withLauncher.ifEmpty { all }

        val list = picked
            .asSequence()
            .map { ai ->
                AppEntry(
                    pkg = ai.packageName,
                    label = runCatching { pm.getApplicationLabel(ai).toString() }
                        .getOrDefault(ai.packageName),
                    system = (ai.flags and ApplicationInfo.FLAG_SYSTEM) != 0,
                    icon = runCatching { pm.getApplicationIcon(ai) }.getOrNull(),
                )
            }
            .sortedWith(compareBy({ it.system }, { it.label.lowercase() }))
            .toList()

        val problem = when {
            // 连自己都读不到，说明包可见性受限
            list.isEmpty() -> "读不到应用列表，可能缺少 QUERY_ALL_PACKAGES 权限"
            else -> null
        }

        // 分身应用与主空间同名，PackageManager 只给主用户那份；
        // 分身的包名、图标、名称一律复用主空间条目，没有的（极少）退回包名
        val byPkg = list.associateBy { it.pkg }
        val clones = cloneUsers().flatMap { (uid, ulabel) ->
            packagesOf(uid).mapNotNull { p ->
                if (p == ctx.packageName) return@mapNotNull null
                val base = byPkg[p]
                AppEntry(
                    pkg = p,
                    label = base?.label ?: p,
                    system = false,
                    icon = base?.icon,
                    userId = uid,
                    userLabel = ulabel,
                )
            }
        }

        AppFetchResult(apps = list + clones, problem = problem)
    }

    /** 除主空间外的安卓用户（应用双开 / 工作空间）。读不到就当没有。 */
    private fun cloneUsers(): List<Pair<Int, String>> {
        val out = Shell.exec("/system/bin/pm list users") ?: return emptyList()
        return out.lineSequence().mapNotNull { line ->
            val m = Regex("UserInfo\\{(\\d+):([^:]*):").find(line) ?: return@mapNotNull null
            val uid = m.groupValues[1].toIntOrNull() ?: return@mapNotNull null
            if (uid == 0) null else uid to m.groupValues[2].trim()
        }.toList()
    }

    /** 某个用户下已安装的第三方应用包名 */
    private fun packagesOf(userId: Int): List<String> {
        val out = Shell.exec("/system/bin/pm list packages -3 --user $userId") ?: return emptyList()
        return out.lineSequence()
            .map { it.trim() }
            .filter { it.startsWith("package:") }
            .map { it.removePrefix("package:") }
            .toList()
    }

    /** Drawable 转 Compose 位图。失败返回 null，界面回退到占位图标。 */
    fun toBitmap(d: Drawable, sizePx: Int): ImageBitmap? = runCatching {
        val w = if (d.intrinsicWidth > 0) d.intrinsicWidth else sizePx
        val h = if (d.intrinsicHeight > 0) d.intrinsicHeight else sizePx
        val bmp = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888)
        val canvas = android.graphics.Canvas(bmp)
        d.setBounds(0, 0, w, h)
        d.draw(canvas)
        bmp.asImageBitmap()
    }.getOrNull()
}
