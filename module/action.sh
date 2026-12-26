#!/system/bin/sh
# Hyper Axn · 模块页「执行」按钮（KernelSU action.sh）
#
# 用途：直接打开管理 App，界面与点桌面图标打开完全一致，不做任何单独的模块 UI。
# 若管理 App 尚未安装，或模块内置 APK 与已安装版本不一致（模块升级后），
# 先用模块内的 manager.apk 静默安装，再拉起 MainActivity。

MODDIR=${0%/*}
[ -f "$MODDIR/manager.apk" ] || MODDIR=/data/adb/modules/axn_lock
export PATH="$PATH:/system/bin:/system/xbin"

APK="$MODDIR/manager.apk"
PKG="com.Hyper.Axn"
ACT="$PKG/$PKG.MainActivity"
DATA_DIR="/data/adb/rotate_lock_right"
STAMP="$DATA_DIR/.manager_apk.md5"

if [ ! -f "$APK" ]; then
    echo "缺少内置管理 App：$APK"
    exit 1
fi

mkdir -p "$DATA_DIR" 2>/dev/null

# 用 md5 标记判断已安装的是不是模块内置的这一份 APK
APK_MD5=$(md5sum "$APK" 2>/dev/null | awk '{print $1}')
INSTALLED=$(pm path "$PKG" 2>/dev/null | head -n 1)

if [ -z "$INSTALLED" ] || [ "$(cat "$STAMP" 2>/dev/null)" != "$APK_MD5" ]; then
    echo "正在安装管理 App…"
    OUT=$(pm install -r "$APK" 2>&1)
    echo "$OUT"
    case "$OUT" in
        *Success*)
            [ -n "$APK_MD5" ] && echo "$APK_MD5" > "$STAMP"
            INSTALLED=$(pm path "$PKG" 2>/dev/null | head -n 1)
            ;;
        *)
            if [ -n "$INSTALLED" ]; then
                echo "内置版本未覆盖安装（可能已装更新或签名不同的版本），直接打开现有管理 App"
            else
                echo "管理 App 安装失败，请检查系统安装权限后重试"
                exit 1
            fi
            ;;
    esac
fi

# 拉起管理 App 的 Launcher Activity（和点桌面图标走的是同一个界面）
OUT=$(am start -n "$ACT" 2>&1)
echo "$OUT"
case "$OUT" in
    *Error*|*Exception*|*error*)
        # am 偶发失败时退回 monkey，同样只拉起 Launcher Activity
        monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
        ;;
esac
exit 0