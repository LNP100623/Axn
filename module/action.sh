#!/system/bin/sh
# Hyper Axn · 模块页「执行」按钮
# v1.7.0 起管理界面并入模块 WebUI（webroot/index.html），不再有 APK。
# 这里直接拉起 KernelSU 管理器的 WebUIActivity，打开的即本模块的 WebUI。

MODDIR=${0%/*}
export PATH="$PATH:/system/bin:/system/xbin"

MODID=axn_lock
if [ -f "$MODDIR/module.prop" ]; then
    PROP_ID=$(sed -n 's/^id=//p' "$MODDIR/module.prop" | head -n 1 | tr -d '\r')
    [ -n "$PROP_ID" ] && MODID="$PROP_ID"
fi

echo "正在打开 Hyper Axn 管理界面（模块 WebUI）…"

open_webui() {
    pkg="$1"
    cls="$2"
    [ -n "$pkg" ] && [ -n "$cls" ] || return 1
    out=$(am start -f 0x10000000 -n "$pkg/$cls" -d "ksu://webui?id=$MODID" 2>&1)
    case "$out" in
        *Error*|*Exception*|*error*|*Permission*)
            return 1
            ;;
        *)
            echo "$out"
            return 0
            ;;
    esac
}

find_activity() {
    pkg="$1"
    apk=$(pm path "$pkg" 2>/dev/null | head -n 1 | sed 's/^package://')
    [ -n "$apk" ] && [ -f "$apk" ] || return 1
    command -v unzip >/dev/null 2>&1 || return 1
    cls=$(unzip -p "$apk" AndroidManifest.xml 2>/dev/null | tr -d '\000' | grep -aoE '[A-Za-z0-9_.$]*WebUIActivity' | head -n 1)
    case "$cls" in
        "") return 1 ;;
        .*) cls="$pkg$cls" ;;
        *.*) ;;
        *) cls="$pkg.$cls" ;;
    esac
    echo "$cls"
}

detect_running_manager() {
    for p in /proc/[0-9]*; do
        [ -r "$p/cmdline" ] || continue
        name=$(tr '\000' ' ' < "$p/cmdline" 2>/dev/null | cut -d' ' -f1)
        case "$name" in
            com.sukisu.nova|com.sukisu.ultra|com.resukisu.resukisu|me.weishu.kernelsu|com.rifsxd.ksunext) echo "$name"; return 0 ;;
        esac
    done
    return 1
}

ORDER="com.sukisu.nova com.sukisu.ultra com.resukisu.resukisu me.weishu.kernelsu com.rifsxd.ksunext"
RUNNING=$(detect_running_manager 2>/dev/null)
if [ -n "$RUNNING" ]; then
    ORDER="$RUNNING"
    for p in com.sukisu.nova com.sukisu.ultra com.resukisu.resukisu me.weishu.kernelsu com.rifsxd.ksunext; do
        [ "$p" = "$RUNNING" ] || ORDER="$ORDER $p"
    done
fi

started=0
for pkg in $ORDER; do
    pm path "$pkg" >/dev/null 2>&1 || continue
    detected=$(find_activity "$pkg" 2>/dev/null)
    for cls in $detected com.sukisu.nova.ui.webui.WebUIActivity "$pkg.ui.webui.WebUIActivity" me.weishu.kernelsu.ui.webui.WebUIActivity com.rifsxd.ksunext.ui.webui.WebUIActivity; do
        [ -n "$cls" ] || continue
        if open_webui "$pkg" "$cls"; then
            started=1
            break
        fi
    done
    [ "$started" = "1" ] && break
done

if [ "$started" != "1" ]; then
    for pkg in $ORDER; do
        pm path "$pkg" >/dev/null 2>&1 || continue
        token=$(grep -oE 'name="intent_token">[0-9a-fA-F]+' "/data/data/$pkg/shared_prefs/settings.xml" 2>/dev/null | sed 's/.*>//' | head -n 1)
        [ -z "$token" ] && token=$(grep -oE 'name="intent_token">[0-9a-fA-F]+' "/data/user/0/$pkg/shared_prefs/settings.xml" 2>/dev/null | sed 's/.*>//' | head -n 1)
        [ -z "$token" ] && continue
        out=$(am start -a android.intent.action.VIEW -d "ksu://webui?id=$MODID&token=$token" 2>&1)
        case "$out" in
            *Error*|*Exception*|*error*) ;;
            *) echo "$out"; started=1; break ;;
        esac
    done
fi

if [ "$started" != "1" ]; then
    echo "未能自动打开 WebUI，请返回模块页点击「WebUI / 打开」按钮。"
    exit 1
fi
exit 0
