#!/system/bin/sh
# 卸载：停止守护进程并恢复系统旋转与刷新率设置
MODDIR=${0%/*}

# 停守护进程必须用 pidof + kill -9：
# 一是 pkill -f 匹配完整命令行，会把执行本脚本的 sh 自己也杀掉；
# 二是 lockd 被 init 收养后命令行仍含模块路径，-f 匹配到也未必杀得掉。
for p in $(pidof lockd); do
    kill -9 "$p" 2>/dev/null
done
# 等进程真正退出再改设置，否则 lockd 最后一轮轮询会把方向又压回去
sleep 0.5

# 恢复自动旋转。注意不能再跟着写 `wm user-rotation lock 0`：
# 那条会把 accelerometer_rotation 压回 0（实测），等于又把自动旋转关了。
wm set-ignore-orientation-request false
settings put system accelerometer_rotation 1
settings put system user_rotation 0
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
