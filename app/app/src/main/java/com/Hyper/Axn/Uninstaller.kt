package com.Hyper.Axn

/**
 * 一键卸载。
 *
 * 卸载顺序不能乱：先停 lockd 再恢复系统设置，否则 lockd 会在 120ms 的轮询里
 * 把 accelerometer_rotation 重新压回 0，用户就会看到「删了还在锁」。
 * 模块自带的 uninstall.sh 用 `pkill -f` 停进程，toybox 下匹配不到残留进程，
 * 所以这里自己用 pidof + kill -9 先杀。
 */
object Uninstaller {
    private const val SELF_PKG = "com.Hyper.Axn"

    /** 卸载模块并清理配置。返回是否执行成功。 */
    fun uninstallModule(): Boolean {
        val script = buildString {
            append("MOD=${Paths.MODULE_DIR}; DATA=${Paths.DATA_DIR}; ")
            // 先打移除标记：管理器下次启动据此清掉模块目录（重启才彻底生效）
            append("touch \$MOD/remove 2>/dev/null; ")
            // 停守护进程。必须用 pidof 拿真实 pid，pkill -f 在这里不可靠
            append("for p in \$(pidof lockd); do kill -9 \$p 2>/dev/null; done; ")
            append("sleep 0.5; ")
            // 借模块自带脚本恢复旋转与刷新率，并清掉数据目录
            append("if [ -f \$MOD/uninstall.sh ]; then sh \$MOD/uninstall.sh >/dev/null 2>&1; fi; ")
            // 兜底：脚本没跑成也要把方向还原，否则屏幕会被彻底钉死
            append("wm set-ignore-orientation-request false 2>/dev/null; ")
            append("settings put system accelerometer_rotation 1 2>/dev/null; ")
            append("settings put system user_rotation 0 2>/dev/null; ")
            append("rm -rf \$DATA 2>/dev/null; ")
            // 标记 + 立即删除双保险：标记让管理器认这是正规卸载，删目录让锁当场失效
            append("rm -rf \$MOD 2>/dev/null; ")
            append("echo __DONE__")
        }
        // 退出码和输出都要看：su 未授权时脚本根本没跑，也可能因为
        // redirectErrorStream 拿到东西，光看标记会把失败当成功。
        val r = Shell.execResult(script) ?: return false
        if (!r.ok || !r.out.contains("__DONE__")) return false
        // rm -rf 删不掉也不报错，必须确认模块目录真的没了才继续卸载管理端
        return Shell.execResult("test ! -d ${Paths.MODULE_DIR}")?.ok == true
    }

    /**
     * 延迟卸载自身。
     * 必须脱离会话再延迟：pm uninstall 会杀掉本进程，同步执行拿不到结果也来不及收尾。
     */
    fun uninstallSelf() {
        Shell.exec("setsid sh -c 'sleep 2; pm uninstall $SELF_PKG' >/dev/null 2>&1 &")
    }
}
