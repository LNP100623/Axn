#!/system/bin/sh
# Hyper Axn 游戏方向满帧锁定 安装脚本
MODPATH="${MODPATH:-${0%/*}}"
export PATH="$PATH:/system/bin:/system/xbin"

ui_print " "
ui_print "=============================="
ui_print "  Hyper Axn · 游戏方向满帧锁定"
ui_print "=============================="
ui_print "  四种方向 + 强锁帧率"
ui_print "=============================="
ui_print " "

DATA_DIR="/data/adb/rotate_lock_right"
mkdir -p "$DATA_DIR"
chmod 755 "$DATA_DIR"

chmod 755 "$MODPATH/lockd" 2>/dev/null
chmod 755 "$MODPATH/action.sh" 2>/dev/null

if [ ! -f "$DATA_DIR/.lock_enabled" ]; then
    touch "$DATA_DIR/.lock_enabled" 2>/dev/null
fi
chmod 644 "$DATA_DIR/.lock_enabled" 2>/dev/null

# ===== games.conf 默认为空 =====
#
# 不再预置任何游戏：早先塞 33 条进来，用户一款没勾也显示「已配置（33）」，
# 列表里大半是没装的，反而不知道该从哪下手。
# 现在生成只带说明的空文件，让用户自己在管理界面（模块 WebUI）的「应用」页勾。
# 已有配置不覆盖（升级时保留用户自己的设置）。
if [ ! -f "$DATA_DIR/games.conf" ]; then
    cat > "$DATA_DIR/games.conf" <<'CONF_EOF'
# Hyper Axn - 游戏方向/帧率配置
#
# 默认为空：请在管理界面的「应用」页勾选要锁定的游戏，
# 或按下面的格式手动添加。
#
# 格式：包名 方向 档位 用户ID
#   方向：0=竖屏  1=横屏(90)  2=反向竖屏(180)  3=反向横屏(270)
#   档位：120/144/165/185，超出设备支持会自动钳制到本机最高档；0=跟随全局
#   用户ID：缺省 -1 = 所有用户（含应用分身）
#
# 示例（取消注释即生效）：
# com.tencent.tmgp.sgame 3 0      # 王者荣耀，反向横屏
# com.miHoYo.Yuanshen 1 120 -1    # 原神，横屏，120Hz
CONF_EOF
    chmod 644 "$DATA_DIR/games.conf" 2>/dev/null
    ui_print "  游戏列表默认为空，请在管理界面内添加"
fi

# 退出游戏后是否保持控制中心「方向锁定」（默认关闭）。
# 存在 .keep_orient_lock 即开启：lockd 退出游戏时把 accelerometer_rotation 置 0。
# 不创建即默认关闭，用户按需在执行目录内 touch 该文件开启。

# ===== 管理界面：模块内置 WebUI（不再有 APK）=====
# v1.7.0 起管理界面就是模块自带的 webroot 网页（原管理 App 同款 UI 与功能）：
# KernelSU 模块页的「执行」按钮（action.sh）或 WebUI 按钮直接打开。
# 旧版本刷入的 com.Hyper.Axn 管理 App 已无用途，这里顺手卸载掉。
if command -v pm >/dev/null 2>&1; then
    for OLD_PKG in com.Hyper.Axn com.axn.lock; do
        if pm path "$OLD_PKG" >/dev/null 2>&1; then
            if pm uninstall "$OLD_PKG" >/dev/null 2>&1; then
                ui_print "  已卸载旧版管理 App（$OLD_PKG，改用模块内置 WebUI）"
            fi
        fi
    done
fi
rm -f "$DATA_DIR/.manager_apk.md5" 2>/dev/null

if [ ! -f "$MODPATH/webroot/index.html" ]; then
    ui_print "  [警告] 模块内缺少 webroot/index.html"
fi
ui_print "  管理界面：模块页点「执行」或 WebUI 打开（无需安装 App）"

ui_print " "
ui_print "  安装完成，重启后生效"
