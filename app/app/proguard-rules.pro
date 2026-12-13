# Hyper Axn 体积优化规则
# 目标：R8 全量压缩，只保留实际可达的类

# --- 激进压缩 ---
-allowaccessmodification
-repackageclasses ''
-optimizationpasses 5

# --- miuix 不做全量保留，交给 R8 按可达性裁剪 ---
# 仅在反射/序列化报错时再按具体类补充

# --- 剔除无用警告 ---
-dontwarn org.jetbrains.annotations.**
-dontwarn kotlinx.coroutines.**

# --- 删掉发布版日志调用 ---
-assumenosideeffects class android.util.Log {
    public static *** d(...);
    public static *** v(...);
    public static *** i(...);
}
