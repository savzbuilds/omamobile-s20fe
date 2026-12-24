<!-- SPDX-License-Identifier: MIT -->

# Hexagon NPU — Samsung Galaxy S20 FE (`r8q`)

**Status:** **No NPU inference yet (2026-12-24).** The CDSP Hexagon v66
unsigned-PD path is unblocked at creation, but a custom unsigned skeleton
does not yet run end to end. Minico-M2-1.7B-Q4_K_M is served on CPU.
**Last updated:** 2026-12-24

Verified on the S20 FE, kernel
`7.3.0-rc6-omamobile-push1-g5e73b5c96309`, `userdata` root.

---

## Status

- The CDSP secure-boot rejection that previously parked the v66 path was a
  missing FastRPC create attribute, not the unsigned skeleton itself. With
  `attrs=0x8` an unsigned process domain (PD) starts (see below).
- The remaining CDSP blocker is userspace: `hexagonrpc` does not yet
  implement the reverse-tunnel `apps_mem` methods the unsigned shell needs.
  No custom unsigned v66 skeleton has executed to completion, and no
  NPU speedup is claimed.
- The dedicated `npu@9910000` (HTA) is a separate path with no mainline
  driver or firmware and no open `llama.cpp` backend. Nothing in this
  document changes that.

## What is verified (2026-12-24)

- `FASTRPC_IOCTL_INIT_CREATE` on `/dev/fastrpc-cdsp` with
  `/usr/share/qcom/dsp/cdsp/fastrpc_shell_unsigned_3` and
  `attrs=0x8` (`FASTRPC_MODE_UNSIGNED_MODULE`) returns `0`: the unsigned
  PD starts. The same call with `attrs=0` fails. `hexagonrpc` 0.5.0's
  `create_shell_pd()` hardcodes `attrs=0`.
- Building `hexagonrpc` master (not the tagged 0.5.0) on the phone and
  patching `create_shell_pd()` to set `attrs=0x8` for the unsigned shell
  makes `INIT_CREATE` return `0` and the reverse-tunnel listener register
  (`register_fastrpc_listener ret=0`).
- The shell wraps a handle-open name: `hexagonrpc_open(fd, "calculator",
  ...)` requests `libcalculator_skel.so`. Passing
  `"libcalculator_skel.so"` instead produces a
  `liblibcalculator_skel.so_skel.so` file error.
- Opening `"calculator"` reached the reverse tunnel: the unsigned shell
  called `apps_mem` `request_unmap64` (method 3, `sc=0x03010000`), which
  `hexagonrpc` master does not implement (`apps_mem_procs[3]` is `NULL`).
  `run_fastrpc_listener()` treats `AEE_EUNSUPPORTED` as fatal, exits, and
  the client hangs in its FastRPC invoke.
- The CDSP FastRPC channel can wedge after a leaked/killed PD; a clean
  reboot recovers it. Avoid killing the daemon while a PD is active.
- The v66 test skeleton `/usr/share/qcom/dsp/cdsp/libcalculator_skel.so`
  (built earlier with Hexagon SDK 5.4.2, a 14 KiB Hexagon ELF) is already
  on the phone.

## Remaining work

1. **FastRPC `apps_mem` (CDSP).** Implement/port `request_map64` /
   `request_unmap64` and the unsigned-PD memory path from the open-source
   Qualcomm FastRPC userspace (`src/apps_mem_imp.c`; `apps_mem.idl` lists
   both methods) into `hexagonrpc` master, and keep the listener alive on
   unimplemented reverse methods instead of exiting on
   `AEE_EUNSUPPORTED`. Then run the `calculator_sum` client to prove a
   custom unsigned v66 skeleton executes on CDSP. Commit no vendor
   blobs; the FastRPC userspace is BSD-3-Clause.
2. **SDK 5.4 and v66 integer kernels (llama.cpp).** Hexagon SDK 5.4 is
   not installed on the laptop: only SDK 6.7
   (`~/.local/share/villex-snapdragon-sdk/hexagon/6.7.0.0`, and the
   `ghcr.io/snapdragon-toolchain/arm64-android:v0.8` image) is present,
   and 6.7 rejects `-mv66` and offers only `computev68+`. Upstream
   `llama.cpp` master (checked 2026-12-24,
   `d5805a310531ead22814f7be4c148252bb0bcb4b`) builds `ggml-hexagon`
   skeletons only for v73/v75/v79/v81/v85, and its HTP kernels use
   float/QFloat/HMX intrinsics guarded at `__HVX_ARCH__ >= 68`. A prior
   SDK 5.4.2 probe showed v66 HVX exposes only integer intrinsics, so the
   v66 port needs a new integer-only kernel family (e.g.
   `Q6_Vw_vrmpy*`), not a config flag.
3. **HTA (`npu@9910000`).** No mainline driver, no firmware, and no open
   `llama.cpp` backend. Separate from the CDSP work above; do not conflate
   the two.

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
- `hexagonrpc` (linux-msm):
  [github.com/linux-msm/hexagonrpc](https://github.com/linux-msm/hexagonrpc)
  — master, not the tagged 0.5.0
- Qualcomm FastRPC userspace (BSD-3-Clause):
  [github.com/qualcomm/fastrpc](https://github.com/qualcomm/fastrpc)
- Packages: [`packages/omamobile-device-r8q`](../../packages/omamobile-device-r8q),
  [`packages/omamobile-ai`](../../packages/omamobile-ai)
