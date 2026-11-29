#!/system/bin/sh
# 构建 lockd（Rust 版）并放到 module/lockd
# 用法：sh scripts/build-lockd.sh
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT/lockd-rs"
# 必须静态链接：Android 上没有 musl 动态加载器
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release
cp target/release/lockd "$ROOT/module/lockd"
chmod 755 "$ROOT/module/lockd"
echo "[build-lockd] 完成: $(wc -c < "$ROOT/module/lockd") 字节"
