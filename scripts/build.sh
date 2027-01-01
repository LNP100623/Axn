#!/system/bin/sh
# 打包 Hyper Axn 模块成可刷入的 zip
# 用法：sh scripts/build.sh
# 产物：dist/HyperAxn_v<版本>.zip
# 注意：产物名必须纯 ASCII，GitHub Release 上传中文文件名会被抹成 ._

set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
MOD="$ROOT/module"
DIST="$ROOT/dist"

say() { echo "[build] $*"; }
die() { echo "[build][错误] $*" >&2; exit 1; }

# python 解释器：Windows 下通常只有 python，没有 python3
PY=""
for c in python3 python py; do
    if command -v "$c" >/dev/null 2>&1; then PY="$c"; break; fi
done
[ -n "$PY" ] || die "找不到 python（需要 python3 / python / py 之一）"

[ -d "$MOD" ] || die "找不到 module 目录：$MOD"
[ -f "$MOD/module.prop" ] || die "找不到 module/module.prop"

# ---------- 读取版本 ----------
VER=$(sed -n 's/^version=v\{0,1\}//p' "$MOD/module.prop" | head -1)
CODE=$(sed -n 's/^versionCode=//p' "$MOD/module.prop" | head -1)
[ -n "$VER" ] || die "module.prop 里没有 version"
[ -n "$CODE" ] || die "module.prop 里没有 versionCode"
say "版本：v$VER (code=$CODE)"

# ---------- 校验内置 WebUI ----------
# v1.7.0 起管理界面就是模块自带的 webroot（无 APK）
[ -f "$MOD/webroot/index.html" ] || die "缺少模块 WebUI：module/webroot/index.html"
[ -f "$MOD/webroot/app.js" ] || die "缺少模块 WebUI 脚本：module/webroot/app.js"
[ -f "$MOD/webroot/style.css" ] || die "缺少模块 WebUI 样式：module/webroot/style.css"
[ ! -e "$MOD/manager.apk" ] || die "v1.7.0 起不再打包 APK，请删除 module/manager.apk"
if command -v node >/dev/null 2>&1; then
    node --check "$MOD/webroot/app.js" || die "webroot/app.js 语法错误"
fi
say "内置 WebUI：webroot（index.html / style.css / app.js）"

# lockd 启动日志里的版本要对得上（二进制被 strip 过，找不到不算错）
if [ -f "$MOD/lockd" ]; then
    if ! grep -qa "v$VER" "$MOD/lockd"; then
        say "[提示] lockd 二进制里没有 v$VER 字符串（已 strip，正常）"
    fi
fi

# ---------- 检查必需文件 ----------
for f in customize.sh service.sh uninstall.sh hot_reload.sh lockd webroot/index.html webroot/style.css META-INF/com/google/android/update-binary; do
    [ -f "$MOD/$f" ] || die "缺少必需文件：module/$f"
done
[ -x "$MOD/lockd" ] || { say "给 lockd 加执行位"; chmod 755 "$MOD/lockd"; }
chmod 755 "$MOD/META-INF/com/google/android/update-binary" 2>/dev/null || true
chmod 755 "$MOD/customize.sh" "$MOD/service.sh" "$MOD/uninstall.sh" "$MOD/hot_reload.sh" 2>/dev/null || true

# ---------- 组装 zip ----------
NAME="HyperAxn_v$VER.zip"
mkdir -p "$DIST"
OUT="$DIST/$NAME"
rm -f "$OUT"

say "打包 -> $NAME"
"$PY" "$ROOT/scripts/mkzip.py" "$MOD" "$OUT"

[ -f "$OUT" ] || die "打包失败，产物不存在"
SIZE=$(wc -c < "$OUT" | tr -d ' ')
say "完成：$OUT（$((SIZE / 1024)) KB）"
echo "$OUT"
