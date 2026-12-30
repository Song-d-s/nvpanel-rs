<div align="center">
  <img src="system/icons/nvpanel.svg" width="84" alt="nvpanel-rs logo" />
  <h1>nvpanel-rs</h1>
  <p>
    <strong>Native Rust NVIDIA GPU control center for KDE Plasma 6 (Wayland).</strong><br />
    Replacing <code>nvidia-settings</code> with strict privilege isolation, atomic hardware tuning, native Digital Vibrance and ICC calibration, display management, and per-game profile leases.
  </p>
  <p>
    <a href="https://github.com/eduualvesss/nvpanel-rs/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/eduualvesss/nvpanel-rs/ci.yml?branch=main&amp;style=flat-square&amp;label=CI" alt="CI Status" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-76b900?style=flat-square" alt="License: MIT" /></a>
    <img src="https://img.shields.io/badge/Rust-Edition%202021-3ecf8e?style=flat-square" alt="Rust Edition 2021" />
    <img src="https://img.shields.io/badge/Target-KDE%20Plasma%206%20%C2%B7%20Wayland-242933?style=flat-square" alt="Target: KDE Plasma 6 Wayland" />
  </p>
</div>

<p align="center">
  <img src="docs/assets/demo.gif" alt="nvpanel-rs demo on KDE Plasma 6 Wayland" width="800" />
</p>

<p align="center">
  <img src="docs/assets/overview.png" alt="nvpanel-rs System Overview on KDE Plasma 6 Wayland" width="960" />
  <br />
  <sub><strong>System Overview:</strong> live GPU telemetry, daemon/KDE session status, NVKMS ABI check, and NvAPI V/F status on KDE Plasma 6 (Wayland).</sub>
</p>

> **UI Language Note:** Screenshots reflect the current desktop interface, which uses Brazilian Portuguese (`pt-BR`) labels. English localization and full i18n support are planned on the roadmap.

## Key Features

- **GPU Tuning & Telemetry (`nvpanel-daemon`):** Power Limit, Temperature Limit (`temp_limit_c`), Core and Memory clock offsets, NvAPI V/F Curve read and write (`VF_WRITE_VALIDATED = true` with atomic rollback), and multi-fan curves with hysteresis, 100% critical temperature override, and thermal fail-safe after 3 consecutive read failures.
- **Native Wayland Display & Color (`nvpanel-kde` & `nvpanel-nvkms`):** Direct `execve` `kscreen-doctor` bridge (no shell interpolation) with 15-second automatic display rollback, EDID timing limit validation, silent KWin/DRM rejection detection with exact `gamescope` fallback commands, rootless NVKMS Digital Vibrance (`-1024..=1023`) and `SetColorOutput` (RGB/YCbCr space and full/limited range), plus a pure-Rust ICC v2.4 generator (`chad` Bradford D65->D50 + 3x256 u16 `vcgt`) with automatic reapplication after hotplug (`NETLINK_KOBJECT_UEVENT`) and suspend (`login1`).
- **Per-Game Profiles & Leases (`nvpanel-run`):** Run games with `nvpanel-run --profile <name> -- %command%` to acquire a temporary PID-bound GPU profile lease, inject per-profile 3D environment variables (`env_3d`), optionally wrap execution in `gamescope`, and automatically revert state even if the game exits via `SIGKILL`.
- **Desktop UI & Pure D-Bus CLI (`nvpanel-ui` & `nvpanel-cli`):** Unprivileged `iced 0.13` interface supporting both `wgpu` and `tiny-skia` renderers, an *Applied vs. Staged* commit model, 10 dedicated screens, and pure-vector Canvas widgets; paired with a full pure D-Bus CLI (`status`, `vf-curve`, `profiles`, `leases`, `logs`, `display`, `gamescope`, `cvt`, `recovery-guide`).

