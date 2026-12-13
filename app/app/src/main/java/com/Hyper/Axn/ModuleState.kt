package com.Hyper.Axn

/**
 * 模块运行状态快照。一次 shell 调用取全，避免界面反复阻塞。
 */
data class ModuleState(
    val installed: Boolean = false,
    val version: String? = null,
    val lockdRunning: Boolean = false,
    val lockEnabled: Boolean = false,
    val keepOrientLock: Boolean = false,
    val debug: Boolean = false,
    val defaultFps: Int = 0,
    /** 全局强锁档位（0 = 关闭） */
    val forceFps: Int = 0,
    /** 强锁模式：正常 / diehot（烫死机主不掉帧） */
    val fpsDiehot: Boolean = false,
    /** 设备支持的刷新率档位，降序，如 [120, 90, 60] */
    val supportedFps: List<Int> = emptyList(),
    val games: List<GameConfig> = emptyList(),
    /** 当前锁定的游戏包名，未锁定为 null */
    val lockedPkg: String? = null,
    /** 当前屏幕方向，如 "ROTATION_90" */
    val rotation: String? = null,
    /** 当前刷新率 */
    val refreshRate: String? = null,
    /** lockd 进程已运行时长，如 "00:12:34" */
    val lockdUptime: String? = null,
) {
    /** 方向的可读描述 */
    val rotationText: String
        get() = when (rotation) {
            "ROTATION_0" -> "竖屏"
            "ROTATION_90" -> "横屏（充电口朝右）"
            "ROTATION_180" -> "竖屏（倒置）"
            "ROTATION_270" -> "横屏（充电口朝左）"
            else -> "未知"
        }

    companion object {
        /**
         * 一条命令取全部状态，按 ==段名== 分节解析。
         *
         * 方向优先读 mCurrentRotation（实际显示方向），取不到再退回
         * mDisplayRotation。刷新率从 SurfaceFlinger 的 activeMode 取。
         */
        fun load(): ModuleState {
            val script = buildString {
                append("echo ==INSTALLED==; test -d ${Paths.MODULE_DIR} && echo yes; ")
                append("echo ==VERSION==; grep -m1 '^version=' ${Paths.MODULE_PROP} 2>/dev/null | cut -d= -f2; ")
                append("echo ==LOCKD==; pgrep -x lockd; ")
                append("echo ==UPTIME==; ps -o etime= -p \$(pgrep -x lockd 2>/dev/null) 2>/dev/null | tr -d ' '; ")
                append("echo ==LOCK==; test -f ${Paths.LOCK_ENABLED} && echo yes; ")
                append("echo ==KEEP==; test -f ${Paths.KEEP_ORIENT_LOCK} && echo yes; ")
                append("echo ==DEBUG==; test -f ${Paths.DEBUG_FLAG} && echo yes; ")
                append("echo ==FPS==; test ! -e ${Paths.DEFAULT_FPS} || cat ${Paths.DEFAULT_FPS}; ")
                append("echo ==FORCE_FPS==; test ! -e ${Paths.FORCE_FPS} || cat ${Paths.FORCE_FPS}; ")
                append("echo ==FPS_MODE==; test ! -e ${Paths.FPS_MODE} || cat ${Paths.FPS_MODE}; ")
                append("echo ==SUPPORTED==; dumpsys SurfaceFlinger 2>/dev/null "
                    + "| grep -o 'vsyncRate=[0-9.]*' | cut -d= -f2 | cut -d. -f1 | sort -rn -u; ")
                append("echo ==ROT==; dumpsys window displays 2>/dev/null | grep -m1 -o 'mCurrentRotation=ROTATION_[0-9]*'; ")
                append("echo ==RATE==; dumpsys SurfaceFlinger 2>/dev/null | grep -m1 -o 'vsyncRate=[0-9.]*'; ")
                append("echo ==LOCKED==; tail -n 200 ${Paths.ROTATE_LOG} 2>/dev/null "
                    + "| grep -aE 'locked:|unlocked' | tail -1; ")
                append("echo ==GAMES==; test ! -e ${Paths.GAMES_CONF} || cat ${Paths.GAMES_CONF}")
            }
            val out = Shell.exec(script) ?: return ModuleState()
            return parse(out)
        }

        private fun parse(raw: String): ModuleState {
            val sec = HashMap<String, String>()
            var cur = ""
            val buf = StringBuilder()
            for (line in raw.lineSequence()) {
                if (line.startsWith("==") && line.endsWith("==") && line.length > 4) {
                    if (cur.isNotEmpty()) sec[cur] = buf.toString().trim()
                    cur = line.substring(2, line.length - 2)
                    buf.setLength(0)
                } else if (cur.isNotEmpty()) {
                    buf.appendLine(line)
                }
            }
            if (cur.isNotEmpty()) sec[cur] = buf.toString().trim()

            // 从最后一条 locked/unlocked 记录判断当前锁定的游戏
            val lastEvent = sec["LOCKED"]?.trim().orEmpty()
            val lockedPkg = when {
                lastEvent.contains("unlocked") -> null
                lastEvent.contains("locked:") -> lastEvent
                    .substringAfter("locked:")
                    .substringBefore(' ')
                    .takeIf { it.isNotBlank() }
                else -> null
            }

            return ModuleState(
                installed = sec["INSTALLED"] == "yes",
                version = sec["VERSION"]?.takeIf { it.isNotBlank() },
                lockdRunning = !sec["LOCKD"].isNullOrBlank(),
                lockEnabled = sec["LOCK"] == "yes",
                keepOrientLock = sec["KEEP"] == "yes",
                debug = sec["DEBUG"] == "yes",
                defaultFps = sec["FPS"]?.trim()?.toIntOrNull() ?: 0,
                forceFps = sec["FORCE_FPS"]?.trim()?.toIntOrNull() ?: 0,
                fpsDiehot = sec["FPS_MODE"]?.trim() == "diehot",
                supportedFps = sec["SUPPORTED"]
                    ?.lineSequence()
                    ?.mapNotNull { it.trim().toIntOrNull() }
                    ?.distinct()
                    ?.toList()
                    .orEmpty(),
                games = parseGames(sec["GAMES"] ?: ""),
                lockedPkg = lockedPkg,
                rotation = sec["ROT"]?.substringAfter('=')?.trim()?.takeIf { it.isNotBlank() },
                refreshRate = sec["RATE"]?.substringAfter('=')?.trim()?.takeIf { it.isNotBlank() },
                lockdUptime = sec["UPTIME"]?.trim()?.takeIf { it.isNotBlank() },
            )
        }

        private fun parseGames(text: String): List<GameConfig> =
            text.lineSequence()
                .map { it.trim() }
                .filter { it.isNotEmpty() && !it.startsWith("#") }
                .mapNotNull { line ->
                    val body = line.substringBefore('#').trim()
                    val f = body.split(Regex("\\s+"))
                    if (f.size < 2) return@mapNotNull null
                    val dir = f[1].toIntOrNull() ?: return@mapNotNull null
                    if (dir != 1 && dir != 3) return@mapNotNull null
                    GameConfig(
                        pkg = f[0],
                        direction = dir,
                        fps = f.getOrNull(2)?.toIntOrNull() ?: 0,
                        userId = f.getOrNull(3)?.toIntOrNull() ?: -1,
                    )
                }
                .toList()
    }
}
