#!/bin/bash
# SPDX-License-Identifier: MIT
# Build the Rust Hexagon v66 CDSP skeleton with the local Snapdragon SDK.
# Usage: hexagon/build-skel.sh [OUTPUT.so]
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
root=$PWD
out=${1:-$root/build/libomamobile_npu.so}
[[ $out == /* ]] || out=$PWD/$out
sdk=${HEXAGON_SDK:-$HOME/.local/share/villex-snapdragon-sdk/hexagon/6.7.0.0}
tools=$sdk/tools/HEXAGON_Tools/21.0.04/Tools
[[ -x $tools/bin/hexagon-link ]] || { echo "missing Hexagon SDK linker at $tools/bin/hexagon-link" >&2; exit 1; }
[[ -x $tools/bin/hexagon-llvm-objcopy ]] || { echo "missing hexagon-llvm-objcopy" >&2; exit 1; }
targetdir=${CARGO_TARGET_DIR:-$root/build/cargo-skel}
[[ $targetdir == /* ]] || targetdir=$root/$targetdir
(cd rust/npu-skel && RUSTC_BOOTSTRAP=1 cargo build --release -Z build-std=core --target-dir "$targetdir")
mkdir -p "$(dirname -- "$out")"
p=$tools/target/hexagon/lib/v68/G0/pic
log=$(mktemp)
if ! "$tools/bin/hexagon-link" --eh-frame-hdr --hash-style=sysv -march=hexagon \
  -shared -call_shared -G0 -Bsymbolic -soname libomamobile_npu.so -o "$out" \
  "$p/initS.o" -L"$p" -L"$tools/target/hexagon/lib/v68/G0" \
  -L"$tools/target/hexagon/lib/v68" -L"$tools/target/hexagon/lib" \
  -u npu_skel_invoke \
  "$targetdir/hexagon-unknown-none-elf/release/libomamobile_npu_skel.a" \
  --no-as-needed -lc -lgcc "$p/finiS.o" >"$log" 2>&1; then
  cat "$log" >&2; rm -f "$log"; exit 1
fi
grep -v "__register_frame_info" "$log" >&2 || true
rm -f "$log"
# rustc emits v68-era metadata; mark the ELF as Hexagon v66 and drop the
# .hexagon.attributes section so the loader accepts it on SM8250.
python3 - "$out" <<'PY'
import struct, sys
p = sys.argv[1]
d = bytearray(open(p, 'rb').read())
struct.pack_into('<I', d, 0x24, 0x66)
shoff = struct.unpack_from('<I', d, 0x20)[0]
shentsize = struct.unpack_from('<H', d, 0x2e)[0]
shnum = struct.unpack_from('<H', d, 0x30)[0]
shstrndx = struct.unpack_from('<H', d, 0x32)[0]
stroff = struct.unpack_from('<I', d, shoff + shstrndx * shentsize + 16)[0]
for i in range(shnum):
    off = shoff + i * shentsize
    nameoff = struct.unpack_from('<I', d, off)[0]
    end = d.find(b'\0', stroff + nameoff)
    if bytes(d[stroff + nameoff:end]) == b'.hexagon.attributes':
        for j in range(shentsize):
            d[off + j] = 0
open(p, 'wb').write(d)
PY
