#!/usr/bin/env python3
"""用 GitHub REST API 把工作区的 Axn 仓库同步并发布（不依赖 git）。

用法:
    GH_TOKEN=ghp_xxx python scripts/gh_push_api.py            # 提交 + 打 tag + 建 Release + 传资产
    GH_TOKEN=ghp_xxx python scripts/gh_push_api.py --dry      # 只打印将要做什么

为什么不用 git：
    出这套东西的机器上没装 git，而 GitHub 的 Contents / Git Data / Releases
    三组 API 足够做「全量快照式提交」，对本项目（文件少、无历史合并需求）足够。

约定：
    - 只同步 module/ lockd-rs/ scripts/ 与根目录的 README/CHANGELOG/update.json/LICENSE
    - 产物名纯 ASCII（GitHub 会把中文资产名抹成 ._）
"""
import argparse
import base64
import json
import os
import sys
import urllib.error
import urllib.request

REPO = os.environ.get("AXN_REPO", "LNP100623/Axn")
API = "https://api.github.com"
TOKEN = os.environ.get("GH_TOKEN", "").strip()
BRANCH = os.environ.get("AXN_BRANCH", "main")

# 同步白名单（相对仓库根）
# 必须涵盖仓库里所有需要保留的路径：配合 base_tree 做增量提交，
# 白名单漏掉的目录不会被当作「未变更」而保留，只有在切回全量模式时才会出事，
# 但保留在名单里能避免发布时漏掉对 app/ 的改动。
SYNC = ["module", "lockd-rs/src", "lockd-rs/tests", "scripts",
        "_notes", "README.md", "CHANGELOG.md", "update.json", "LICENSE",
        "lockd-rs/Cargo.toml", "lockd-rs/Cargo.lock", ".gitignore"]
# v1.7.0 起管理界面改为模块 WebUI：允许同步时删掉旧管理端文件
ALLOW_DELETE_PREFIX = ("app/",)
ALLOW_DELETE_FILES = {"module/manager.apk", "module/action.sh", "module/watch.sh"}
SKIP_EXT = {".orig", ".bak", ".log"}
SKIP_DIR = {"target", ".gradle", "build", "dist", "__pycache__"}


def req(method, path, data=None, raw=None, content_type="application/json"):
    url = path if path.startswith("http") else API + path
    body = None
    if raw is not None:
        body = raw
    elif data is not None:
        body = json.dumps(data).encode()
    r = urllib.request.Request(url, data=body, method=method)
    r.add_header("Authorization", f"Bearer {TOKEN}")
    r.add_header("Accept", "application/vnd.github+json")
    r.add_header("User-Agent", "axn-release")
    if body is not None:
        r.add_header("Content-Type", content_type)
    try:
        with urllib.request.urlopen(r, timeout=90) as resp:
            txt = resp.read()
            return resp.status, (json.loads(txt) if txt else None)
    except urllib.error.HTTPError as e:
        err = e.read().decode(errors="replace")
        return e.code, {"error": err}


