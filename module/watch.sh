#!/system/bin/sh
# Hyper Axn lockd 看门狗
#
# 由 service.sh 用 setsid 拉起，脱离当前会话，父进程退出后仍然常驻。
# 职责：盯死 lockd。进程没了就重新拉起来，保证监控不中断。
#
# 为什么不用「在 service.sh 里直接循环」：KernelSU 执行 service.sh 的进程
# 本身会退出，循环随之终止；只有 setsid + 独立脚本才能长期存活。
MODDIR=${0%/*}
LOG="$MODDIR/watchdog.log"
PIDFILE="$MODDIR/watchdog.pid"

say() {
    # 超过 512KB 自动截断，避免长期运行把空间占满
    if [ -f "$LOG" ]; then
        SZ=$(wc -c <"$LOG" 2>/dev/null || echo 0)
        if [ "$SZ" -gt 524288 ] 2>/dev/null; then
            tail -n 200 "$LOG" >"$LOG.tmp" 2>/dev/null && mv -f "$LOG.tmp" "$LOG"
        fi
    fi
    echo "$(date '+%F %T') $*" >>"$LOG"
}

say "看门狗启动 pid=$$"

# 单实例：已有看门狗在跑就退出，避免重复循环互相抢拉
if [ -f "$PIDFILE" ] && [ "$(cat "$PIDFILE" 2>/dev/null)" != "$$" ]; then
    OLD=$(cat "$PIDFILE" 2>/dev/null)
    if kill -0 "$OLD" 2>/dev/null; then
        say "已有看门狗 pid=$OLD，退出"
        exit 0
    fi
fi
echo "$$" >"$PIDFILE"

# 先确认本机有 lockd，没有说明模块被删，直接退出
[ -x "$MODDIR/lockd" ] || { say "lockd 不存在，退出"; exit 0; }

while :; do
    # 模块被禁用、标记卸载或核心二进制被移除时立即退出，避免空转拉起
    if [ -f "$MODDIR/disable" ] || [ -f "$MODDIR/remove" ] || [ ! -x "$MODDIR/lockd" ]; then
        say "模块已禁用/卸载，看门狗退出"
        rm -f "$PIDFILE"
        exit 0
    fi

    if pgrep -x lockd >/dev/null 2>&1; then
        # 活着就睡一会儿；保持 2 秒的低开销巡检
        sleep 2
        continue
    fi

    say "lockd 未运行，拉起"
    # setsid 再脱离一次：看门狗万一被重启/被拉进新会话，lockd 仍能常驻
    setsid "$MODDIR/lockd" >/dev/null 2>&1 &
    sleep 1

    # 确认拉起来了，没起来就记一条（lockd 自身 panic 会立刻退出）
    if pgrep -x lockd >/dev/null 2>&1; then
        say "lockd 已拉起"
    else
        say "lockd 拉起后立即退出，等待下轮重试"
    fi
done
