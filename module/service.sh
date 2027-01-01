#!/system/bin/sh
# Hyper Axn 游戏方向满帧锁定 开机自启
#
# v1.8.0 起看门狗内置进 lockd 自身（supervisor + worker 双进程）：
# 旧的 watch.sh 每 2 秒 pgrep 轮询已删除，service.sh 直接拉起 lockd 即可。
#   - supervisor 阻塞在 waitpid 上，平时 0 轮询、0 CPU
#   - worker 退出 0.5 秒内自动重拉（指数退避到 5 秒）
#   - worker 卡死（超过 120 秒没写心跳）也会被 kill 掉重拉
#   - 两个进程 oom_score_adj=-1000，supervisor 进程名 lockd-sup
#   - supervisor 为 flock 单实例，自己不会再出现「起了两个」的情况
MODDIR=${0%/*}
DATA_DIR=/data/adb/rotate_lock_right

[ -f "$MODDIR/disable" ] && exit 0

mkdir -p "$DATA_DIR"

# 等开机完成。加次数上限，避免系统异常时脚本永久挂着。
i=0
while [ "$(getprop sys.boot_completed)" != "1" ] && [ "$i" -lt 180 ]; do
    sleep 1
    i=$((i + 1))
done

chmod 755 "$MODDIR/lockd" 2>/dev/null

# 清理旧版（<=v1.7.0）sh 看门狗的残留
if [ -f "$MODDIR/watchdog.pid" ]; then
    kill -9 "$(cat "$MODDIR/watchdog.pid" 2>/dev/null)" 2>/dev/null
    rm -f "$MODDIR/watchdog.pid"
fi
rm -f "$MODDIR/watchdog.log" 2>/dev/null

# 先停旧实例：先 supervisor 再 worker，顺序反了 supervisor 会把 worker 再拉起来
pkill -x lockd-sup 2>/dev/null
pkill -x lockd 2>/dev/null
sleep 0.3

# 开机复位：仅清理上次异常退出可能残留的方向锁，不覆盖用户原本的自动旋转开关
wm fixed-to-user-rotation default 2>/dev/null
# 必须发 false，不能写 reset：Android 13 的 wm 只认 true/1/false/0，传 reset
# 会 rc=255 且值保持不变（xaga 诊断里 ignore 卡在 true 的元凶）
wm set-ignore-orientation-request false 2>/dev/null
settings put system user_rotation 0 2>/dev/null

# setsid 脱离当前会话：service.sh 退出后 lockd（supervisor + worker）仍然常驻。
if command -v setsid >/dev/null 2>&1; then
    setsid "$MODDIR/lockd" </dev/null >/dev/null 2>&1 &
elif [ -x /data/adb/ksu/bin/busybox ]; then
    /data/adb/ksu/bin/busybox setsid "$MODDIR/lockd" </dev/null >/dev/null 2>&1 &
else
    nohup "$MODDIR/lockd" </dev/null >/dev/null 2>&1 &
fi
