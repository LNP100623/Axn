import os
import sys
import zipfile

# 把 module/ 目录打成 KernelSU/Magisk 可刷入的 zip
# 用法：python3 scripts/mkzip.py <module目录> <输出zip>
# 保留 Unix 权限位（lockd / *.sh / update-binary 必须可执行）

SRC = sys.argv[1]
OUT = sys.argv[2]

if os.path.exists(OUT):
    os.remove(OUT)

exec_paths = set()
os.makedirs(os.path.dirname(OUT) or '.', exist_ok=True)

with zipfile.ZipFile(OUT, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
    for root, dirs, files in os.walk(SRC):
        dirs.sort()
        for name in sorted(files):
            full = os.path.join(root, name)
            rel = os.path.relpath(full, SRC)
            if name in ('.DS_Store',) or '/.git/' in '/' + rel:
                continue

            info = zipfile.ZipInfo(rel)
            # 保留 mtime，便于对比
            st = os.stat(full)
            import time
            lt = time.localtime(st.st_mtime)
            info.date_time = (lt.tm_year, lt.tm_mon, lt.tm_mday,
                              lt.tm_hour, lt.tm_min, lt.tm_sec)
            info.compress_type = zipfile.ZIP_DEFLATED

            mode = 0o644
            if st.st_mode & 0o111:
                mode = 0o755
            info.external_attr = (0o100000 | mode) << 16

            with open(full, 'rb') as f:
                z.writestr(info, f.read())

size = os.path.getsize(OUT)
print('[mkzip] %s  (%d KB, %d 文件)' % (OUT, size // 1024,
      sum(1 for _, _, fs in os.walk(SRC) for _ in fs)))