## Interface Gallery

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/vf-curve.png" alt="nvpanel-rs V/F Curve Editor" />
      <br />
      <sub><strong>V/F Curve (NvAPI):</strong> 80-point voltage/frequency curve visualization, point inspector, and cap/flatten controls.</sub>
    </td>
    <td width="50%" valign="top">
      <img src="docs/assets/fan-control.png" alt="nvpanel-rs Fan Control" />
      <br />
      <sub><strong>Fan Control:</strong> VBIOS auto, fixed manual percentage, and interactive multi-point custom fan curve modes.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/assets/display-color.png" alt="nvpanel-rs Desktop Color and Digital Vibrance" />
      <br />
      <sub><strong>Desktop Color &amp; Digital Vibrance:</strong> live RGBA preview, SDR/HDR ICC v2.4 sliders, NVKMS vibrance, and color space/range output controls.</sub>
    </td>
    <td width="50%" valign="middle">
      <strong>All 10 Built-in Views</strong>
      <ul>
        <li><code>overview</code>: live telemetry, driver/ABI summary, and service health</li>
        <li><code>realtime</code>: 2x2 live telemetry Canvas charts (500ms / 1s / 2s polling)</li>
        <li><code>clocks_power</code>: Power Limit, Temp Limit, Core/VRAM offsets, and staged diff</li>
        <li><code>vf_curve</code>: NvAPI V/F point editor and undervolt cap workflow</li>
        <li><code>fan_control</code>: Auto (VBIOS), Manual, and draggable custom curve nodes</li>
        <li><code>resolution</code>: display modes, CVT/EDID validation, Gamescope builder, 15s rollback</li>
        <li><code>desktop_color</code>: ICC v2.4 calibration and NVKMS Digital Vibrance / color output</li>
        <li><code>manage_3d</code>: per-program <code>env_3d</code> variables for <code>nvpanel-run</code></li>
        <li><code>app_profiles</code>: saved profiles CRUD, boot profile, active leases, Steam helper</li>
        <li><code>daemon_logs</code>: unified daemon/KDE ring-buffer console, diagnostics, bootloader guide</li>
      </ul>
    </td>
  </tr>
</table>

## Architecture & Security Model

All cross-process communication uses flat D-Bus contracts (`zbus`, with zero `Option<T>` or dynamic `v` variants on the IPC boundary) across three isolated process boundaries:

```text
+-------------------------------------------------------------------+
|  Unprivileged User Clients (never root)                           |
|  nvpanel-ui (iced 0.13, /proc/self/status root guard)             |
|  nvpanel-cli / nvpanel-run (pure D-Bus CLI & game launcher)       |
+-----------------------+---------------------------+---------------+
                        |                           |
         System D-Bus   |                           |   Session D-Bus
    (org.nvpanel.Daemon)|                           | (org.nvpanel.Kde)
                        v                           v
+---------------------------------------+   +--------------------------------------+
| nvpanel-daemon (root, systemd)        |   | nvpanel-kde (user, systemd --user)   |
| - Polkit fail-closed (3 actions)      |   | - kscreen-doctor (execve, 10s, 15s   |
| - Dedicated HW thread (NVML + NvAPI)  |   |   display rollback)                  |
| - 1s fan loop & 250ms TTL read cache  |   | - Pure-Rust ICC v2.4 + XDG storage   |
| - Watchdog lock & boot.toml recovery  |   | - nvpanel-nvkms (/dev/nvidia-modeset)|
| - login1 resume & NameOwnerChanged    |   | - DRM uevent netlink & login1 resume |
+---------------------------------------+   +--------------------------------------+
```

- **Three process boundaries:** `nvpanel-daemon` runs as `root` under strict `systemd` sandboxing (`NoNewPrivileges=yes`, `ProtectHome=yes`, `ProtectSystem=strict`, `DevicePolicy=closed`); `nvpanel-kde` runs inside the user's graphical session (`systemd --user`); `nvpanel-ui`, `nvpanel-cli`, and `nvpanel-run` never require root and are statically prevented by CI from depending on hardware crates.
- **Fail-closed Polkit authorization:** Every mutable `org.nvpanel.Daemon` method requires authorization under `system/polkit/org.nvpanel.daemon.policy` (`allow_any=no`, `allow_inactive=no`):
  - `org.nvpanel.daemon.apply-profile` (`auth_admin_keep`): live profile tuning, V/F curve writes, and stock reset.
  - `org.nvpanel.daemon.manage-profiles` (`auth_admin_keep`): saving, deleting, and setting boot profiles.
  - `org.nvpanel.daemon.acquire-lease` (`allow_active=yes`): temporary leases restricted strictly to profiles already saved under `/etc/nvpanel/profiles/`, resolved against the caller PID (`GetConnectionUnixProcessID`) with per-owner (`16`) and global (`64`) limits.
