package com.Hyper.Axn

/**
 * root 命令执行。
 * 直接用 Runtime.exec 走 su，不引 okhttp / libsu 之类的第三方库。
 */
object Shell {
    // 必须绝对路径：App 进程的 PATH 不一定包含 /system/bin
    private const val SU = "/system/bin/su"

    /** 执行命令并返回 stdout（失败返回 null） */
    fun exec(cmd: String): String? = try {
        val p = ProcessBuilder(SU, "-c", cmd)
            .redirectErrorStream(true)
            .start()
        val out = p.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
        p.waitFor()
        out
    } catch (t: Throwable) {
        android.util.Log.e("HyperAxn", "exec failed: $cmd", t)
        null
    }

    /** 执行命令，只关心成败 */
    fun run(cmd: String): Boolean = exec(cmd) != null

    /** 读取文本文件（经 su），读不到返回 null */
    fun readText(path: String): String? = exec("cat '$path' 2>/dev/null")

    /** 写入文本文件（经 su，用 heredoc 避免转义问题） */
    fun writeText(path: String, content: String): Boolean {
        val b64 = android.util.Base64.encodeToString(
            content.toByteArray(Charsets.UTF_8),
            android.util.Base64.NO_WRAP
        )
        return exec("echo '$b64' | base64 -d > '$path'") != null
    }

    /** lockd 是否在运行 */
    fun lockdRunning(): Boolean {
        val out = exec("pgrep -x lockd") ?: return false
        return out.trim().isNotEmpty()
    }

    /**
     * 按精确进程名停止 lockd。
     * 必须用 -x：pkill -f 会把执行这条命令的 shell 自身一起杀掉。
     */
    fun stopLockd() { exec("pkill -x lockd") }

    /** 拉起 lockd（脱离会话，父进程退出仍运行） */
    fun startLockd() { exec("setsid ${Paths.LOCKD} >/dev/null 2>&1 &") }

    /** 重启 lockd */
    fun restartLockd() {
        stopLockd()
        Thread.sleep(500)
        startLockd()
    }
}
