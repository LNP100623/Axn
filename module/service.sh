#!/system/bin/sh
# Hyper Axn 游戏方向满帧锁定 开机自启 + 看门狗
#
# 历史问题：这里以前是 `nohup "$MODDIR/lockd" ... &`。
# KernelSU 执行完 service.sh 就回收整个进程组，nohup 只挡 SIGHUP、
# 挡不住进程组被带走，于是 lockd 一起没；被杀之后也没有任何东西再拉起它。
# 真机现象：开机 15 小时后 lockd 只跑了 7 小时，中间那段完全没有监控。
MODDIR=${0%/*}
DATA_DIR=/data/adb/rotate_lock_right
WATCH_LOG=$MODDIR/watchdog.log

[ -f "$MODDIR/disable" ] && exit 0

mkdir -p "$DATA_DIR"

# 等开机完成。加次数上限，避免系统异常时脚本永久挂着。
i=0
while [ "$(getprop sys.boot_completed)" != "1" ] && [ "$i" -lt 180 ]; do
    sleep 1
    i=$((i + 1))
done

chmod 755 "$MODDIR/lockd" "$MODDIR/watch.sh" 2>/dev/null

pkill -x lockd 2>/dev/null

# 开机复位：仅清理上次异常退出可能残留的方向锁，不覆盖用户原本的自动旋转开关
wm fixed-to-user-rotation default 2>/dev/null
wm set-ignore-orientation-request reset 2>/dev/null
settings put system user_rotation 0 2>/dev/null

# setsid 脱离当前会话：service.sh 退出后看门狗与 lockd 仍然常驻。
setsid sh "$MODDIR/watch.sh" >>"$WATCH_LOG" 2>&1 &
