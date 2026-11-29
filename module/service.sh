#!/system/bin/sh
# Hyper Axn 游戏方向满帧锁定 开机自启
MODDIR=${0%/*}

until [ "$(getprop sys.boot_completed)" = "1" ]; do
    sleep 1
done

DATA_DIR=/data/adb/rotate_lock_right
mkdir -p "$DATA_DIR"
chmod 755 "$MODDIR/lockd" 2>/dev/null

pkill -f "$MODDIR/lockd" 2>/dev/null

# 开机复位：上次异常退出可能残留横屏锁定，先把屏幕摆回竖屏再交给 lockd。
# 顺序是「先压住底层任务的方向请求，再下发竖屏」——反过来无效（实测游戏任务
# 全屏可见时仍会按它自己的横屏请求钉住屏幕）。
wm set-ignore-orientation-request true 2>/dev/null
settings put system accelerometer_rotation 0 2>/dev/null
settings put system user_rotation 0 2>/dev/null
wm user-rotation lock 0 2>/dev/null

if [ -f "$DATA_DIR/.lock_enabled" ]; then
    # 保持系统方向锁定开启：没玩游戏时也不恢复自动旋转
    nohup "$MODDIR/lockd" >/dev/null 2>&1 &
fi
