#!/system/bin/sh
# 卸载：停止守护进程并恢复系统旋转与刷新率设置
MODDIR=${0%/*}

pkill -f "$MODDIR/lockd" 2>/dev/null
wm set-ignore-orientation-request false
settings put system accelerometer_rotation 1
settings put system user_rotation 0
wm user-rotation lock 0 2>/dev/null
rm -f /data/adb/rotate_lock_right/manual_lock 2>/dev/null

# 读守护进程保存的原始刷新率档位（val=<fps>），用 SurfaceFlinger 硬锁切回；读不到则复位默认
if [ -f /data/adb/rotate_lock_right/orig.conf ]; then
    ORIG_VAL=$(sed -n 's/^val=//p' /data/adb/rotate_lock_right/orig.conf | head -1)
else
    ORIG_VAL=""
fi
if [ -n "$ORIG_VAL" ] && [ "$ORIG_VAL" != "null" ]; then
    # 按支持档位表映射：sfModeId 由 lockd 启动时解析，卸载时取默认（120Hz 通常为 0）
    service call SurfaceFlinger 1035 i32 0 >/dev/null 2>&1
    settings put secure miui_refresh_rate "$ORIG_VAL" 2>/dev/null
fi
rm -f /data/adb/rotate_lock_right/orig.conf

rm -rf /data/adb/rotate_lock_right
