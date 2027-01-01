#!/system/bin/sh
# 卸载：停止守护进程并恢复系统旋转与刷新率设置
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

# 刷新率不在这里硬切：1035 的参数是 display mode id，不是赫兹值。
# 本机 id=0 对应 120Hz（60Hz 是 id=2），写 `1035 i32 0` 等于把屏幕硬锁在高刷，
# 跟「复位」正好相反。卸载后必然重启，SurfaceFlinger 会重新初始化 activeMode，
# 交给系统自己接管就行。

rm -rf /data/adb/rotate_lock_right
# 热重载残留（未重启就卸载时 modules_update 里可能还有一份新包）
rm -rf /data/adb/modules_update/axn_lock 2>/dev/null
rm -f /data/local/tmp/axn_hot_reload.sh 2>/dev/null
