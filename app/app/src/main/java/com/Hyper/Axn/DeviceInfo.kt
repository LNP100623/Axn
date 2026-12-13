package com.Hyper.Axn

/**
 * 设备环境快照：系统、版本、设备代号、安卓版本等。
 *
 * 全部通过一次 `getprop` + 少量 dumpsys 取回，避免界面卡顿。
 * 这些信息用于两件事：
 * 1. 首页「设备信息」卡片展示
 * 2. 导出日志时自动带上，方便排查「某机型为什么不生效」
 */
data class DeviceInfo(
    /** 品牌，如 Redmi / OPPO */
    val brand: String = "",
    /** 市场名，如 REDMI K90 / PDEM30 */
    val marketName: String = "",
    /** 设备代号，如 annibale / xaga */
    val device: String = "",
    /** 型号，如 2510DRK44C */
    val model: String = "",
    /** 系统名 + 版本，如 HyperOS OS4.0.7.0.XPKCNXM */
    val rom: String = "",
    /** 安卓版本，如 Android 17 */
    val android: String = "",
    /** SDK 级别，如 37 */
    val sdk: String = "",
    /** 内核版本 */
    val kernel: String = "",
    /** 处理器平台，如 SM8750 */
    val soc: String = "",
    /** ABI，如 arm64-v8a */
    val abi: String = "",
    /** 系统是否已 root（能执行 id 得到 uid=0） */
    val rooted: Boolean = false,
    /** ROM 家族识别结果，与 lockd 的 RomFamily 对应 */
    val romFamily: String = "",
) {
    /** 一行摘要，用于卡片副标题 */
    val summary: String
        get() = listOf(rom, android).filter { it.isNotBlank() }.joinToString(" · ")

    /** 报障时贴在 issue 里的多行文本 */
    fun asReport(): String = buildString {
        appendLine("设备：${brand.ifBlank { "?" }} ${marketName.ifBlank { model }}")
        appendLine("代号：${device.ifBlank { "?" }}（型号 ${model.ifBlank { "?" }}）")
        appendLine("系统：${rom.ifBlank { "?" }}")
        appendLine("安卓：${android.ifBlank { "?" }}（SDK ${sdk.ifBlank { "?" }}）")
        appendLine("平台：${soc.ifBlank { "?" }} / ${abi.ifBlank { "?" }}")
        appendLine("内核：${kernel.ifBlank { "?" }}")
        appendLine("ROM 家族：${romFamily.ifBlank { "?" }}")
        append("Root：${if (rooted) "是" else "否"}")
    }

    companion object {
        fun load(): DeviceInfo {
            val script = buildString {
                append("echo ==BRAND==; getprop ro.product.brand; ")
                append("echo ==MARKET==; getprop ro.product.marketname; ")
                append("echo ==DEVICE==; getprop ro.product.device; ")
                append("echo ==MODEL==; getprop ro.product.model; ")
                // 系统名：小米看 ro.miui.ui.version.name + incremental；其它看 incremental
                append("echo ==MIUI==; getprop ro.miui.ui.version.name; ")
                append("echo ==INCR==; getprop ro.build.version.incremental; ")
                append("echo ==REL==; getprop ro.build.version.release; ")
                append("echo ==SDK==; getprop ro.build.version.sdk; ")
                append("echo ==KERNEL==; uname -r; ")
                append("echo ==SOC==; getprop ro.soc.model; ")
                append("echo ==ABI==; getprop ro.product.cpu.abi; ")
                // root 判断：id 输出里有 uid=0
                append("echo ==ID==; id 2>/dev/null; ")
                // ROM 家族：拿几个关键属性交给 lockd 同款规则判断
                append("echo ==FAMILY==; (getprop ro.miui.ui.version.name; getprop ro.build.version.incremental; ")
                append("getprop ro.product.brand; getprop ro.product.manufacturer) 2>/dev/null | tr '\\n' ' '")
            }
            val out = Shell.exec(script) ?: return DeviceInfo()
            return parse(out)
        }

        private fun parse(raw: String): DeviceInfo {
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

            fun g(k: String) = sec[k]?.trim().orEmpty()

            val miui = g("MIUI")
            val incr = g("INCR")
            // 小米：HyperOS/MIUI 版本名 + 完整版本号；其它厂商直接用 incremental
            val rom = when {
                miui.isNotBlank() && miui.startsWith("V") -> "HyperOS $incr"
                miui.isNotBlank() -> "MIUI $miui / $incr"
                incr.isNotBlank() -> incr
                else -> ""
            }
            val rel = g("REL")
            val android = if (rel.isNotBlank()) "Android $rel" else ""
            val familyRaw = g("FAMILY")
            val family = when {
                familyRaw.contains("miui", true) || familyRaw.contains("hyperos", true) ||
                    familyRaw.contains("xiaomi", true) || familyRaw.contains("redmi", true) -> "Xiaomi/HyperOS"
                familyRaw.contains("oplus", true) || familyRaw.contains("coloros", true) ||
                    familyRaw.contains("realme", true) || familyRaw.contains("oppo", true) -> "OPPO/ColorOS"
                familyRaw.contains("vivo", true) || familyRaw.contains("iqoo", true) -> "vivo/OriginOS"
                familyRaw.contains("samsung", true) -> "Samsung/OneUI"
                familyRaw.contains("honor", true) || familyRaw.contains("harmony", true) ->
                    "Huawei/HarmonyOS"
                else -> "AOSP"
            }

            return DeviceInfo(
                brand = g("BRAND"),
                marketName = g("MARKET"),
                device = g("DEVICE"),
                model = g("MODEL"),
                rom = rom,
                android = android,
                sdk = g("SDK"),
                kernel = g("KERNEL"),
                soc = g("SOC"),
                abi = g("ABI"),
                rooted = g("ID").contains("uid=0"),
                romFamily = family,
            )
        }
    }
}
