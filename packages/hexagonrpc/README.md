<!-- SPDX-License-Identifier: MIT -->

# hexagonrpc

Upstream [linux-msm/hexagonrpc](https://github.com/linux-msm/hexagonrpc) packaged for `aarch64`. Provides `libhexagonrpc`, `hexagonrpcd` (`hexagonrpcd-sdsp.service`, `hexagonrpcd-adsp-sensorspd.service`, `hexagonrpcd-adsp-rootpd.service`), the `fastrpc` system user (`sysusers.d`), and udev permissions (`0660`, group `fastrpc`) on `/dev/fastrpc-*`.

Pinned to upstream master commit `3702396f3ef64a9e56af3aabc4d926f7007dd7ea` (2026-11-22), not the `v0.5.0` tag: master carries `hexagonrpc_open()`/`remotectl` and the reverse-tunnel listener infrastructure. The package version (`0.5.0.20261122.3702396`) carries the pin date and short commit.

Local patches:

- `0001` maps `sns_reg_version` and `ssc_hw_rev` into HexagonFS for r8q sensors.
- `0002` adds `hexagonrpcd -u`, creating the shell PD with `FASTRPC_MODE_UNSIGNED_MODULE` (0x8) so unsigned DSP shells (e.g. `fastrpc_shell_unsigned_3`) load; without `-u` the create attrs stay 0.
- `0003` implements `apps_mem` method 3 (`request_unmap64`, via `FASTRPC_IOCTL_MUNMAP`) and returns the full 64-bit `vadsp` from `request_map64` instead of truncating it to 32 bits.

Device-specific served files (sensor JSON configs, persist registry, and `socinfo` links) belong on the phone under `/usr/share/qcom/<soc>/<vendor>/<device>/` rather than in git, paired with a device systemd drop-in passing `-R <root>`.
