package com.Hyper.Axn

/**
 * 智能日志导出：一次导出即可定位「为什么没锁 / 为什么乱转 / 为什么帧率上不去」。
 *
 * 设计原则：
 * 1. **一次成包**：把 rotate.log、设备信息、关键 dumpsys 片段、games.conf、
 *    模块版本、lockd 进程状态全部打进一个 txt，用户只需发一个文件。
 * 2. **只收有用的**：不做全量 dumpsys（几十 MB 没人看得完），只抽取与方向 /
 *    帧率 / 前台任务相关的行。
 * 3. **自带结论**：末尾附「自动诊断」段，把能直接看出来的问题写成人话，
 *    用户自己也能看懂，不必等人回复。
 */
object LogExporter {

    /** 导出结果：内容文本 + 建议文件名 */
    data class Result(val content: String, val suggestedName: String)

    private const val MAX_LOG_LINES = 1200

    fun build(): Result {
        val dev = DeviceInfo.load()
        val ts = Shell.exec("date +%Y%m%d-%H%M%S")?.trim().orEmpty()
        val script = buildString {
            append("echo ==VER==; grep -m1 '^version=' ${Paths.MODULE_PROP} 2>/dev/null | cut -d= -f2; ")
            append("echo ==VC==; grep -m1 '^versionCode=' ${Paths.MODULE_PROP} 2>/dev/null | cut -d= -f2; ")
            append("echo ==PID==; pgrep -x lockd; ")
            append("echo ==UPTIME==; ps -o etime= -p \$(pgrep -x lockd 2>/dev/null) 2>/dev/null | tr -d ' '; ")
            append("echo ==FLAGS==; for f in ${Paths.LOCK_ENABLED} ${Paths.KEEP_ORIENT_LOCK} ")
            append("${Paths.DEBUG_FLAG} ${Paths.AUTO_RESOLUTION} ${Paths.MANUAL_LOCK}; do ")
            append("  printf '%s=' \"\$(basename \$f)\"; test -e \$f && (cat \$f 2>/dev/null || echo yes) || echo no; done; ")

            // 方向相关：只取关键行
            append("echo ==ROTATION==; dumpsys window displays 2>/dev/null ")
            append("| grep -oE 'mRotation=[0-9]+|mProposedRotation=-?[0-9]+|mCurrentAppOrientation=[A-Z_]*|")
            append("mFixedToUserRotation=(true|false)|mUserRotation=[A-Z_0-9]+|")
            append("mUserRotationMode=[A-Z_]+|mIgnoreOrientationRequest=[a-z]+' | sort -u; ")
            append("echo ==WMSET==; wm get-ignore-orientation-request; ")
            append("echo ==SETTINGS==; settings get system accelerometer_rotation; ")
            append("settings get system user_rotation; ")

            // 帧率相关
            append("echo ==SFMODE==; dumpsys SurfaceFlinger 2>/dev/null ")
            append("| grep -oE 'activeMode=\\{id=[0-9]+' | head -1; ")
            append("echo ==VSYNC==; dumpsys SurfaceFlinger 2>/dev/null ")
            append("| grep -oE 'vsyncRate=[0-9.]+' | cut -d= -f2 | sort -rnu; ")
            append("echo ==BACKDOOR==; dumpsys SurfaceFlinger 2>/dev/null ")
            append("| grep -A4 'Backdoor=' | head -6; ")

            // 前台任务
            append("echo ==FG==; dumpsys activity activities 2>/dev/null ")
            append("| grep -oE '\\* Task\\{[^}]*visible=true[^}]*' | head -3; ")

            // 配置
            append("echo ==GAMES==; cat ${Paths.GAMES_CONF} 2>/dev/null; ")

            // 最近的错误行（不只看尾部，抓真正有用的）
            append("echo ==ERRLOG==; tail -n ${MAX_LOG_LINES} ${Paths.ROTATE_LOG} 2>/dev/null ")
            append("| grep -aE '失败|错误|rc=[1-9]|顶掉|未转|compat|error|fail' | tail -60; ")

            // 主日志
            append("echo ==LOG==; tail -n ${MAX_LOG_LINES} ${Paths.ROTATE_LOG} 2>/dev/null")
        }
        val raw = Shell.exec(script).orEmpty()
        val sec = splitSections(raw)

        val content = buildString {
            appendLine("===== Hyper Axn 诊断包 =====")
            appendLine("导出时间：$ts")
            // module.prop 里的 version 自带 v 前缀（v1.4.0），不要重复加
            val ver = sec["VER"]?.trim().orEmpty().ifBlank { "?" }
            appendLine("模块版本：$ver")
            appendLine("版本号：${sec["VC"]?.trim().orEmpty().ifBlank { "?" }}")
            appendLine()
            appendLine("===== 设备信息 =====")
            appendLine(dev.asReport())
            appendLine()
            appendLine("===== 运行状态 =====")
            val pid = sec["PID"]?.trim().orEmpty()
            appendLine("lockd：${if (pid.isBlank()) "未运行" else "运行中 (pid=$pid, 已跑 ${sec["UPTIME"]?.trim().orEmpty()})"}")
            appendLine("开关文件：")
            sec["FLAGS"]?.lines()?.filter { it.isNotBlank() }?.forEach { appendLine("  $it") }
            appendLine()
            appendLine("===== 方向诊断 =====")
            sec["ROTATION"]?.lines()?.filter { it.isNotBlank() }?.forEach { appendLine("  $it") }
            appendLine("  wm get-ignore-orientation-request: ${sec["WMSET"]?.trim().orEmpty()}")
            val settings = sec["SETTINGS"]?.lines()?.filter { it.isNotBlank() }.orEmpty()
            appendLine("  accelerometer_rotation=${settings.getOrNull(0) ?: "?"}  user_rotation=${settings.getOrNull(1) ?: "?"}")
            appendLine()
            appendLine("===== 帧率诊断 =====")
            appendLine("  activeMode: ${sec["SFMODE"]?.trim().orEmpty()}")
            appendLine("  支持档位: ${sec["VSYNC"]?.lines()?.filter { it.isNotBlank() }?.joinToString(" / ").orEmpty()}")
            appendLine("  per-UID 覆盖(Backdoor):")
            sec["BACKDOOR"]?.lines()?.filter { it.isNotBlank() }?.forEach { appendLine("    $it") }
            appendLine()
            appendLine("===== 前台任务 =====")
            sec["FG"]?.lines()?.filter { it.isNotBlank() }?.forEach { appendLine("  $it") }
            appendLine()
            appendLine("===== 游戏配置 =====")
            sec["GAMES"]?.lines()?.filter { it.isNotBlank() }?.forEach { appendLine("  $it") }
            appendLine()
            appendLine("===== 自动诊断 =====")
            diagnose(dev, sec).forEach { appendLine("  $it") }
            appendLine()
            appendLine("===== 异常摘要 =====")
            val err = sec["ERRLOG"]?.lines()?.filter { it.isNotBlank() }.orEmpty()
            if (err.isEmpty()) appendLine("  （无）") else err.forEach { appendLine("  $it") }
            appendLine()
            appendLine("===== rotate.log（最近 $MAX_LOG_LINES 行）=====")
            sec["LOG"]?.lines()?.forEach { appendLine(it) }
        }

        val name = "HyperAxn_诊断_${dev.device.ifBlank { "device" }}_$ts.txt"
        return Result(content, name)
    }

