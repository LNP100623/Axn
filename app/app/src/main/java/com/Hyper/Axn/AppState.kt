package com.Hyper.Axn

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.Hyper.Axn.ui.Appearance
import com.Hyper.Axn.ui.AppearanceStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * 应用状态容器。不用 ViewModel：只需跨重组保存几项状态，省掉 lifecycle-viewmodel 依赖。
 */
class AppState(private val ctx: Context) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    /** 串行化 games.conf 的读-改-写，避免快速连续操作互相覆盖 */
    private val gamesLock = Mutex()

    var state by mutableStateOf(ModuleState())
        private set

    var loading by mutableStateOf(true)
        private set

    /** root 权限状态。未授权时所有操作都会失败，界面必须据此提示 */
    var root by mutableStateOf(RootState.Unknown)
        private set

    /** 一次性提示消息，界面消费后调 clearMessage() */
    var message by mutableStateOf<String?>(null)
        private set

    var appearance by mutableStateOf(AppearanceStore.load(ctx))
        private set

    /** 设备已安装应用；null 表示还未拉取过 */
    var apps by mutableStateOf<AppFetchResult?>(null)
        private set

    var appsLoading by mutableStateOf(false)
        private set

    /** 正在卸载模块：界面据此禁用按钮并显示进度 */
    var uninstalling by mutableStateOf(false)
        private set

    /** 设备信息（首次刷新时拉一次，之后复用） */
    var device by mutableStateOf(DeviceInfo())
        private set

    /** 正在导出诊断包 */
    var exporting by mutableStateOf(false)
        private set

    fun clearMessage() { message = null }

    /** 刷新全部状态 */
    suspend fun refresh() {
        loading = true
        val r = withContext(Dispatchers.IO) { Root.check() }
        root = r
        if (r == RootState.Granted) {
            // 设备信息只需取一次（除非之前为空，例如首次授权后）
            if (device.device.isBlank()) {
                device = withContext(Dispatchers.IO) { DeviceInfo.load() }
            }
            state = withContext(Dispatchers.IO) { ModuleState.load() }
        }
        loading = false
    }

    /**
     * 导出诊断包：写到公共 Download 目录并弹系统分享，用户可直接发出去。
     *
     * 为什么写 Download 而不是应用私有目录：
     * 私有目录普通文件管理器看不到，用户根本拿不到这个文件。
     */
    fun exportLog(onDone: (String) -> Unit) {
        if (exporting) return
        scope.launch {
            if (!ensureRoot()) return@launch
            exporting = true
            val r = withContext(Dispatchers.IO) { LogExporter.build() }
            val path = withContext(Dispatchers.IO) {
                val dir = "/storage/emulated/0/Download/HyperAxn"
                Shell.exec("mkdir -p '$dir'")
                val p = "$dir/${r.suggestedName}"
                Shell.writeText(p, r.content)
                // 让媒体库/文件管理器能看到，且普通用户可读
                Shell.exec("chmod 644 '$p'")
                p
            }
            val okFile = withContext(Dispatchers.IO) {
                Shell.exec("test -s '$path' && echo yes")?.trim() == "yes"
            }
            exporting = false
            if (okFile) {
                message = "诊断包已导出到 $path"
                onDone(path)
            } else {
                message = "导出失败，请确认 root 权限"
            }
        }
    }

    fun refreshAsync() {
        scope.launch { refresh() }
    }

    fun ensureRoot(): Boolean {
        if (root == RootState.Granted) return true
        message = "未获得 root 权限，请在授权窗口中允许"
        return false
    }

    /** 切换开关文件后回读确认，避免「点了没反应」 */
    fun toggleFlag(path: String, on: Boolean) {
        scope.launch {
            if (!ensureRoot()) return@launch
            val ok = withContext(Dispatchers.IO) {
                Paths.setFlag(path, on)
                Paths.flagOn(path) == on
            }
            if (!ok) message = "写入失败：${path.substringAfterLast('/')}"
            refresh()
        }
    }

    fun restartLockd() {
        scope.launch {
            if (!ensureRoot()) return@launch
            withContext(Dispatchers.IO) { Shell.restartLockd() }
            refresh()
            message = if (state.lockdRunning) "守护进程已重启" else "重启失败，请查看日志"
        }
    }

    /**
     * 串行地对配置做一次读-改-写。
     *
     * 不能拿 `state.games` 当基准：快速连续添加 A、B 时，两次都基于同一份
     * 旧快照，后写的那次会把前一次盖掉（列表里只剩 B）。
     * 这里在 IO 线程里重新读文件、算完就写，并用一个锁把整段串起来。
     */
    private fun mutateGames(tag: String, block: (List<GameConfig>) -> List<GameConfig>?) {
        scope.launch {
            val ok = withContext(Dispatchers.IO) {
                gamesLock.withLock {
                    val current = GameConf.load()
                    val next = block(current) ?: return@withLock true
                    if (!GameConf.save(next)) return@withLock false
                    Shell.restartLockd()
                    true
                }
            }
            message = if (ok) "已保存，守护进程已重启生效" else "保存失败：$tag"
            refresh()
        }
    }

    /** 拉取已装应用列表（带图标），供应用列表页选用 */
    fun loadApps(force: Boolean = false) {
        if (appsLoading) return
        if (!force && apps != null) return
        scope.launch {
            appsLoading = true
            apps = InstalledApps.load(ctx)
            appsLoading = false
        }
    }

    /** 添加应用，方向默认充电口朝右（与模块预设一致），档位跟随全局 */
    fun addGame(pkg: String, userId: Int) = mutateGames("添加 $pkg") { current ->
        // 已有该实例的专属配置、或被「全部用户」的通配覆盖，就不再重复写一行
        if (configFor(current, pkg, userId) != null) null
        else current + GameConfig(pkg = pkg, direction = 3, fps = 0, userId = userId)
    }

    /**
     * 移除某个实例的配置。
     *
     * 被「全部用户」（userId=-1）通配覆盖时，不能只删那一行——那会把全部用户
     * 一起删掉。正确做法是把通配展开成其余已装实例的逐条配置，只把这一个摘出去。
     */
    fun removeGame(pkg: String, userId: Int) {
        // 已装用户列表必须在主线程读：apps 是 Compose 状态，
        // 在 IO 线程读会破坏快照约束。
        val others = installedUsersOf(pkg).filter { it != userId }
        mutateGames("移除 $pkg") { current ->
            val own = current.filter { it.pkg == pkg && it.userId == userId }
            if (own.isNotEmpty()) {
                current - own.toSet()
            } else {
                val wildcard = current.firstOrNull { it.pkg == pkg && it.userId < 0 }
                if (wildcard == null) null
                else current - wildcard + others.map { wildcard.copy(userId = it) }
            }
        }
    }

    /** 改某个实例的屏幕方向；只被通配覆盖时，为这个实例单独建一条 */
    fun setGameDirection(pkg: String, userId: Int, direction: Int) =
        mutateGames("改方向 $pkg") { current ->
            if (current.any { it.pkg == pkg && it.userId == userId }) {
                current.map {
                    if (it.pkg == pkg && it.userId == userId) it.copy(direction = direction) else it
                }
            } else {
                configFor(current, pkg, userId)?.let {
                    current + it.copy(userId = userId, direction = direction)
                }
            }
        }

    /** 某应用已安装的全部用户（含主空间），用于展开通配配置 */
    private fun installedUsersOf(pkg: String): List<Int> =
        apps?.apps.orEmpty().filter { it.pkg == pkg }.map { it.userId }.distinct()

    companion object {
        /** 某实例实际生效的配置：实例专属优先，其次全部用户的通配 */
        fun configFor(games: List<GameConfig>, pkg: String, userId: Int): GameConfig? =
            games.firstOrNull { it.pkg == pkg && it.userId == userId }
                ?: games.firstOrNull { it.pkg == pkg && it.userId < 0 }
    }

    /** 设置全局强锁档位；0 = 关闭。写后回读确认。 */
    fun setForceFps(fps: Int) {
        scope.launch {
            if (!ensureRoot()) return@launch
            val ok = withContext(Dispatchers.IO) {
                if (fps <= 0) {
                    Shell.exec("rm -f '${Paths.FORCE_FPS}'")
                    Shell.exec("test ! -e '${Paths.FORCE_FPS}' && echo gone")?.trim() == "gone"
                } else {
                    Shell.exec("mkdir -p '${Paths.DATA_DIR}'; echo $fps > '${Paths.FORCE_FPS}'")
                    (Shell.readText(Paths.FORCE_FPS)?.trim()?.toIntOrNull() == fps)
                }
            }
            if (!ok) message = "强锁帧率写入失败"
            refresh()
        }
    }

    /** 切换强锁模式：true = 烫死机主不掉帧，false = 正常 */
    fun setFpsDiehot(diehot: Boolean) {
        scope.launch {
            if (!ensureRoot()) return@launch
            val ok = withContext(Dispatchers.IO) {
                if (diehot) {
                    Shell.exec("mkdir -p '${Paths.DATA_DIR}'; echo diehot > '${Paths.FPS_MODE}'")
                    Shell.readText(Paths.FPS_MODE)?.trim() == "diehot"
                } else {
                    Shell.exec("rm -f '${Paths.FPS_MODE}'")
                    Shell.exec("test ! -e '${Paths.FPS_MODE}' && echo gone")?.trim() == "gone"
                }
            }
            if (!ok) message = "强锁模式写入失败"
            refresh()
        }
    }

    /** 读取运行日志尾部 */
    suspend fun tailLog(lines: Int = 300): String =
        withContext(Dispatchers.IO) { Shell.exec("tail -n $lines ${Paths.ROTATE_LOG}") ?: "" }

    /** 更新外观设置并落盘 */
    fun updateAppearance(a: Appearance) {
        appearance = a
        AppearanceStore.save(ctx, a)
    }

    /**
     * 卸载模块、清掉配置，最后把自己也卸了。
     * 自身卸载放在模块清理之后：模块没清干净就先卸 App，用户就没有入口再改了。
     */
    fun uninstallAll() {
        if (uninstalling) return
        scope.launch {
            if (!ensureRoot()) return@launch
            uninstalling = true
            message = "正在卸载模块…"
            val ok = withContext(Dispatchers.IO) { Uninstaller.uninstallModule() }
            if (!ok) {
                uninstalling = false
                message = "卸载失败，请在 root 管理器中手动卸载"
                return@launch
            }
            message = "模块已卸载，应用即将退出"
            // 留出时间让提示显示出来；pm uninstall 会直接杀掉本进程
            withContext(Dispatchers.IO) {
                Thread.sleep(1200)
                Uninstaller.uninstallSelf()
            }
        }
    }
}
