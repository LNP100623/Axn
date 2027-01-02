#!/system/bin/sh
# Hyper Axn 游戏方向锁定 安装脚本
MODPATH="${MODPATH:-${0%/*}}"
export PATH="$PATH:/system/bin:/system/xbin"

ui_print " "
ui_print "=============================="
ui_print "  Hyper Axn · 游戏方向锁定"
ui_print "=============================="
ui_print "  四种方向 + 应用级方向锁定"
ui_print "=============================="
ui_print " "

DATA_DIR="/data/adb/rotate_lock_right"
mkdir -p "$DATA_DIR"
chmod 755 "$DATA_DIR"

chmod 755 "$MODPATH/lockd" "$MODPATH/service.sh" "$MODPATH/uninstall.sh" "$MODPATH/hot_reload.sh" 2>/dev/null

if [ ! -f "$DATA_DIR/.lock_enabled" ]; then
    touch "$DATA_DIR/.lock_enabled" 2>/dev/null
fi
chmod 644 "$DATA_DIR/.lock_enabled" 2>/dev/null

# ===== v1.11.0：移除锁帧功能，清理旧版锁帧改过的系统状态 =====
# 退出 SurfaceFlinger 1035 backdoor，按旧备份还原刷新率设置，恢复被冻结的 Joyose。
service call SurfaceFlinger 1035 i32 -1 >/dev/null 2>&1
FPS_BACKUP="$DATA_DIR/fps_backup.conf"
if [ -f "$FPS_BACKUP" ]; then
    FPS_WRITTEN=$(sed -n 's/^written=//p' "$FPS_BACKUP" 2>/dev/null | head -1)
    restore_fps_key() {
        ns="$1"; key="$2"; bk="$3"
        orig=$(sed -n "s/^$bk=//p" "$FPS_BACKUP" 2>/dev/null | head -1)
        if [ "$bk" = "miui" ] && { [ -z "$orig" ] || [ "$orig" = "null" ]; }; then
            return 0
        fi
        if [ -z "$FPS_WRITTEN" ] || [ "$FPS_WRITTEN" = "0" ]; then
            return 0
        fi
        cur=$(settings get "$ns" "$key" 2>/dev/null | tr -d ' \r\n')
        keep=0
        if [ "$cur" = "$FPS_WRITTEN" ] || [ "$cur" = "${FPS_WRITTEN}.0" ] || [ -z "$cur" ] || [ "$cur" = "null" ]; then
            keep=1
        fi
        [ "$keep" = "1" ] || return 0
        if [ -z "$orig" ] || [ "$orig" = "null" ]; then
            settings delete "$ns" "$key" >/dev/null 2>&1
        else
            settings put "$ns" "$key" "$orig" >/dev/null 2>&1
        fi
    }
    restore_fps_key system peak_refresh_rate peak
    restore_fps_key system min_refresh_rate min
    restore_fps_key system user_refresh_rate user
    restore_fps_key secure miui_refresh_rate miui
fi
if [ -f "$DATA_DIR/.joyose_disabled_by_axn" ]; then
    pm enable --user 0 com.xiaomi.joyose >/dev/null 2>&1
fi
rm -f "$DATA_DIR/force_fps" "$DATA_DIR/fps_mode" "$DATA_DIR/default_fps" \
    "$DATA_DIR/.cloud_guard_off" "$DATA_DIR/.joyose_disabled_by_axn" "$FPS_BACKUP" 2>/dev/null

# ===== games.conf 默认为空 =====
#
# 不再预置任何游戏：早先塞 33 条进来，用户一款没勾也显示「已配置（33）」，
# 列表里大半是没装的，反而不知道该从哪下手。
# 现在生成只带说明的空文件，让用户自己在管理界面（模块 WebUI）的「应用」页勾。
# 已有配置不覆盖（升级时保留用户自己的设置）。
if [ ! -f "$DATA_DIR/games.conf" ]; then
    cat > "$DATA_DIR/games.conf" <<'CONF_EOF'
# Hyper Axn - 游戏方向配置
#
# 默认为空：请在管理界面的「应用」页勾选要锁定的游戏，
# 或按下面的格式手动添加。
#
# 格式：包名 方向 用户ID
#   方向：0=竖屏  1=横屏(90)  2=反向竖屏(180)  3=反向横屏(270)
#   用户ID：缺省 -1 = 所有用户（含应用分身）
#
# 示例（取消注释即生效）：
# com.tencent.tmgp.sgame 3 -1     # 王者荣耀，反向横屏
# com.miHoYo.Yuanshen 1 -1        # 原神，横屏
CONF_EOF
    chmod 644 "$DATA_DIR/games.conf" 2>/dev/null
    ui_print "  游戏列表默认为空，请在管理界面内添加"
fi

# 退出游戏后是否保持控制中心「方向锁定」（默认关闭）。
# 存在 .keep_orient_lock 即开启：lockd 退出游戏时把 accelerometer_rotation 置 0。
# 不创建即默认关闭，用户按需在执行目录内 touch 该文件开启。

# ===== 管理界面：模块内置 WebUI（不再有 APK）=====
# v1.7.0 起管理界面就是模块自带的 webroot 网页（原管理 App 同款 UI 与功能）：
# KernelSU 模块页的 WebUI / 「打开」按钮直接打开（v1.8.0 起不再提供「执行」按钮）。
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
ui_print "  管理界面：模块页点「打开 / WebUI」进入（无需安装 App）"

ui_print " "
ui_print "  安装完成"

# ===== v1.9.1：安装完自动热重载（免重启）=====
# KernelSU 安装模块时会在 /data/adb/modules_update/axn_lock 里执行本脚本。
# 只要模块没被禁用/标记卸载，这里让新版装完直接生效：
#   · 新版 KernelSU（installer.sh 导出 KSU_HAS_HOT_INSTALL=true）：声明热安装请求，
#     ksud 自己把新目录换到 /data/adb/modules/axn_lock 并执行 hot_reload.sh（restart 模式）
#   · 旧版 KernelSU / Magisk：没人帮我们换目录，延迟 2 秒自己跑 hot_reload.sh（copy 模式，
#     设置 AXN_HOT_KEEP_SRC=1 保留 modules_update 目录，不跟 ksud 收尾抢文件；
#     下次开机按正常更新流程再走一遍，无副作用）
# hot_reload.sh 内部会重新执行本脚本（AXN_HOT_RELOAD_CHILD=1），那里会跳过本段，不会递归。
case "$MODPATH" in
    */modules_update/*)
        if [ "$AXN_HOT_RELOAD_CHILD" != "1" ] \
            && [ ! -f /data/adb/modules/axn_lock/disable ] \
            && [ ! -f /data/adb/modules/axn_lock/remove ]; then
            if [ "$KSU_HAS_HOT_INSTALL" = "true" ]; then
                MODULE_HOT_INSTALL_REQUEST=true
                MODULE_HOT_RUN_SCRIPT=hot_reload.sh
                ui_print "  热安装：新版本直接生效，无需重启"
            else
                ui_print "  自动热重载：新版本直接生效，无需重启"
                if command -v setsid >/dev/null 2>&1; then
                    setsid sh -c 'sleep 2; AXN_HOT_KEEP_SRC=1 sh "$1/hot_reload.sh"' x "$MODPATH" </dev/null >/dev/null 2>&1 &
                else
                    ( sleep 2; AXN_HOT_KEEP_SRC=1 sh "$MODPATH/hot_reload.sh" ) </dev/null >/dev/null 2>&1 &
                fi
            fi
        fi
        ;;
esac
