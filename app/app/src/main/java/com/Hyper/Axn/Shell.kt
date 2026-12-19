package com.Hyper.Axn

/**
 * root 命令执行。
 * 直接用 Runtime.exec 走 su，不引 okhttp / libsu 之类的第三方库。
 */
object Shell {
    // 必须绝对路径：App 进程的 PATH 不一定包含 /system/bin
    private const val SU = "/system/bin/su"

    /** 命令结果：退出码 + stdout。退出码 -1 表示进程没跑起来 */
    class Result(val code: Int, val out: String) {
        val ok: Boolean get() = code == 0
    }

    /** 执行命令并返回 stdout（失败返回 null） */
    fun exec(cmd: String): String? = execResult(cmd)?.out

    /**
     * 执行命令，同时拿退出码。
     *
     * 只看 stdout 非空会把「su 未授权」「重定向失败」当成成功：
     * 那些情况下目标文件没写成，输出却可能是空的或者只有报错。
     * 判断成败一律用 code，不要用输出长度。
     */
    fun execResult(cmd: String): Result? = try {
        val p = ProcessBuilder(SU, "-c", cmd)
            .redirectErrorStream(true)
            .start()
        val out = p.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
        Result(p.waitFor(), out)
    } catch (t: Throwable) {
        android.util.Log.e("HyperAxn", "exec failed: $cmd", t)
        null
    }

    /** 执行命令，只关心成败 */
    fun run(cmd: String): Boolean = execResult(cmd)?.ok == true

    /** 读取文本文件（经 su），读不到返回 null */
    fun readText(path: String): String? = exec("cat '$path' 2>/dev/null")

    /**
     * 写入文本文件（经 su）。
     *
     * 先写同目录临时文件再 mv 覆盖：直接重定向写目标文件时，
     * 写的瞬间内容是被截断的，lockd 正好在那时读到就是半截文件。
     * mv 在同一文件系统内是原子的，读方要么看到旧内容、要么看到新的。
     *
     * 内容按块写入：整个文件 Base64 后塞进一个 `echo` 参数，
     * 诊断包那种几十万字符的内容会撞上内核单参数长度上限（约 128KB），
     * 报 E2BIG 且静默截断。分块避开了这个限制。
     */
    fun writeText(path: String, content: String): Boolean {
        val bytes = content.toByteArray(Charsets.UTF_8)
        val tmp = "$path.tmp.${android.os.Process.myPid()}.${System.nanoTime()}"
        // 每块 24KB，Base64 后约 32KB，离内核限制有足够余量
        val chunk = 24 * 1024
        var first = true
        var offset = 0
        while (offset < bytes.size) {
            val end = minOf(offset + chunk, bytes.size)
            val b64 = android.util.Base64.encodeToString(
                bytes.copyOfRange(offset, end),
                android.util.Base64.NO_WRAP
            )
            val op = if (first) ">" else ">>"
            val r = execResult("echo '$b64' | base64 -d $op '$tmp'") ?: return false
            if (!r.ok) {
                exec("rm -f '$tmp'")
                return false
            }
            first = false
            offset = end
        }
        if (bytes.isEmpty()) {
            exec(": > '$tmp'")
        }
        val mv = execResult("mv -f '$tmp' '$path'") ?: return false
        if (!mv.ok) {
            exec("rm -f '$tmp'")
            return false
        }
        return nonEmpty(path)
    }

    /** 文件是否存在且非空 */
    private fun nonEmpty(path: String): Boolean =
        execResult("test -s '$path'")?.ok == true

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
