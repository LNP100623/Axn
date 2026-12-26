#!/usr/bin/env python3
"""把 module/ 目录打包成可刷入的 KernelSU/Magisk 模块 zip。

沿用原项目 scripts/mkzip.py 的约定：
- 权限位按文件类型写死（脚本 755 / 二进制 755 / 其余 644）
- 不写目录条目，避免部分管理器解压报错
- 产物名纯 ASCII（GitHub Release 会把中文名抹成 ._）
"""
import os
import sys
import zipfile

# 需要可执行权限的文件
EXEC = {
    "customize.sh",
    "action.sh",
    "service.sh",
    "watch.sh",
    "uninstall.sh",
    "lockd",
    "META-INF/com/google/android/update-binary",
}


def main(src: str, out: str) -> None:
    src = os.path.abspath(src)
    out = os.path.abspath(out)

    files = []
    for root, _dirs, names in os.walk(src):
        for n in names:
            full = os.path.join(root, n)
            rel = os.path.relpath(full, src).replace("\\", "/")
            files.append((rel, full))
    files.sort()

    if not any(rel == "module.prop" for rel, _ in files):
        print(f"[mkzip][失败] {src} 里没有 module.prop", file=sys.stderr)
        sys.exit(1)

    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    if os.path.exists(out):
        os.remove(out)

    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for rel, full in files:
            zi = zipfile.ZipInfo(rel)
            zi.compress_type = zipfile.ZIP_DEFLATED
            mode = 0o755 if rel in EXEC else 0o644
            # zip 里的 external_attr 高 16 位是 Unix 权限
            zi.external_attr = (0o100000 | mode) << 16
            zi.create_system = 3  # Unix
            with open(full, "rb") as f:
                z.writestr(zi, f.read())

    size = os.path.getsize(out)
    print(f"[mkzip] {out}（{size} 字节，{len(files)} 个文件）")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print("用法: mkzip.py <module目录> <输出zip>", file=sys.stderr)
        sys.exit(2)
    main(sys.argv[1], sys.argv[2])
