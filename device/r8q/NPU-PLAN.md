<!-- SPDX-License-Identifier: MIT -->

# Hexagon NPU — Samsung Galaxy S20 FE (`r8q`)

**Status:** **A custom unsigned CDSP v66 skeleton now executes on the phone
(2026-12-24), but llama.cpp / Minico-M2 NPU inference is still not
implemented.** No NPU inference speedup is claimed; CPU serves Minico-M2.
**Last updated:** 2026-12-24

Verified on the S20 FE, kernel
`7.3.0-rc6-omamobile-push1-g5e73b5c96309`, `userdata` root.

---

## Status

- The CDSP unsigned-PD path works end to end: `hexagonrpcd -u` creates
  the shell PD with `FASTRPC_MODE_UNSIGNED_MODULE` (0x8), the
  `apps_mem` unmap path is implemented, and a custom v66 calculator
  skeleton runs on CDSP (below).
- `llama.cpp` still has no usable v66 backend, and the dedicated
  `npu@9910000` (HTA) has no mainline driver, firmware, or open
  backend. Neither changes with the calculator probe.

## What is verified (2026-12-24)

- `hexagonrpc` was updated in commit `81eb6eb2` to package
  `hexagonrpc 0.5.0.20261122.3702396-1`: upstream master pinned at
  `3702396` (2026-11-22), patch `0001` refreshed for master's
  `rpcd_builder.c`, patch `0002` adds `hexagonrpcd -u`, which sets
  `FASTRPC_MODE_UNSIGNED_MODULE` (0x8) on create, and patch `0003`
  implements `apps_mem` `request_unmap64` (method 3) via
  `FASTRPC_IOCTL_MUNMAP` and returns the full 64-bit `vadsp` from
  `request_map64`.
- The package is installed on the phone. `hexagonrpcd-sdsp` and
  `iio-sensor-proxy` stayed active and the accelerometer worked
  (~9.85 m/s² Z via `monitor-sensor --accel` and `ssccli`). After a
  restart the SDSP daemon logged one `Unsupported handle:
  4294967295`, systemd restarted it once, and it stayed active.
- The CDSP unsigned-PD calculator ran on the DSP: both test sums
  returned `ret=0` with the expected totals, and no
  `fastrpc`/`cdsp`/`fault`/`smmu` lines appeared in `dmesg`. The
  skeleton is the on-phone v66 `/usr/share/qcom/dsp/cdsp/libcalculator_skel.so`
  (Hexagon SDK 5.4.2, 14 KiB).
- The full URI is required. The short name `"calculator"` makes the
  shell look for `calculator_skel_invoke` and fail (`Undefined
  symbol "calculator_skel_invoke"`); the skeleton exports
  `calculator_skel_handle_invoke` and embeds the full URI. Passing
  `"libcalculator_skel.so"` as a name gives
  `liblibcalculator_skel.so_skel.so`.

## Reproducible probe

Start the unsigned CDSP daemon (leaving it running with `-p` keeps
the PD alive):

```sh
/usr/bin/hexagonrpcd -f /dev/fastrpc-cdsp -d cdsp -R /usr/share/qcom -u -c /usr/share/qcom/dsp/cdsp/fastrpc_shell_unsigned_3 -p /tmp/calc_hrpc_uri
```

The client then calls `hexagonrpc_open(fd,
"file:///libcalculator_skel.so?calculator_skel_handle_invoke&_modver=1.0&_idlver=1.2.3",
...)` and `hexagonrpc()` with method 2 (args: `HRPC_ARG_BLOB_SEQ`
int32 in, `HRPC_ARG_OUT_BLOB` uint64 out). Expected output:

```text
[calc] opened handle=2015136
[calc] calculator_sum(1..16) ret=0 sum=136 expected=136
[calc] calculator_sum(10,20,30,40) ret=0 sum=100 expected=100
```

Do not kill `hexagonrpcd` while a PD is active: it can wedge the
FastRPC channel (a clean reboot recovers it). A zombie client is
expected while the daemon keeps the PD alive.

## Remaining work

1. **SDK 5.4 and v66 integer kernels (llama.cpp).** Hexagon SDK 5.4
   is not on the laptop: only SDK 6.7
   (`~/.local/share/villex-snapdragon-sdk/hexagon/6.7.0.0` and the
   `ghcr.io/snapdragon-toolchain/arm64-android:v0.8` image) is
   present, and it cannot target v66; SDK 5.4 is needed to compile
   any new v66 skeleton. Upstream `llama.cpp` master (checked
   2026-12-24, `d5805a310531ead22814f7be4c148252bb0bcb4b`) builds
   `ggml-hexagon` skeletons only for v73–v85, and its kernels use
   float/QFloat/HMX intrinsics guarded at `__HVX_ARCH__ >= 68`. A
   prior SDK 5.4.2 probe showed v66 HVX exposes only integer
   intrinsics, so the v66 port needs a new integer-only kernel
   family (e.g. `Q6_Vw_vrmpy*`), not a config flag.
2. **HTA (`npu@9910000`).** No mainline driver, no firmware, and no
   open `llama.cpp` backend. Separate from the CDSP work above; do
   not conflate the two.

## Current best (CPU)

`omamobile-device-r8q` 0.1.44 ships
`/etc/omamobile-ai.conf.d/10-sm8250.conf`:

```ini
CPU_AFFINITY=4-7  THREADS=4  CTX_SIZE=32768
LOAD_MODE=none   PARALLEL=2  KV_UNIFIED=1
```

For Minico-M2-1.7B-Q4_K_M, `llama-bench` (performance profile,
`-p512 -n128`) went from 32.26 pp512 / 13.76 tg128 t/s with the old
`THREADS=2` / no-affinity defaults to ~54–58 pp512 / 16–19 tg128 t/s
with `taskset 4-7 -t4`. One supervisor request measured 56.97 prompt /
20.97 predicted tok/s. This CPU configuration, not the NPU, is the
working speedup.

## References

- `llama.cpp` upstream master, checked 2026-12-24:
  `d5805a310531ead22814f7be4c148252bb0bcb4b`
  ([commit](https://github.com/ggml-org/llama.cpp/commit/d5805a310531ead22814f7be4c148252bb0bcb4b))
- `hexagonrpc` (linux-msm), pinned to master `3702396`:
  [github.com/linux-msm/hexagonrpc](https://github.com/linux-msm/hexagonrpc)
- Packages: [`packages/hexagonrpc`](../../packages/hexagonrpc),
  [`packages/omamobile-device-r8q`](../../packages/omamobile-device-r8q),
  [`packages/omamobile-ai`](../../packages/omamobile-ai)
