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

# ===== 管理 App 不再随模块打包 =====
# App 与模块版本号各自独立，从 GitHub Releases 单独下载安装：
#   https://github.com/LNP100623/Axn/releases
rminstall_flag() { rm -f "$DATA_DIR/.webui_install" 2>/dev/null; }
rminstall_flag
ui_print " "
ui_print "  管理 App 需单独安装（与本模块版本独立）"
ui_print "  下载：github.com/LNP100623/Axn/releases"
ui_print " "

ui_print "  安装完成，重启后生效"
