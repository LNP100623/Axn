import json
import re
import sys
import os

# 从 CHANGELOG.md 里取指定版本的条目，作为 Release 正文
# 用法：python3 scripts/note.py <版本号>

ver = sys.argv[1] if len(sys.argv) > 1 else ''
body = ''
if os.path.exists('CHANGELOG.md'):
    txt = open('CHANGELOG.md', encoding='utf-8').read()
    if ver:
        m = re.search(r'##\s*v' + re.escape(ver) + r'.*?(?=\n##\s|\Z)', txt, re.S)
        if m:
            body = m.group(0).strip()
if not body:
    body = 'Hyper Axn 游戏方向满帧锁定 v' + ver
print(body)