def collect(root):
    out = []
    for item in SYNC:
        p = os.path.join(root, item)
        if os.path.isfile(p):
            out.append((item, p))
            continue
        if not os.path.isdir(p):
            continue
        for dirpath, dirnames, names in os.walk(p):
            dirnames[:] = [d for d in dirnames if d not in SKIP_DIR]
            for n in names:
                if os.path.splitext(n)[1] in SKIP_EXT:
                    continue
                full = os.path.join(dirpath, n)
                rel = os.path.relpath(full, root).replace("\\", "/")
                out.append((rel, full))
    return sorted(set(out))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry", action="store_true")
    ap.add_argument("--root", default=".")
    ap.add_argument("--tag", default=None)
    ap.add_argument("--asset", default=None, help="要上传到 Release 的 zip")
    args = ap.parse_args()

    root = os.path.abspath(args.root)
    files = collect(root)
    print(f"[gh] 待同步 {len(files)} 个文件")

    if not TOKEN:
        print("[gh][失败] 缺少 GH_TOKEN", file=sys.stderr)
        return 2

    # 1. 取当前分支 HEAD
    st, ref = req("GET", f"/repos/{REPO}/git/ref/heads/{BRANCH}")
    if st != 200:
        print(f"[gh][失败] 读分支失败: {ref}", file=sys.stderr)
        return 1
    head = ref["object"]["sha"]
    st, commit = req("GET", f"/repos/{REPO}/git/commits/{head}")
    base_tree = commit["tree"]["sha"]
    print(f"[gh] HEAD={head[:8]} tree={base_tree[:8]}")

    if args.dry:
        for rel, _ in files:
            print("   ", rel)
        return 0

    # 2. 上传 blob
    entries = []
    for rel, full in files:
        with open(full, "rb") as f:
            content = base64.b64encode(f.read()).decode()
        st, blob = req("POST", f"/repos/{REPO}/git/blobs",
                       {"content": content, "encoding": "base64"})
        if st not in (200, 201):
            print(f"[gh][失败] blob {rel}: {blob}", file=sys.stderr)
            return 1
        entries.append({"path": rel, "mode": "100755" if os.access(full, os.X_OK) else "100644",
                        "type": "blob", "sha": blob["sha"]})
    print(f"[gh] blob 上传完成 {len(entries)} 个")

    # 3. 建 tree
    # 必须带 base_tree：不带就是全量快照，SYNC 白名单以外的文件会被当成删除。
    # 旧管理端（app/、module/manager.apk）已废弃，这里显式从树里移除。
    st, cur = req("GET", f"/repos/{REPO}/git/trees/{base_tree}?recursive=1")
    del_entries = []
    if st == 200 and cur and "tree" in cur:
        before_paths = {e["path"] for e in cur["tree"] if e["type"] == "blob"}
        after_paths = {e["path"] for e in entries}
        for p in sorted(before_paths - after_paths):
            if p.startswith(ALLOW_DELETE_PREFIX) or p in ALLOW_DELETE_FILES:
                del_entries.append({"path": p, "mode": "100644", "type": "blob", "sha": None})
            else:
                print(f"[gh][中止] 不允许删除文件：{p}", file=sys.stderr)
                return 1
        if del_entries:
            print(f"[gh] 删除旧管理端文件 {len(del_entries)} 个")
    entries = entries + del_entries
    st, tree = req("POST", f"/repos/{REPO}/git/trees",
                   {"base_tree": base_tree, "tree": entries})
    if st not in (200, 201):
        print(f"[gh][失败] tree: {tree}", file=sys.stderr)
        return 1
    print(f"[gh] tree={tree['sha'][:8]}")

    # 3.5 提交前核对将消失的文件：增量树不应删掉任何东西
    st, cur = req("GET", f"/repos/{REPO}/git/trees/{base_tree}?recursive=1")
    if st == 200 and cur and "tree" in cur:
        st, new = req("GET", f"/repos/{REPO}/git/trees/{tree['sha']}?recursive=1")
        if st == 200 and new and "tree" in new:
            before = {e["path"] for e in cur["tree"] if e["type"] == "blob"}
            after = {e["path"] for e in new["tree"] if e["type"] == "blob"}
            gone = sorted(before - after)
            bad_gone = [p for p in gone if not (p.startswith(ALLOW_DELETE_PREFIX) or p in ALLOW_DELETE_FILES)]
            if bad_gone:
                print(f"[gh][中止] 本次提交会删除 {len(bad_gone)} 个文件：", file=sys.stderr)
                for p in bad_gone[:20]:
                    print(f"    - {p}", file=sys.stderr)
                if len(bad_gone) > 20:
                    print(f"    ... 共 {len(bad_gone)} 个", file=sys.stderr)
                return 1
            print(f"[gh] 删除量核对通过（{len(before)} -> {len(after)}，旧管理端删除 {len(gone)} 个）")

    # 4. 建 commit
    ver = "dev"
    mp = os.path.join(root, "module", "module.prop")
    if os.path.exists(mp):
        for line in open(mp, encoding="utf-8"):
            if line.startswith("version="):
                ver = line.split("=", 1)[1].strip()
    st, cm = req("POST", f"/repos/{REPO}/git/commits",
                 {"message": f"release: {ver}", "tree": tree["sha"], "parents": [head]})
    if st not in (200, 201):
        print(f"[gh][失败] commit: {cm}", file=sys.stderr)
        return 1
    print(f"[gh] commit={cm['sha'][:8]}")

    # 5. 移动分支
    st, _ = req("PATCH", f"/repos/{REPO}/git/refs/heads/{BRANCH}",
                {"sha": cm["sha"], "force": False})
    if st != 200:
        print(f"[gh][失败] 更新分支 {st}", file=sys.stderr)
        return 1
    print(f"[gh] 分支 {BRANCH} 已更新")

    # 6. tag + Release + 资产
    tag = args.tag or ver
    st, _ = req("POST", f"/repos/{REPO}/git/refs",
                {"ref": f"refs/tags/{tag}", "sha": cm["sha"]})
    if st not in (200, 201):
        print(f"[gh][提示] tag {tag} 已存在或创建失败({st})，继续")

    st, rel = req("POST", f"/repos/{REPO}/releases",
                  {"tag_name": tag, "name": f"Hyper Axn {tag}", "draft": False,
                   "prerelease": False,
                   "body": open(os.path.join(root, "CHANGELOG.md"), encoding="utf-8").read()[:60000]})
    if st not in (200, 201):
        print(f"[gh][失败] Release: {rel}", file=sys.stderr)
        return 1
    upload_url = rel["upload_url"].split("{")[0]
    print(f"[gh] Release {tag} 已建")

    if args.asset and os.path.isfile(args.asset):
        name = os.path.basename(args.asset)
        with open(args.asset, "rb") as f:
            data = f.read()
        st, asset = req("POST", f"{upload_url}?name={name}", raw=data,
                        content_type="application/zip")
        if st not in (200, 201):
            print(f"[gh][失败] 上传资产: {asset}", file=sys.stderr)
            return 1
        print(f"[gh] 资产已上传 {name}（{len(data)} 字节）")
        # 复核
        st, chk = req("GET", f"/repos/{REPO}/releases/tags/{tag}")
        if st == 200:
            for a in chk.get("assets", []):
                print(f"[gh]   verify: {a['name']} {a['size']}")

    print("[gh] 完成")
    return 0


if __name__ == "__main__":
    sys.exit(main())
