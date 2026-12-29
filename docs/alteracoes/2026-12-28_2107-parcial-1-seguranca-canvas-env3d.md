# Parcial 1: Seguranca, Crash `tiny-skia` e Hardening de `env_3d`

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (base `main` `0a40b51`)

## Resumo das Alteracoes

1. **BUG-01 (`crates/nvpanel-ui/src/app/update_profiles.rs`)**:
   - Removida a exportacao de diagnosticos em `/tmp/nvpanel-diagnostics-<ts>.txt`.
   - Implementada resolucao de diretorio privado do usuario em `resolve_diagnostics_dir_from_env` (`$XDG_DATA_HOME/nvpanel/diagnostics` -> `$HOME/.local/share/nvpanel/diagnostics` -> `$XDG_RUNTIME_DIR/nvpanel/diagnostics`), rejeitando caminhos relativos ou com `..` e sem fallback para `/tmp`.
   - Criacao e validacao do diretorio privado em `ensure_private_diagnostics_dir` com recusa de symlinks (no diretorio e no pai imediato) e permissao `0o700`.
   - Gravacao exclusiva em `write_diagnostics_file_exclusive` com `OpenOptions::new().write(true).create_new(true).mode(0o600)` + `fchmod` (`0o600`) e nome unico `nvpanel-diagnostics-<ts>-<pid>-<seq>.txt`, imune a symlink attack e sobrescrita.
   - Adicionados 3 testes unitarios cobrindo precedencia XDG sem fallback `/tmp`, permissoes `0700`/`0600` com nomes unicos, e recusa de arquivo existente, symlink ativo, symlink quebrado e diretorio symlink.

2. **BUG-04 (`crates/nvpanel-ui/src/widgets/mod.rs`, `fan_chart.rs`, `vf_chart.rs`, `monitor_diagram.rs` e `scripts/ci-check.sh`)**:
   - Adicionados helpers `clamp_finite_text_pos` e `estimate_mono_text_width` em `widgets/mod.rs` e endurecida a verificacao de finitude em `inner_plot_rect`.
   - Migrados todos os `frame.fill_text` de `fan_chart.rs`, `vf_chart.rs` e `monitor_diagram.rs` para `Horizontal::Left` e `Vertical::Top` com coordenadas locais finitas e limitadas aos bounds do Canvas, eliminando o crash de `NaN` em `smallsort.rs` sob `ICED_BACKEND=tiny-skia`.
   - Adicionado teste unitario em `widgets/mod.rs` cobrindo entradas `NaN`/`Inf` e bounds degenerados.
   - Adicionada verificacao estatica em `scripts/ci-check.sh` (etapa `[2/6]`) que falha caso `Horizontal::Center`, `Horizontal::Right`, `Vertical::Center` ou `Vertical::Bottom` reaparecam em `crates/nvpanel-ui/src/widgets/`.

3. **SUSP-01 (`crates/nvpanel-core/src/lib.rs`)**:
   - Endurecida `validate_env_3d` com bloqueio case-insensitive para chaves/prefixos perigosos de loader/shell/runtime (`LD_*`, `DYLD_*`, `BASH_FUNC_*`, `PYTHON*`, `PERL*`, `RUBY*`, `PATH`, `IFS`, `BASH_ENV`, `ENV`, `CDPATH`, `GLOBIGNORE`, `GCONV_PATH`, `HOSTALIASES`, `LOCPATH`, `NLSPATH`, `NODE_OPTIONS`, `JAVA_TOOL_OPTIONS`).
   - Preservada compatibilidade com variaveis graficas legitimas (`__GL_*`, `DXVK_*`, `VKD3D_*`, `VK_*`, `MESA_*`, `PROTON_*`, `NV_*`, `MANGOHUD*` e todas as `KNOWN_ENV_3D_KEYS`).
   - Adicionados 2 testes unitarios cobrindo bloqueio case-insensitive e permissao de variaveis graficas.

## Validacao Executada

- `cargo fmt --all -- --check`: OK
- `cargo clippy --workspace --all-targets -- -D warnings`: OK (0 warnings)
- `cargo clippy -p nvpanel-daemon --all-targets --features test-backend -- -D warnings`: OK (0 warnings)
- `env QT_QPA_PLATFORM=offscreen ./scripts/ci-check.sh`: OK (6/6 etapas, `365 passed; 0 failed; 3 ignored`)