- **UI root guard:** `nvpanel-ui` inspects `/proc/self/status` at startup in fail-closed mode and aborts if real or effective UID is `0`, or if the `Uid:` field is missing or unreadable.
- **Anti-bootloop watchdog:** Tuning mutations atomically create `/var/lib/nvpanel/applying.lock` (tracked by a monotonic `ApplyLockCoordinator`). `ExecStopPost=/usr/bin/nvpanel-daemon --reset` checks `SERVICE_RESULT` and preserves the lock on crashes so the next startup archives `applying.lock.crashed` and boots into stock safe mode. Passing `nvpanel.safe=1` on the kernel command line forces safe mode unconditionally.

See [SECURITY.md](SECURITY.md) for the complete threat and hardening overview and vulnerability reporting process.

## Compatibility Matrix

### NVIDIA GPUs & Drivers

| Architecture / Series | Example Models | Driver Stack | Core Features (Clocks/VF, Fan Curve, Telemetry) | Status |
| --- | --- | --- | --- | --- |
| Pascal (GTX 10 Series) | GTX 1060 6GB (GP106, VBIOS `86.06.45.00.02`) | Proprietary `580.196.11` (CachyOS, kernel `6.18.68-1-cachyos-lts`) | Power/Temp Limit, Core/Mem offsets, Fan Curve, Telemetry, NvAPI V/F Read/Write (`2x GPC2CLK`), NVKMS Digital Vibrance & Color Output | **Verified** |
| Maxwell (GTX 900 Series) | GTX 970 / GTX 980 Ti | Proprietary | NVML Telemetry/Power/Fan expected; NvAPI V/F (`2x GPC2CLK`) unverified | Untested - Needs Tester |
| Turing (RTX 20 / GTX 16 Series) | GTX 1660 / RTX 2070 | Proprietary / Open Kernel Module | NVML Telemetry, Power/Temp, Locked Clocks (`arch_supports_locked_clocks`); NvAPI V/F (`1x GPCCLK`) unverified | Untested - Needs Tester |
| Ampere (RTX 30 Series) | RTX 3060 / RTX 3080 | Proprietary / Open Kernel Module | NVML Telemetry, Power/Temp, Locked Clocks; NvAPI V/F (`1x GPCCLK`) and Open Kernel Module NVKMS unverified | Untested - Needs Tester |
| Ada Lovelace (RTX 40 Series) | RTX 4070 / RTX 4090 | Proprietary / Open Kernel Module | NVML Telemetry, Power/Temp, Locked Clocks; NvAPI V/F (`1x GPCCLK`) and Open Kernel Module NVKMS unverified | Untested - Needs Tester |
| Blackwell (RTX 50 Series) | RTX 5070 / RTX 5090 | Open Kernel Module | NVML Telemetry, Power/Temp, Locked Clocks; NvAPI V/F and NVKMS ABI unverified | Untested - Needs Tester |
| Hybrid / PRIME Laptops (Optimus) | Intel/AMD iGPU + NVIDIA dGPU | Proprietary / Open Kernel Module | Multi-GPU DRM connector scanning implemented; runtime D3/RTD3 sleep and dGPU tuning unverified | Untested - Needs Tester |

### Wayland Compositors & Display

| Compositor | Custom Modes / EDID | Rollback Safety | Multi-Monitor | Status |
| --- | --- | --- | --- | --- |
| KDE Plasma 6 (`kwin 6.8.4`) | DisplayID 1.2 EDID override (`nvpanel-daemon`) + `kscreen-doctor` bridge | 15s automatic rollback (`DisplayRollbackManager`) | Per-output modes, ICC v2.4, and NVKMS vibrance | **Verified** |
| Hyprland | Daemon EDID override is DRM-level; no `hyprctl` session backend yet | Not implemented (requires session backend) | Not implemented | Planned - Needs Backend |
| Sway / wlroots | Daemon EDID override is DRM-level; no `wlr-randr` / `zwlr_output_manager_v1` backend yet | Not implemented (requires session backend) | Not implemented | Planned - Needs Backend |
| GNOME / Mutter | Daemon EDID override is DRM-level; no `org.gnome.Mutter.DisplayConfig` backend yet | Not implemented (requires session backend) | Not implemented | Planned - Needs Backend |
| COSMIC | Daemon EDID override is DRM-level; no `cosmic-randr` backend yet | Not implemented (requires session backend) | Not implemented | Planned - Needs Backend |
| Niri | Daemon EDID override is DRM-level; no `niri msg` backend yet | Not implemented (requires session backend) | Not implemented | Planned - Needs Backend |