    /**
     * 自动诊断：把「从数据就能直接看出结论」的问题写成人话。
     * 宁可不写，也不猜——每条都对应上面某段里的真实字段。
     */
    private fun diagnose(dev: DeviceInfo, sec: Map<String, String>): List<String> {
        val out = mutableListOf<String>()
        val rot = sec["ROTATION"].orEmpty()
        val pid = sec["PID"]?.trim().orEmpty()
        val settings = sec["SETTINGS"]?.lines()?.filter { it.isNotBlank() }.orEmpty()

        if (pid.isBlank()) {
            out += "⚠ lockd 未运行：模块没起来，先在 KernelSU 里确认模块已启用并重启过。"
        }
        if (!dev.rooted) {
            out += "⚠ 当前 shell 拿不到 root：本 App 的方向/帧率相关操作都需要 root 授权。"
        }
        if (rot.contains("mIgnoreOrientationRequest=null")) {
            out += "说明：本机 set-ignore-orientation-request 不可用（HyperOS 常见），" +
                "lockd 会自动跳过它，改走 compat 反横屏 + fixed-to-user-rotation，属正常。"
        }
        if (settings.getOrNull(0) == "1" && pid.isNotBlank()) {
            out += "说明：accelerometer_rotation=1（自动旋转开），若正在游戏中可能被系统跟着重力转。"
        }
        val sf = sec["SFMODE"].orEmpty()
        if (sf.isNotBlank()) {
            val id = Regex("id=(\\d+)").find(sf)?.groupValues?.getOrNull(1)
            out += "当前 display mode id=$id（0/1/2 通常对应 120/90/60Hz，具体看上面支持档位）。"
        }
        if (dev.romFamily == "Xiaomi/HyperOS") {
            out += "提示：HyperOS 上应用硬声明 LANDSCAPE 时，普通 user-rotation 锁不住，" +
                "lockd 靠 compat OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE 翻转，" +
                "该 compat 对已在运行的进程不生效，需重启游戏（lockd 启动时会预置）。"
        }
        if (out.isEmpty()) out += "未发现明显配置问题。"
        return out
    }

    private fun splitSections(raw: String): Map<String, String> {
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
        return sec
    }
}
