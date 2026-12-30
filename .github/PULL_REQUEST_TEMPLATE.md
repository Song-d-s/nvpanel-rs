## Summary

<!-- Describe what this PR changes and why. Link the issue it addresses (e.g. Closes #12). -->

## Verification Checklist

- [ ] `cargo fmt --all -- --check` passed
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passed
- [ ] `cargo test --workspace --no-fail-fast` passed
- [ ] `./scripts/ci-check.sh` passed (`[0/6]` through `[6/6]`)

## Test Scope

- [ ] Mocks / unit / E2E tests only (no live GPU or compositor tested)
- [ ] Verified on real hardware (fill in specs below)

<!-- If verified on real hardware, list GPU model, NVIDIA driver version (Proprietary vs Open), distro/kernel, and Wayland compositor:
- GPU:
- Driver:
- Distro / Kernel:
- Compositor:
-->

## Hardware, Display & Privilege Safety (if applicable)

- [ ] Rollback / fail-safe behavior verified (hardware reset, 15s display rollback, or watchdog lock)
- [ ] No new `.unwrap()`, `.expect()`, `panic!()`, or direct Tokio calls inside `#[zbus::interface]`
- [ ] D-Bus contract changes (if any) use flat types only and update `crates/nvpanel-core/src/dbus_contract.rs`
- [ ] `unsafe` blocks (if any) include a `// SAFETY:` justification
