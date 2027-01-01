#!/system/bin/sh
# Hyper Axn 热重载（v1.9.1 起支持两种模式）
#
# 模式 copy：新包还在 /data/adb/modules_update/axn_lock（旧版 KernelSU/Magisk 安装、
#   WebUI 自动更新、或运行中的 lockd supervisor 巡检发现）。把新文件覆盖到
#   /data/adb/modules/axn_lock，停旧 lockd、跑新版 customize.sh、拉起新 lockd，
#   成功后删掉 modules_update 目录。
# 模式 restart：新版 KernelSU「热安装」已自己把新目录换到 /data/adb/modules/axn_lock
#   （modules_update 不存在）。这里只负责停掉旧进程、拉起新 lockd。
#   声明方式：customize.sh 里设 MODULE_HOT_INSTALL_REQUEST=true、MODULE_HOT_RUN_SCRIPT=hot_reload.sh
#
# 触发：KernelSU 原生热安装 / customize.sh（旧管理器延迟拉起）/ WebUI 更新后 /
#       lockd supervisor 巡检 / 手动：su -c "sh /data/adb/modules_update/axn_lock/hot_reload.sh"
#
# 注意：本脚本会覆盖模块目录里的自己，所以先复制到 /data/local/tmp 再 exec。

case "$0" in
    /data/local/tmp/*) ;;
    *)
        cp -f "$0" /data/local/tmp/axn_hot_reload.sh 2>/dev/null || exit 9
        exec sh /data/local/tmp/axn_hot_reload.sh "$@"
        ;;
esac

export PATH="$PATH:/system/bin:/system/xbin"
MOD="${AXN_MOD:-/data/adb/modules/axn_lock}"
SRC="${AXN_SRC:-/data/adb/modules_update/axn_lock}"
DATA=/data/adb/rotate_lock_right

say() { echo "[hot] $*"; }

# 模式判定：待生效目录完整（module.prop + lockd）就走 copy，否则视为管理器已换好目录
MODE=copy
if [ ! -f "$SRC/module.prop" ] || [ ! -f "$SRC/lockd" ]; then
    MODE=restart
fi

if [ "$MODE" = copy ]; then
    mkdir -p "$MOD" 2>/dev/null
fi
[ -d "$MOD" ] || { echo "__HOT_NO_MOD__"; exit 4; }
if [ -f "$MOD/disable" ]; then echo "__HOT_DISABLED__"; exit 5; fi

if [ "$MODE" = copy ]; then
    NEWV=$(sed -n 's/^version=//p' "$SRC/module.prop" 2>/dev/null | head -1)
    NEWC=$(sed -n 's/^versionCode=//p' "$SRC/module.prop" 2>/dev/null | head -1)
else
    [ -f "$MOD/lockd" ] || { echo "__HOT_BAD_MOD__"; exit 3; }
    NEWV=$(sed -n 's/^version=//p' "$MOD/module.prop" 2>/dev/null | head -1)
    NEWC=$(sed -n 's/^versionCode=//p' "$MOD/module.prop" 2>/dev/null | head -1)
fi

say "开始热重载($MODE)：-> $NEWV (versionCode=$NEWC)"

# 1) 停旧实例：先 supervisor 再 worker；旧版 sh 看门狗残留也清掉
pkill -x lockd-sup 2>/dev/null
if [ -f "$MOD/watchdog.pid" ]; then
    kill -9 "$(cat "$MOD/watchdog.pid" 2>/dev/null)" 2>/dev/null
    rm -f "$MOD/watchdog.pid"
fi
# 旧版（<=v1.7.0）的 sh 看门狗：只认 comm=sh 且命令行带 $MOD/watch.sh 的进程，
# 不用 pkill -f（命令行里含路径的其他 shell 会被误伤）
for pid in $(pgrep -x sh); do
    [ "$pid" = "$$" ] && continue
    cl=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null)
    case "$cl" in
        *"$MOD/watch.sh"*) kill -9 "$pid" 2>/dev/null ;;
    esac
done
for p in $(pidof lockd); do kill -9 "$p" 2>/dev/null; done
pkill -x lockd-sup 2>/dev/null
pkill -x lockd 2>/dev/null
sleep 0.4

if [ "$MODE" = copy ]; then
    # 2) 覆盖模块文件（用户数据在 $DATA，不受影响；disable/remove 标记也不动）
    cp -rf "$SRC"/. "$MOD"/ 2>/dev/null
    # 旧版本有、新版本已移除的文件
    rm -f "$MOD/action.sh" "$MOD/watch.sh" "$MOD/watchdog.log" "$MOD/watchdog.pid" 2>/dev/null
    chmod 755 "$MOD/lockd" "$MOD/service.sh" "$MOD/uninstall.sh" "$MOD/customize.sh" "$MOD/hot_reload.sh" 2>/dev/null

    # 3) 跑新版安装脚本（建数据目录、默认开关；已有 games.conf / 用户设置不覆盖）。
    #    AXN_HOT_RELOAD_CHILD=1 防止 customize.sh 自己再调度一次热重载造成递归。
    (
        ui_print() { echo "$@"; }
        MODPATH="$MOD"
        AXN_HOT_RELOAD_CHILD=1
        export MODPATH AXN_HOT_RELOAD_CHILD
        [ -f "$MOD/customize.sh" ] && . "$MOD/customize.sh"
    ) >/dev/null 2>&1
else
    chmod 755 "$MOD/lockd" "$MOD/hot_reload.sh" 2>/dev/null
fi

# 4) 拉起新版 lockd（内置看门狗 supervisor + worker）
mkdir -p "$DATA"
if command -v setsid >/dev/null 2>&1; then
    setsid "$MOD/lockd" </dev/null >/dev/null 2>&1 &
elif [ -x /data/adb/ksu/bin/busybox ]; then
    /data/adb/ksu/bin/busybox setsid "$MOD/lockd" </dev/null >/dev/null 2>&1 &
else
    nohup "$MOD/lockd" </dev/null >/dev/null 2>&1 &
fi
sleep 1

if pgrep -x lockd-sup >/dev/null 2>&1 || pgrep -x lockd >/dev/null 2>&1; then
    # 5) 成功后删掉待生效目录：下次开机 KernelSU 不会再按更新流程覆盖一遍。
    #    AXN_HOT_KEEP_SRC=1（旧管理器由 customize.sh 延迟拉起时用）保留目录，
    #    避免和 ksud 安装收尾抢文件；下次开机按正常更新流程再走一遍，无副作用。
    if [ "$MODE" = copy ] && [ "$AXN_HOT_KEEP_SRC" != "1" ]; then
        rm -rf "$SRC" 2>/dev/null
    fi
    rm -f /data/local/tmp/axn_hot_reload.sh 2>/dev/null
    echo "__HOT_OK__ $NEWV (versionCode=$NEWC)"
    exit 0
fi

say "新 lockd 没起来，保留更新包等待重启安装"
echo "__HOT_FAIL__"
exit 1
