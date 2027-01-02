#!/system/bin/sh
# 卸载：停止守护进程并恢复系统旋转设置（含旧版锁帧遗留清理）
MODDIR=${0%/*}

# 停守护进程必须用 pidof + kill -9：
# 一是 pkill -f 匹配完整命令行，会把执行本脚本的 sh 自己也杀掉；
# 二是 lockd 被 init 收养后命令行仍含模块路径，-f 匹配到也未必杀得掉。
# v1.8.0 起 lockd 是 supervisor(lockd-sup) + worker(lockd) 双进程，
# 必须先杀 supervisor 再杀 worker，顺序反了 supervisor 会立刻把 worker 重新拉起来。
pkill -x lockd-sup 2>/dev/null
# 旧版（<=v1.7.0）的 sh 看门狗残留
WATCH_PIDFILE="$MODDIR/watchdog.pid"
if [ -f "$WATCH_PIDFILE" ]; then
    kill -9 "$(cat "$WATCH_PIDFILE" 2>/dev/null)" 2>/dev/null
    rm -f "$WATCH_PIDFILE"
fi
for p in $(pidof lockd); do
    kill -9 "$p" 2>/dev/null
done
# 补一刀：防止等待期间又被拉起
pkill -x lockd-sup 2>/dev/null
pkill -x lockd 2>/dev/null
sleep 0.5

# 恢复自动旋转。注意不能再跟着写 `wm user-rotation lock 0`：
# 那条会把 accelerometer_rotation 压回 0（实测），等于又把自动旋转关了。
wm fixed-to-user-rotation default 2>/dev/null
wm set-ignore-orientation-request false 2>/dev/null
settings put system user_rotation 0 2>/dev/null
settings put system accelerometer_rotation 1 2>/dev/null

# 清理持久化的 am compat 方向覆盖，避免卸载后跨重启残留。
# 用 disable 而不是 reset：`am compat` 只提供 enable/disable/reset-all，
# 没有按「项 + 包名」重置的 reset 子命令，写了也是静默失败。
OWNED_COMPAT=/data/adb/rotate_lock_right/compat_owned.conf
if [ -f "$OWNED_COMPAT" ]; then
    while IFS= read -r line; do
        name=$(printf '%s\n' "$line" | awk '{print $1}')
        pkg=$(printf '%s\n' "$line" | awk '{print $2}')
        [ -z "$name" ] || [ -z "$pkg" ] && continue
        am compat disable "$name" "$pkg" >/dev/null 2>&1
    done < "$OWNED_COMPAT"
fi
GAMES_CONF=/data/adb/rotate_lock_right/games.conf
if [ -f "$GAMES_CONF" ]; then
    while IFS= read -r line; do
        pkg=$(printf '%s\n' "$line" | sed 's/#.*//' | awk '{print $1}')
        [ -z "$pkg" ] && continue
        for name in OVERRIDE_ANY_ORIENTATION \
                    OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT \
                    OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE; do
            am compat disable "$name" "$pkg" >/dev/null 2>&1
        done
    done < "$GAMES_CONF"
fi

# v1.10.0：退出 SurfaceFlinger 1035 backdoor，并按备份还原系统刷新率设置。
# 1035 i32 -1 在 AOSP 里是非法 mode，会清掉 mDebugDisplayModeSetByBackdoor，
# 让 DisplayManager 重新接管刷新率；即使失败也不影响卸载后重启恢复。
service call SurfaceFlinger 1035 i32 -1 >/dev/null 2>&1
FPS_BACKUP=/data/adb/rotate_lock_right/fps_backup.conf
FPS_WRITTEN=$(sed -n 's/^written=//p' "$FPS_BACKUP" 2>/dev/null | head -1)
restore_fps_key() {
    ns="$1"; key="$2"; bk="$3"
    orig=$(sed -n "s/^$bk=//p" "$FPS_BACKUP" 2>/dev/null | head -1)
    # secure miui_refresh_rate 原来没有就不动；system 三键原来 null 则删除我们写入的键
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
    # 当前值已被用户手动改成别的帧率：不覆盖
    [ "$keep" = "1" ] || return 0
    if [ -z "$orig" ] || [ "$orig" = "null" ]; then
        settings delete "$ns" "$key" >/dev/null 2>&1
    else
        settings put "$ns" "$key" "$orig" >/dev/null 2>&1
    fi
}
if [ -f "$FPS_BACKUP" ]; then
    restore_fps_key system peak_refresh_rate peak
    restore_fps_key system min_refresh_rate min
    restore_fps_key system user_refresh_rate user
    restore_fps_key secure miui_refresh_rate miui
fi

# 恢复被本模块冻结的小米 Joyose（仅当标记存在时）
if [ -f /data/adb/rotate_lock_right/.joyose_disabled_by_axn ]; then
    pm enable --user 0 com.xiaomi.joyose >/dev/null 2>&1
fi

rm -rf /data/adb/rotate_lock_right
# 热重载残留（未重启就卸载时 modules_update 里可能还有一份新包）
rm -rf /data/adb/modules_update/axn_lock 2>/dev/null
rm -f /data/local/tmp/axn_hot_reload.sh 2>/dev/null
