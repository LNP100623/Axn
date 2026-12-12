#!/usr/bin/env python3
"""校验本机可用的 GitHub 凭据（只打印「是否可用」，绝不打印 token 本身）。"""
import base64
import json
import os
import sys
import urllib.error
import urllib.request

CRED = os.environ.get(
    "AXN_CRED_FILE",
    r"F:\K90_backup_2026-12-11\05_aharou\com.aharou.agent\files\aharou\git-credentials",
)


def load_token():
    """Aharou 的 git-credentials 是「store 格式串倒序后再 base64」。
    形如 raw[::-1] 解码后得到 https://user:ghp_xxx@github.com
    """
    if os.environ.get("GH_TOKEN"):
        return os.environ["GH_TOKEN"].strip()
    if not os.path.exists(CRED):
        return None
    raw = open(CRED, encoding="utf-8").read().strip()
    for transform in ("reverse", "plain"):
        s = raw[::-1] if transform == "reverse" else raw
        try:
            txt = base64.b64decode(s).decode("utf-8", errors="strict")
        except Exception:
            continue
        if "github.com" in txt and "@" in txt:
            # https://user:token@github.com
            cred = txt.split("://", 1)[-1].split("@", 1)[0]
            if ":" in cred:
                return cred.split(":", 1)[1].strip()
    return None


def main():
    tok = load_token()
    if not tok:
        print("NO_TOKEN", file=sys.stderr)
        return 2
    print(f"token 已载入（长度 {len(tok)}，前缀 {tok[:4]}…，不打印全文）")

    r = urllib.request.Request("https://api.github.com/user")
    r.add_header("Authorization", f"Bearer {tok}")
    r.add_header("User-Agent", "axn-check")
    try:
        with urllib.request.urlopen(r, timeout=60) as resp:
            me = json.loads(resp.read())
        print(f"登录用户: {me.get('login')}")
    except urllib.error.HTTPError as e:
        print(f"鉴权失败 HTTP {e.code}", file=sys.stderr)
        return 1

    # 检查仓库权限
    r = urllib.request.Request("https://api.github.com/repos/LNP100623/Axn")
    r.add_header("Authorization", f"Bearer {tok}")
    r.add_header("User-Agent", "axn-check")
    try:
        with urllib.request.urlopen(r, timeout=60) as resp:
            repo = json.loads(resp.read())
        print(f"仓库: {repo['full_name']}  private={repo['private']}")
        print(f"权限: {repo.get('permissions')}")
    except urllib.error.HTTPError as e:
        print(f"读仓库失败 HTTP {e.code}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
