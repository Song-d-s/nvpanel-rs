# Security Policy

## Supported Versions

Security fixes are maintained for the active development line and latest `0.1.x` release:

| Version | Supported |
| ------- | --------- |
| `0.1.x` / `main` | Yes |
| Older snapshots | No |

## Privilege Isolation Architecture

`nvpanel-rs` separates privileged GPU hardware control from the desktop session and graphical interface across three distinct trust boundaries:

- **`nvpanel-daemon` (root, `systemd` system service, `org.nvpanel.Daemon`)**:
  - Owns privileged NVML and NvAPI hardware access on the System D-Bus.
  - Exposes only explicit D-Bus interfaces in `system/dbus/org.nvpanel.Daemon.conf` (no wildcard `send_destination` rules) and runs under `systemd` sandboxing (`NoNewPrivileges=yes`, `ProtectHome=yes`, `ProtectSystem=strict`, `PrivateTmp=yes`, `DevicePolicy=closed` scoped to NVIDIA device nodes).
  - Enforces fail-closed Polkit authorization (`org.freedesktop.PolicyKit1.Authority`) on every mutable D-Bus method across three actions defined in `system/polkit/org.nvpanel.daemon.policy` (each configured with `allow_any=no` and `allow_inactive=no`):
    - `org.nvpanel.daemon.apply-profile` (`auth_admin_keep`): applying tuning profiles, V/F curve updates, or stock resets.
    - `org.nvpanel.daemon.manage-profiles` (`auth_admin_keep`): creating, updating, deleting, or configuring boot profiles.
    - `org.nvpanel.daemon.acquire-lease` (`allow_active=yes`): acquiring or releasing temporary leases restricted strictly to saved profile names stored on disk by the daemon, with sender PID resolution via `GetConnectionUnixProcessID` and bounded lease limits (`16` per owner, `64` global).
- **`nvpanel-kde` (unprivileged user session, `systemd --user`, `org.nvpanel.Kde`)**:
  - Runs in the user's KDE Plasma 6 Wayland session with `NoNewPrivileges=yes` to manage display modes, ICC color calibration, and NVKMS Digital Vibrance.
  - Invokes `kscreen-doctor` directly via `execve` without shell interpolation, enforces a `10s` timeout with `kill_on_drop(true)`, and rejects relative paths, symlinks, or control characters in ICC profile paths.
- **`nvpanel-ui`, `nvpanel-cli`, and `nvpanel-run` (unprivileged user clients)**:
  - Communicate with `nvpanel-daemon` and `nvpanel-kde` exclusively over D-Bus (`zbus`).
  - CI statically verifies that `nvpanel-ui` and `nvpanel-cli` do not link privileged or low-level hardware crates (`nvpanel-daemon`, `nvpanel-kde`, `nvpanel-nvkms`, `nvml-wrapper`, `libloading`, `libc`).
  - `nvpanel-ui` performs a fail-closed root check at startup (`ensure_not_root` / `is_effective_root_status` against `/proc/self/status`) and aborts if the real or effective UID is `0`, or if the `Uid:` entry is missing or unreadable.

## Production Safety and Hardening Controls

- **Compile-time and binary exclusion of `test-backend`**:
  - The fault-injecting test backend (`FaultInjectingBackend` and `NVPANEL_TEST_BACKEND_ACTIVE`) is gated behind the non-default `test-backend` Cargo feature on `nvpanel-daemon`.
  - Both `scripts/ci-check.sh` and Arch packaging checks audit default and release `nvpanel-daemon` binaries using `nm --defined-only` and `strings` to guarantee zero `test-backend` symbols or strings are present in non-test builds.
- **Dual ABI lock in `nvpanel-nvkms`**:
  - Before opening `/dev/nvidia-modeset`, `nvpanel-nvkms` compares the active kernel driver version in `/proc/driver/nvidia/version` strictly against the build-time vendored header version (`NVKMS_HEADER_VERSION`).
  - The ioctl handshake field `NvKmsAllocDeviceRequest::versionString` is populated solely from the compiled constant (`encode_build_version_string`), never copied from `/proc/driver/nvidia/version`.
- **Anti-bootloop watchdog and crash recovery**:
  - Hardware tuning mutations atomically create `/var/lib/nvpanel/applying.lock` (`create_new(true)`) managed by a monotonic-generation `ApplyLockCoordinator` and clear it only after the stabilization window expires.
  - `ExecStopPost=/usr/bin/nvpanel-daemon --reset` inspects `SERVICE_RESULT` and removes `applying.lock` only on clean exits (`success` or explicit manual invocation). Abnormal exits (`signal`, `core-dump`, `oom-kill`, `exit-code`, `timeout`) preserve the lock so the next startup archives it to `/var/lib/nvpanel/applying.lock.crashed` and boots into stock safe mode.
  - Passing `nvpanel.safe=1` on the kernel command line forces safe stock mode unconditionally on boot.
- **Atomic hardware rollback**:
  - Profiles and curve mutations are validated centrally (`GpuProfile::validate`) and rechecked against live VBIOS limits before hardware writes.
  - Partial write failures trigger atomic rollback of power, clock, fan, and V/F curve state; if rollback itself fails (`HwError::RollbackFailed`), the daemon transitions dynamically into safe mode.
- **Private XDG user directories without `/tmp` fallback**:
  - `nvpanel-kde` writes generated ICC v2.4 profiles (`$XDG_DATA_HOME`, `$HOME/.local/share`, or `$XDG_RUNTIME_DIR`) and persisted TOML color state (`$XDG_CONFIG_HOME`, `$HOME/.config`, or `$XDG_RUNTIME_DIR`) atomically into validated absolute private user directories with no `..` traversal components.
  - If no private user directory is available, operations fail closed (`NoPrivateDir`) rather than falling back to shared `/tmp`.

## Reporting a Vulnerability

Please do not report security vulnerabilities through public GitHub issues or pull requests.

Report vulnerabilities privately using GitHub Security Advisories:

https://github.com/eduualvesss/nvpanel-rs/security/advisories/new

### What to Include

- Affected binary, crate, or configuration file and the version or commit SHA.
- Privilege boundary or control impacted (for example, D-Bus/Polkit authorization, `systemd` unit hardening, watchdog recovery, NVKMS ABI check, or ICC/XDG path handling).
- Clear steps to reproduce or a minimal proof of concept.
- Potential impact and any suggested mitigation if known.

### Response Policy

- Initial acknowledgment is targeted within 5 business days.
- Confirmed reports are triaged and remediated privately in coordination with the reporter before public disclosure.
- Once a fix is released, an advisory and credit (if desired by the reporter) will be published.