Tested `nvpanel-rs` on a different GPU, driver branch, or Wayland compositor? Open a [Hardware Compatibility Report](https://github.com/eduualvesss/nvpanel-rs/issues/new?template=hardware_report.yml) or submit a pull request updating this matrix.
Want to contribute code, tests, or a new compositor backend? Start with [CONTRIBUTING.md](CONTRIBUTING.md).

**Important Hardware and Scope Caveats:**

- **V/F Curve Write (`VF_WRITE_VALIDATED = true`):** Empirically validated as `root` on Pascal GP106 (`write_divisor = 2x` for `GPC2CLK`), with byte-exact restoration and atomic rollback. Non-Pascal architectures have not been empirically verified yet.
- **Pascal GDDR5 VRAM Offset Scale:** `GpuProfile.mem_offset_mhz` stores the raw NVML API value (preserving `get == set` symmetry, matching LACT/`nvidia-settings`), where the effective MCLK delta on Pascal/GDDR5 is approximately `0.5x`.
- **Locked Clocks (`nvidia-smi -lgc`):** Not supported by the GTX 1060; undervolting and frequency capping on Pascal use the NvAPI V/F curve path.
- **Strict NVKMS ABI Lock (`580.196.11`):** `nvpanel-nvkms` compares `/proc/driver/nvidia/version` strictly against the compiled header version (`NVKMS_HEADER_VERSION`) and never copies `/proc/driver/nvidia/version` into `AllocDevice::versionString`. If you upgrade your NVIDIA driver, Digital Vibrance and `SetColorOutput` degrade safely without crashing; run the revendor script and rebuild to restore NVKMS support:
  ```bash
  ./scripts/revendor-nvidia-headers.sh <new-driver-version> <path-to-open-gpu-kernel-modules-checkout>
  ```
- **Manage 3D Scope:** Per-program settings (`env_3d`) take real effect at runtime when launched through `nvpanel-run`. The global tab does not modify system-wide environment files.
- **KWin/DRM Custom Mode Limits:** Non-standard stretched modes may be silently rejected by `nvidia-drm` under KWin 6; `nvpanel-kde` detects the mismatch, reverts state, and suggests an exact `gamescope` command.

## Installation (Arch Linux / CachyOS)

### One-Command Native Package Install

The repository includes an automated Arch/CachyOS installer that compiles the workspace, builds a local `.pkg.tar.zst` via `packaging/arch/PKGBUILD.local`, installs it with `pacman -U`, cleans legacy user unit overrides, reloads `udev`/`dbus`/`systemd`, and refreshes KDE Plasma 6 application caches:

```bash
./install.sh
```

To build and generate the `.pkg.tar.zst` package without touching the system or running `sudo`:

```bash
./install.sh --build-only
```

### Build and Runtime Dependencies

Mirrors `packaging/arch/PKGBUILD`:

- **Build (`makedepends`):** Rust stable toolchain (Edition 2021; tested with `rustc 1.100.1`), `cargo`, `clang`, `llvm-libs` (for `bindgen` in `nvpanel-nvkms`), plus `lld` or `mold` (recommended linker configured in `.cargo/config.toml`) and `dbus` + `liblcms2` + `ripgrep` + `desktop-file-utils` when running the full test suite and CI gate.
- **Runtime (`depends`):** `polkit`, `dbus`, `libkscreen`, `nvidia-utils` (`580.196.11` for native NVKMS color features).
- **Optional (`optdepends`):** `kscreen` (KDE Plasma display module), `gamescope` (Wayland stretched scaling for games).
- **Recommended UI Fonts:** `Inter` and `JetBrains Mono` installed on the system (loaded dynamically by `nvpanel-ui` at runtime).

### Running from Source (Development Mode)

Start the user session agent in one terminal:

```bash
cargo run -p nvpanel-kde
```

Launch the desktop UI in another terminal (degrades gracefully if `nvpanel-daemon` is offline):

```bash
cargo run -p nvpanel-ui
```

Optionally launch `nvpanel-ui` directly onto a specific view for testing (`overview`, `realtime`, `clocks`, `vf`, `fan`, `resolution`, `color`, `3d`, `profiles`, `logs`):

```bash
NVPANEL_START_SCREEN=vf cargo run -p nvpanel-ui
```

## CLI & Per-Game Usage (`nvpanel-cli` & `nvpanel-run`)

All examples match the live subcommands in `crates/nvpanel-cli/src/`:

```bash
# GPU telemetry, V/F curve, profiles, leases, and ring-buffer logs
nvpanel-cli status
nvpanel-cli vf-curve
nvpanel-cli profiles list
nvpanel-cli profiles show gaming
nvpanel-cli profiles apply gaming
nvpanel-cli leases
nvpanel-cli logs --daemon
nvpanel-cli logs --kde

# Display modes (supports mode ID or WxH@Hz), rollback, and color control
nvpanel-cli display list
nvpanel-cli display diagnostics
nvpanel-cli display add-mode DP-1 1280x1080@170Hz --timing reduced
nvpanel-cli display apply-mode DP-1 1280x1080@170Hz
nvpanel-cli display confirm <token>
nvpanel-cli display revert
nvpanel-cli display set-vibrance DP-1 512
nvpanel-cli display set-color-output DP-1 rgb full
nvpanel-cli display calibrate DP-1 --target sdr --gamma 1.05
nvpanel-cli display calibrate DP-1 --reset
nvpanel-cli display reapply-color

# Pure read-only offline utilities (no D-Bus required)
nvpanel-cli gamescope 1280 1080 1920 1080 170Hz -- %command%
nvpanel-cli cvt 1920 1080 180 --timing reduced
nvpanel-cli recovery-guide
```

### Steam Launch Options (`nvpanel-run`)

Use `nvpanel-run` to activate a saved profile lease, apply its `env_3d` variables and optional `gamescope` wrapper, and automatically release the lease when the game exits:

```text
nvpanel-run --profile gaming -- %command%
```

## Testing & Quality Gate

Run the automated CI gate locally (the same script executed by `.github/workflows/ci.yml`):

```bash
./scripts/ci-check.sh
```

`scripts/ci-check.sh` runs stages `[0/6]` through `[6/6]`:

- `[0/6]` `cargo fmt --all -- --check`
- `[1/6]` Static `zruntime` invariant check (blocks direct Tokio/process calls inside `#[zbus::interface]` methods and reachable helper modules)
- `[2/6]` Static hygiene scan across `crates/*/src/` (forbids `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, `unreachable!()`, unauthorized `#[allow(...)]`, and unsafe Canvas text/line primitives)
- `[3/6]` Link/dependency isolation check for `nvpanel-ui` and `nvpanel-cli`
- `[4/6]` Static validation of shell scripts, Arch `PKGBUILD`/`PKGBUILD.local`/`nvpanel-rs.install`, NVKMS ABI synchronization, `.desktop`, flat SVG rules, and text hygiene
- `[5/6]` `cargo clippy --workspace --all-targets -- -D warnings`
- `[6/6]` Binary builds, `nm`/`strings` audit guaranteeing zero `test-backend` symbols in non-test `nvpanel-daemon` builds, isolated E2E daemon build (`--features test-backend`), and `cargo test --workspace --no-fail-fast`

The automated test suite comprises **385 passed, 0 failed, 3 ignored** tests across all 7 workspace crates, including the root `nvpanel-e2e` suite (`tests/tests/e2e_01..e2e_09`) using private `dbus-daemon` buses, fake Polkit/`kscreen-doctor` harnesses, real Philips `24M2N3200L` EDID fixtures, and `liblcms2` ICC verification.

### Manual Hardware Smoke Probes (`--ignored`)

Three hardware probes are marked `#[ignore]` so standard CI runs never touch live GPUs:

```bash
# Read-only NVKMS probe (/dev/nvidia-modeset)
cargo test -p nvpanel-nvkms real_hardware_readonly_probe_smoke_test -- --ignored --nocapture

# Read-only NvAPI V/F table probe (libnvidia-api.so.1)
cargo test -p nvpanel-daemon real_hardware_nvapi_vf_readonly_smoke_test -- --ignored --nocapture

# Controlled V/F write + exact restore probe (requires root with nvpanel-daemon stopped)
cargo test -p nvpanel-daemon real_hardware_nvapi_vf_write_safe_smoke_test -- --ignored --nocapture
```

## Emergency Recovery

If an aggressive tuning profile causes instability:

1. **Kernel boot parameter (safe mode):** Add `nvpanel.safe=1` to your bootloader kernel command line (GRUB, systemd-boot, or Limine). `nvpanel-daemon` will skip `/etc/nvpanel/boot.toml` and start in stock safe mode.
2. **Manual hardware reset:** Reset clocks, power/temp limits, fan policy, and clean state directly:
   ```bash
   sudo /usr/bin/nvpanel-daemon --reset
   ```
3. **Offline recovery instructions:** Print full bootloader-specific recovery steps at any time via:
   ```bash
   nvpanel-cli recovery-guide
   ```

## Workspace Layout, Documentation & Licenses

```text
nvpanel-rs/
├── .github/workflows/ci.yml    # GitHub Actions CI running scripts/ci-check.sh
├── crates/
│   ├── nvpanel-core/           # Flat D-Bus contracts, validators, CVT 1.2, V/F math, recovery guide, log buffer
│   ├── nvpanel-nvkms/          # bindgen bindings (MIT 580.196.11 headers) and dual-locked NVKMS ioctl client
│   ├── nvpanel-daemon/         # Privileged daemon: NVML, NvAPI, fan loop, Polkit, watchdog, leases, watchers
│   ├── nvpanel-kde/            # User agent: kscreen-doctor, 15s rollback, EDID, ICC v2.4, NVKMS, watchers
│   ├── nvpanel-ui/             # Unprivileged desktop UI in iced 0.13 (wgpu + tiny-skia, 10 screens)
│   └── nvpanel-cli/            # Pure D-Bus CLI (nvpanel-cli) and game launcher (nvpanel-run)
├── tests/                      # nvpanel-e2e: 9 end-to-end suites + real EDID fixture
├── headers/nvidia-580.196.11/  # Minimal MIT subset from NVIDIA/open-gpu-kernel-modules
├── system/                     # systemd units, D-Bus policy, Polkit policy, udev rules, .desktop, SVG icon
├── packaging/arch/             # PKGBUILD, PKGBUILD.local, and nvpanel-rs.install
├── scripts/                    # Local/remote CI gate (ci-check.sh) and NVKMS header revendor script
├── docs/
│   ├── assets/                 # Real KDE Plasma 6 Wayland UI screenshots
│   ├── reports/                # Historical audit, diagnostic, and certification reports
│   └── alteracoes/             # Chronological increment changelogs
├── install.sh                  # One-command Arch/CachyOS build, package, and service installer
└── SECURITY.md                 # Privilege model, production hardening, and vulnerability reporting
```

### Technical Documentation

- [Contributing Guide](CONTRIBUTING.md)
- [Consolidated Architecture & Threat Model](docs/arquitetura_nvpanel_rs_v2.md)
- [Technical Context & Hardware Validation Log](docs/CONTEXTO_PROJETO.md)
- [Empirical Validation & Local Packaging Runbook](docs/VALIDACAO_EMPIRICA_FASE4.md)
- [Security Policy](SECURITY.md)

### Licenses

- Project source code: MIT ([LICENSE](LICENSE))
- NvAPI structs and IDs adapted from LACT: MIT ([LICENSE-LACT](LICENSE-LACT))
- Vendored NVKMS headers from `NVIDIA/open-gpu-kernel-modules` (`580.196.11`): MIT ([LICENSE-NVIDIA-MIT](LICENSE-NVIDIA-MIT))
