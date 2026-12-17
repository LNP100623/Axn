package com.Hyper.Axn

/**
 * games.conf 一行配置。
 * 格式：包名 方向 档位 userId（# 开头为注释）
 */
data class GameConfig(
    val pkg: String,
    /**
     * 屏幕方向，直接沿用 Android `Surface.ROTATION_*` 编号：
     * 0 = 竖屏（充电口朝下）
     * 1 = 横屏（充电口朝右）
     * 2 = 反向竖屏（充电口朝上）
     * 3 = 反向横屏（充电口朝左）
     */
    val direction: Int,
    /** 目标刷新率，0 = 跟随全局 */
    val fps: Int,
    /** -1 = 所有用户 */
    val userId: Int,
) {
    fun toLine(): String = "$pkg $direction $fps $userId"

    /** 方向的可读名，与 Rotation 类应用对齐 */
    val directionLabel: String get() = directionName(direction)

    companion object {
        /** 四种方向的展示名。顺序即 ROTATION_* 顺序，便于下标直接取。 */
        val DIRECTION_NAMES = listOf(
            "竖屏",
            "横屏",
            "反向竖屏",
            "反向横屏",
        )

        /** 方向的一句话说明，放副标题 */
        val DIRECTION_HINTS = listOf(
            "充电口朝下，正常竖持",
            "充电口朝右，正常横持",
            "充电口朝上，倒着竖持",
            "充电口朝左，反向横持",
        )

        fun directionName(v: Int): String =
            DIRECTION_NAMES.getOrNull(v) ?: "未知"

        fun directionHint(v: Int): String =
            DIRECTION_HINTS.getOrNull(v) ?: ""

        fun isValid(v: Int): Boolean = v in 0..3
    }
}

object GameConf {
    private const val HEADER =
        "# 包名 方向(0=竖屏 1=横屏 2=反向竖屏 3=反向横屏) 档位(0=全局默认) userId(-1=所有用户)"

    fun load(): List<GameConfig> =
        Shell.readText(Paths.GAMES_CONF)?.let { parseRows(it) } ?: emptyList()

    /**
     * 全文解析。ModuleState 的状态快照也走这里，
     * 避免两条读取路径对四种方向的合法性各有一套标准。
     */
    fun parseRows(text: String): List<GameConfig> =
        text.lineSequence()
            .map { it.trim() }
            .filter { it.isNotEmpty() && !it.startsWith("#") }
            .mapNotNull { parseLine(it) }
            .toList()

    private fun parseLine(raw: String): GameConfig? {
        val body = raw.substringBefore('#').trim()
        val f = body.split(Regex("\\s+"))
        if (f.size < 2) return null
        val dir = f.getOrNull(1)?.toIntOrNull() ?: return null
        // 越界值钳到 1（横屏），与 lockd 的 normalize_dir 保持一致
        val dirOk = if (GameConfig.isValid(dir)) dir else 1
        return GameConfig(
            pkg = f[0],
            direction = dirOk,
            fps = f.getOrNull(2)?.toIntOrNull() ?: 0,
            userId = f.getOrNull(3)?.toIntOrNull() ?: -1,
        )
    }

    fun save(list: List<GameConfig>): Boolean {
        val body = buildString {
            appendLine(HEADER)
            list.forEach { appendLine(it.toLine()) }
        }
        return Shell.writeText(Paths.GAMES_CONF, body)
    }
}
