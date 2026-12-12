#!/system/bin/sh
# 构建 Hyper Axn 模块的 lockd（Rust）
#
# 背景：本机（Redmi K90 / aarch64）直接跑 rustc 时，lld 在 Android 本体上会
# SIGSEGV（W^X 限制导致 mmap(PROT_EXEC) 失败）。可行做法是：
#   1. 用 Aharou 容器里的 aarch64-musl 工具链（rustc 本身是 aarch64 ELF）
#   2. 显式用 rootfs 的 ld-musl-aarch64.so.1 作 loader 调 rustc
#   3. 链接器用 rust 自带的 rust-lld，但必须复制成 `ld.lld` 这个名字
#      （多驱动按 argv[0] 选 flavor），并补上 rootfs 的 libgcc_s / libc
#   4. rustc 传参用 -C linker-flavor=ld.lld，否则会带 -Wl, 前缀给 lld 报错
#
# 用法：sh scripts/build-lockd.sh [rootfs 路径]
set -eu

ROOT=${1:-/data/user/0/com.aharou.agent/files/rootfs}
SRC=$(cd "$(dirname "$0")/.." && pwd)
TC=$ROOT/root/.rustup/toolchains/stable-aarch64-unknown-linux-musl
LD=$ROOT/lib/ld-musl-aarch64.so.1
LP="$ROOT/lib:$ROOT/usr/lib:$ROOT/usr/lib/gcc/aarch64-alpine-linux-musl:$TC/lib"
RL=$TC/lib/rustlib/aarch64-unknown-linux-musl/lib
OUT=$SRC/module/lockd

say() { echo "[build-lockd] $*"; }
die() { echo "[build-lockd][失败] $*" >&2; exit 1; }

[ -x "$TC/bin/rustc" ] || die "找不到 rustc：$TC/bin/rustc"
[ -f "$LD" ] || die "找不到 musl loader：$LD"

# rust-lld 是多驱动，必须叫 ld.lld 才会按 ELF 链接器工作
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
cp -f "$TC/lib/rustlib/aarch64-unknown-linux-musl/bin/rust-lld" "$WORK/ld.lld"
chmod 755 "$WORK/ld.lld"

cat > "$WORK/lld.sh" <<SHIM
#!/system/bin/sh
exec $LD --library-path "$LP:$WORK" $WORK/ld.lld "\$@"
SHIM
chmod 755 "$WORK/lld.sh"

say "编译中（aarch64-unknown-linux-musl, static）"
TMPDIR=${TMPDIR:-/data/local/tmp}
export TMPDIR

"$LD" --library-path "$LP" "$TC/bin/rustc" \
    --edition 2021 --crate-name lockd --crate-type bin \
    --target aarch64-unknown-linux-musl \
    -C linker-flavor=ld.lld -C linker="$WORK/lld.sh" \
    -C target-feature=+crt-static \
    -C opt-level=s -C lto -C codegen-units=1 -C panic=abort -C strip=symbols \
    -L "$RL" \
    -o "$OUT" "$SRC/lockd-rs/src/main.rs"

chmod 755 "$OUT"
say "完成：$OUT（$(wc -c < "$OUT") 字节）"
head -c 20 "$OUT" | od -An -tx1 | head -1
