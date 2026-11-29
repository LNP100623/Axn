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

# 刷入环境装不上时，开机兜底安装 App（标记由 customize.sh 写入）。
WEBUI_FLAG="$DATA_DIR/.webui_install"
if [ -f "$WEBUI_FLAG" ] && [ "$(cat "$WEBUI_FLAG" 2>/dev/null)" = "1" ]; then
  rm -f "$WEBUI_FLAG"
  WEBUI_APK="$MODDIR/webui/webui.apk"
  if [ -f "$WEBUI_APK" ] && [ -x /system/bin/pm ]; then
    TMP_APK=/data/local/tmp/rotate_lock_webui.apk
    cp "$WEBUI_APK" "$TMP_APK" 2>/dev/null && chmod 644 "$TMP_APK" 2>/dev/null
    if /system/bin/pm install -r "$TMP_APK" >/dev/null 2>&1; then
      echo "$(date '+%m-%d %H:%M:%S') App 安装成功" >> "$DATA_DIR/rotate.log"
    else
      echo "$(date '+%m-%d %H:%M:%S') App 安装失败" >> "$DATA_DIR/rotate.log"
    fi
    rm -f "$TMP_APK" 2>/dev/null
  fi
fi
