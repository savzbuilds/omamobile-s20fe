<!-- SPDX-License-Identifier: MIT -->

# Hexagon NPU — Samsung Galaxy S20 FE (`r8q`)

**Status:** **Minico-M2-1.7B Q4_K_M prefill matmuls run on the CDSP NPU
through the Rust `omamobile-llama` backend (2026-12-24).** Large-batch
prefill measures ~78 pp512 t/s versus ~54 pp512 t/s CPU on the S20 FE;
short prompts and decode stay on CPU.
**Last updated:** 2026-12-24

Verified on the S20 FE, kernel
`7.3.0-rc6-omamobile-push1-g5e73b5c96309`, `userdata` root.

---

## Status

- The CDSP unsigned-PD path works end to end: `hexagonrpcd -u` creates
  the shell PD with `FASTRPC_MODE_UNSIGNED_MODULE` (0x8), the
  `apps_mem` unmap path is implemented, and a custom v66 skeleton runs
  on CDSP.
- `packages/omamobile-llama` now includes:
  - a Rust host library (`rust/npu/`) linked into `ggml-cpu` by
    `0001-npu-hook.patch`: activation quantization (NEON, fixed point),
    GGUF Q4_K/Q6_K repacking into 32-row HVX tiles, dma-buf streaming,
    and FastRPC invocation;
  - a `no_std` Rust Hexagon v66 skeleton (`rust/npu-skel/`) with
    integer-only HVX `vrmpy` kernels (4 rowgroups x 2 tokens, K-chunked
    K-outer loop order to keep activation slices in cache, vectorized
    float output conversion without float intrinsics).
- `packages/omamobile-ai` spawns `llama-server` under
  `hexagonrpcd -u` via `omamobile-npu-wrapper` when `NPU=1` (set by the
  r8q device drop-in). `packages/omamobile-device-r8q` adds the
  `fastrpc`/`video` supplementary groups for the sandboxed supervisor.
- The dedicated `npu@9910000` (HTA) still has no mainline driver,
  firmware, or open backend; this work uses the CDSP only.

## Verified on the phone (2026-12-24)

- `selftest` against real Minico-M2 tensors (`shortconv.in_proj`,
  `shortconv.out_proj`, `ffn_gate`, `ffn_down`): all PASS, RMS relative
  error 1.2e-2–1.9e-2 versus dequantized reference.
- `llama-bench -p 512 -n 0 -r 3` with `taskset -c 4-7 -t 4`:
  **78.17 ± 3.06 pp512 t/s** NPU vs **54.43 ± 0.55 pp512 t/s** CPU.
- Installed packages `omamobile-llama 1.0.0.20261118.98d67c8-3`,
  `omamobile-ai 0.1.3-1`, `omamobile-device-r8q 0.1.45-1`; supervisor
  `/v1/chat/completions` worked end to end (llama-server child under
  `hexagonrpcd -u`) and `systemctl stop omamobile-ai` left no child
  processes behind.
- Batches below 128 tokens (and decode) fall back to CPU: repacking all
  weights costs ~0.5 s per prefill pass, so short prompts are faster on
  CPU. `OMAMOBILE_NPU_LOG=1` prints per-matmul pack/quant/NPU/copy times.

## Constraints and notes

- FastRPC maps any single input/output buffer above ~8 MiB with
  `Error Creating map -12`; the host chunks output rows so every fd
  buffer stays under `8 MiB - 4 KiB`.
- Do not kill `hexagonrpcd` while a PD/client is active: leaked FastRPC
  mappings accumulate and can make later maps fail with
  `Error Creating map -12`; a clean reboot clears the state. Stop the
  client first, then the daemon.
- The v66 CDSP has no usable FP HVX intrinsics; both the skeleton and
  output conversion are integer/HVX only. The skeleton is built on the
  laptop with Snapdragon SDK 6.7 and ELF-patched to v66 by
  `packages/omamobile-llama/hexagon/build-skel.sh` (the `.so` is staged
  locally in gitignored `prebuilt/`).

## Current best (CPU fallback)

`omamobile-device-r8q` 0.1.45 ships
`/etc/omamobile-ai.conf.d/10-sm8250.conf` (`CPU_AFFINITY=4-7`,
`THREADS=4`, `CTX_SIZE=32768`, `LOAD_MODE=none`, `PARALLEL=2`,
`KV_UNIFIED=1`, `NPU=1`). CPU serves decode and short prompts; measured
~54–60 pp512 / 16–19 tg128 t/s on Minico-M2-Q4_K_M.

## References

- `llama.cpp` pinned commit `98d67c8d536dc584897c4adb2510509796517222`
- `hexagonrpc` (linux-msm), pinned to master `3702396`:
  [github.com/linux-msm/hexagonrpc](https://github.com/linux-msm/hexagonrpc)
- Packages: [`packages/omamobile-llama`](../../packages/omamobile-llama),
  [`packages/hexagonrpc`](../../packages/hexagonrpc),
  [`packages/omamobile-device-r8q`](../../packages/omamobile-device-r8q),
  [`packages/omamobile-ai`](../../packages/omamobile-ai)
