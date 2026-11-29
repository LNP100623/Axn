#!/system/bin/sh
# Hyper Axn 游戏方向满帧锁定 安装脚本
MODPATH="${MODPATH:-${0%/*}}"

ui_print " "
ui_print "=============================="
ui_print "  Hyper Axn · 游戏方向满帧锁定"
ui_print "=============================="
ui_print "  方向锁定 + 满帧锁定"
ui_print "=============================="
ui_print " "

DATA_DIR="/data/adb/rotate_lock_right"
mkdir -p "$DATA_DIR"
chmod 755 "$DATA_DIR"

chmod 755 "$MODPATH/lockd" 2>/dev/null

if [ ! -f "$DATA_DIR/.lock_enabled" ]; then
    touch "$DATA_DIR/.lock_enabled" 2>/dev/null
fi
chmod 644 "$DATA_DIR/.lock_enabled" 2>/dev/null

if [ ! -f "$DATA_DIR/games.conf" ]; then
    cp "$MODPATH/preset_games.conf" "$DATA_DIR/games.conf" 2>/dev/null
fi

# 退出游戏后是否保持控制中心「方向锁定」（默认关闭）。
# 存在 .keep_orient_lock 即开启：lockd 退出游戏时把 accelerometer_rotation 置 0。
# 不创建即默认关闭，用户按需在执行目录内 touch 该文件开启。

# ===== App 安装：刷入时直接安装，失败则开机兜底 =====
WEBUI_FLAG="$DATA_DIR/.webui_install"
WEBUI_APK="$MODPATH/webui/webui.apk"
rm -f "$WEBUI_FLAG"
if [ -f "$WEBUI_APK" ] && [ "$BOOTMODE" = "true" ] && [ -x /system/bin/pm ]; then
  TMP_APK=/data/local/tmp/rotate_lock_webui.apk
  cp "$WEBUI_APK" "$TMP_APK" 2>/dev/null && chmod 644 "$TMP_APK" 2>/dev/null
  if /system/bin/pm install -r "$TMP_APK" >/dev/null 2>&1; then
    ui_print "  >> 独立 App 已安装（无需重启）"
  else
    echo 1 > "$WEBUI_FLAG" 2>/dev/null
    ui_print "  !! App 安装失败，将在开机后自动重试"
  fi
  rm -f "$TMP_APK" 2>/dev/null
else
  echo 1 > "$WEBUI_FLAG" 2>/dev/null
  ui_print "  >> 当前环境无包管理器，App 将在开机后自动安装"
fi

ui_print "  安装完成，重启后生效"
