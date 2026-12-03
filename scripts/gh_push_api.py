#!/usr/bin/env python3
# git push 走 TLS EOF 时，用 Git Data API 把本地 HEAD 整棵树推到远端分支。
# 只推分支，tag 与 Release 交给 gh_release.py（它走 api/upload 域名）。
import base64
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

REPO = os.environ.get("AXN_REPO", "LNP100623/Axn")
BRANCH = os.environ.get("AXN_BRANCH", "main")
TOKEN = os.environ.get("GH_TOKEN", "")
API = "https://api.github.com/repos/" + REPO
HDR = {
    "Authorization": "Bearer " + TOKEN,
    "Accept": "application/vnd.github+json",
}


def call(url, method="GET", payload=None, timeout=150, tries=8):
    data = json.dumps(payload).encode() if payload is not None else None
    last = None
    for i in range(tries):
        try:
            req = urllib.request.Request(url, data=data, method=method, headers=HDR)
            with urllib.request.urlopen(req, timeout=timeout) as r:
                raw = r.read()
                return json.loads(raw) if raw else {}
        except urllib.error.HTTPError as e:
            body = e.read().decode(errors="replace")[:400]
            # 4xx 除了限流都不重试
            if e.code < 500 and e.code != 429:
                raise SystemExit(f"{method} {url} -> {e.code} {body}")
            last = f"{e.code} {body}"
        except Exception as e:
            last = repr(e)
        time.sleep(min(2 ** i, 20))
    raise SystemExit(f"{method} {url} 失败：{last}")


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def main():
    if not TOKEN:
        raise SystemExit("缺少 GH_TOKEN")

    head = git("rev-parse", "HEAD")
    files = git("ls-tree", "-r", "HEAD", "--name-only").splitlines()
    print(f"HEAD={head[:8]} 文件 {len(files)} 个")

    # 逐文件建 blob，保留可执行位
    tree_items = []
    for path in files:
        mode = git("ls-tree", "HEAD", "--", path).split()[0]
        blob = call(f"{API}/git/blobs", "POST", {
            "content": base64.b64encode(open(path, "rb").read()).decode(),
            "encoding": "base64",
        })
        tree_items.append({
            "path": path,
            "mode": "100755" if mode == "100755" else "100644",
            "type": "blob",
            "sha": blob["sha"],
        })

    tree = call(f"{API}/git/trees", "POST", {"tree": tree_items})
    print(f"tree={tree['sha'][:8]}")

    # 父提交：拿远端当前分支头，取不到说明是新分支
    parents = []
    try:
        ref = call(f"{API}/git/ref/heads/{BRANCH}")
        parents = [ref["object"]["sha"]]
        print(f"父提交={parents[0][:8]}")
    except SystemExit:
        print("远端分支不存在，按首个提交推")

    msg = git("log", "-1", "--pretty=%B")
    commit = call(f"{API}/git/commits", "POST", {
        "message": msg,
        "tree": tree["sha"],
        "parents": parents,
    })
    print(f"commit={commit['sha'][:8]}")

    try:
        call(f"{API}/git/refs/heads/{BRANCH}", "PATCH", {
            "sha": commit["sha"], "force": False,
        })
    except SystemExit:
        call(f"{API}/git/refs", "POST", {
            "ref": f"refs/heads/{BRANCH}", "sha": commit["sha"],
        })
    print(f"分支 {BRANCH} 已更新")

    # 复核
    now = call(f"{API}/git/ref/heads/{BRANCH}")["object"]["sha"]
    print("远端 HEAD =", now[:8], "本地 =", head[:8],
          "OK" if now == head else "不一致")


if __name__ == "__main__":
    main()
