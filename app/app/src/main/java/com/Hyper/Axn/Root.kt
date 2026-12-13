package com.Hyper.Axn

/**
 * root 权限状态。
 * KSU/Magisk 的授权是按包名+签名记录的，未授权时 su 会静默失败，
 * 必须显式检测并引导用户授权，否则界面所有操作都「点了没反应」。
 */
enum class RootState {
    /** 已授权，su 可用 */
    Granted,
    /** 未授权或用户拒绝 */
    Denied,
    /** 尚未检测 */
    Unknown,
}

object Root {
    @Volatile
    private var cached: RootState = RootState.Unknown

    val current: RootState get() = cached

    /** 实测一次 su，结果缓存 */
    fun check(): RootState {
        val out = Shell.exec("id -u")
        val uid = out?.trim()
        cached = when {
            uid == "0" -> RootState.Granted
            else -> RootState.Denied
        }
        return cached
    }

    fun invalidate() {
        cached = RootState.Unknown
    }
}
