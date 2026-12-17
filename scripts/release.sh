#!/system/bin/sh
# 打包并发布到 GitHub Release
# 用法：
#   GH_TOKEN=ghp_xxx sh scripts/release.sh         # 打包 + 提交 + 打 tag + 推送 + 发 Release
#   sh scripts/release.sh --dry                    # 只打包，不碰网络

set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

REPO="${AXN_REPO:-LNP100623/Axn}"
DRY=0
[ "${1:-}" = "--dry" ] && DRY=1

say() { echo "[release] $*"; }
die() { echo "[release][错误] $*" >&2; exit 1; }

# ---------- 1. 打包 ----------
OUT=$(sh scripts/build.sh 2>&1 | tail -1)
[ -f "$OUT" ] || die "打包失败：$OUT"
NAME=$(basename "$OUT")
VER=$(sed -n 's/^version=v\{0,1\}//p' module/module.prop | head -1)
TAG="v$VER"
say "产物 $NAME   版本 $TAG"

# ---------- 1.5 同步 update.json（KSU/Magisk 管理器靠它检测更新）----------
# 必须与 module.prop 的 version / versionCode 一致，否则管理器判断不出来
CODE=$(sed -n 's/^versionCode=//p' module/module.prop | head -1)
cat > update.json <<JSONEOF
{
  "version": "$TAG",
  "versionCode": $CODE,
  "zipUrl": "https://github.com/$REPO/releases/download/$TAG/$NAME",
  "changelog": "https://raw.githubusercontent.com/$REPO/main/CHANGELOG.md"
}
JSONEOF
say "update.json 已同步（$TAG / $CODE）"

# ---------- 2. 校验 zip ----------
python3 scripts/checkzip.py "$OUT" >/dev/null || die "zip 权限位检查未通过，拒绝发布"
say "权限位检查通过"

if [ "$DRY" = "1" ]; then
    say "--dry 模式结束，产物：$OUT"
    exit 0
fi

# ---------- 3. 凭据 ----------
[ -n "${GH_TOKEN:-}" ] || die "缺少 GH_TOKEN（GitHub 令牌，需 repo 权限）"

# ---------- 4. git 提交 ----------
if [ ! -d .git ]; then
    say "初始化仓库"
    git init -q
    git remote add origin "https://github.com/$REPO.git"
fi

git add -A
if git diff --cached --quiet; then
    say "无变更，跳过 commit"
else
    git -c user.name="${GIT_NAME:-Hyper Axn Bot}" \
        -c user.email="${GIT_EMAIL:-bot@hyperaxn.local}" \
        commit -q -m "release: $TAG" || die "commit 失败"
    say "已提交"
fi

# ---------- 5. tag ----------
if git rev-parse "$TAG" >/dev/null 2>&1; then
    # tag 已存在时必须确认它指向当前提交：否则重发会让标签与产物对不上
    TAG_SHA=$(git rev-list -n1 "$TAG")
    HEAD_SHA=$(git rev-parse HEAD)
    [ "$TAG_SHA" = "$HEAD_SHA" ] || die "tag $TAG 已存在且指向 $TAG_SHA，不是当前 HEAD $HEAD_SHA；请改版本号或先删旧 tag"
    say "tag $TAG 已存在且指向当前提交"
else
    git tag -a "$TAG" -m "Hyper Axn $TAG" || die "打 tag 失败"
    say "已创建 tag $TAG"
fi

# ---------- 6. push ----------
REMOTE="https://x-access-token:$GH_TOKEN@github.com/$REPO.git"
BRANCH=$(git symbolic-ref --short HEAD 2>/dev/null || echo main)
git push -q "$REMOTE" "$BRANCH" || die "推送分支失败"
say "已推送 $BRANCH"
git push -q "$REMOTE" "$TAG" || die "推送 tag 失败"
say "已推送 $TAG"

# ---------- 7. Release ----------
python3 scripts/note.py "$VER" > /tmp/axn-release-note.md
python3 scripts/gh_release.py create "$REPO" "$TAG" /tmp/axn-release-note.md
python3 scripts/gh_release.py upload "$REPO" "$TAG" "$OUT"

# ---------- 8. 管理 App（可选，与模块版本独立）----------
# 模块文档、WebUI 都指引到 Releases 下载管理 App，漏传就会点进去落空。
# 传 AXN_APK 指定 APK 路径；不传则跳过并提示。
if [ -n "${AXN_APK:-}" ]; then
    [ -f "$AXN_APK" ] || die "AXN_APK 指向的 APK 不存在：$AXN_APK"
    APKNAME="HyperAxn_Manager_$(basename "$AXN_APK" .apk).apk"
    cp "$AXN_APK" "/tmp/$APKNAME"
    python3 scripts/gh_release.py upload "$REPO" "$TAG" "/tmp/$APKNAME"
    say "已上传管理 App：$APKNAME"
else
    say "[警告] 未传 AXN_APK，本次 Release 不含管理 App"
fi

say "全部完成"
