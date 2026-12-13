package com.Hyper.Axn

/**
 * 模块侧的固定路径与常量。
 * 只针对 axn_lock 这一个模块，不做多模块探测或旧版兼容。
 *
 * 注意：`/data/adb` 普通应用无读写权限，所有文件操作必须经 su。
 */
object Paths {
    const val MODULE_DIR = "/data/adb/modules/axn_lock"
    const val DATA_DIR = "/data/adb/rotate_lock_right"

    const val GAMES_CONF = "$DATA_DIR/games.conf"
    const val DEFAULT_FPS = "$DATA_DIR/default_fps"
    /** 全局强锁档位文件，内容为数字；不存在 = 关闭 */
    const val FORCE_FPS = "$DATA_DIR/force_fps"
    /** 强锁模式文件，内容 `diehot` = 烫死机主不掉帧 */
    const val FPS_MODE = "$DATA_DIR/fps_mode"
    const val MANUAL_LOCK = "$DATA_DIR/manual_lock"
    const val LOCK_ENABLED = "$DATA_DIR/.lock_enabled"
    const val AUTO_RESOLUTION = "$DATA_DIR/.auto_resolution"
    const val KEEP_ORIENT_LOCK = "$DATA_DIR/.keep_orient_lock"
    const val DEBUG_FLAG = "$DATA_DIR/debug"
    const val ROTATE_LOG = "$DATA_DIR/rotate.log"

    const val LOCKD = "$MODULE_DIR/lockd"
    const val MODULE_PROP = "$MODULE_DIR/module.prop"

    /** 开关类文件：存在即开。以 shell test 判断，不直连文件系统 */
    fun flagOn(path: String): Boolean {
        val out = Shell.exec("test -f '$path' && echo yes") ?: return false
        return out.trim() == "yes"
    }

    fun setFlag(path: String, on: Boolean) {
        if (on) {
            Shell.exec("mkdir -p '$DATA_DIR'; touch '$path'")
        } else {
            Shell.exec("rm -f '$path'")
        }
    }
}
