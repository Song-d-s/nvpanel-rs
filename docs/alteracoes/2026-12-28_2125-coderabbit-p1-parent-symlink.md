# Correcao CodeRabbit (PR #3, Parcial 1): Validacao do Diretorio Pai contra Symlinks

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

- **`crates/nvpanel-ui/src/app/update_profiles.rs`**:
  - Movida a verificacao de `dir.parent()` via `fs::symlink_metadata(parent)` para antes do `match fs::symlink_metadata(dir)` em `ensure_private_diagnostics_dir`.
  - Agora recusa qualquer symlink ou nao-diretorio no diretorio pai (`nvpanel`) em todas as chamadas (inclusive quando `diagnostics` ja existe sob um symlink `nvpanel`), e propaga qualquer erro diferente de `NotFound`.
  - Removida a verificacao duplicada que existia apenas dentro do ramo `NotFound`.
  - Preservada a aceitacao de ancestrais legitimos acima do pai imediato (como `XDG_DATA_HOME` symlinkado).
  - Adicionados 2 testes unitarios:
    - `ensure_private_diagnostics_dir_rejects_symlink_parent_even_when_diagnostics_exists`
    - `export_diagnostics_accepts_legitimate_symlinked_xdg_data_home`

## Validacao Executada

- `cargo fmt --all -- --check`: OK
- `cargo clippy --workspace --all-targets -- -D warnings`: OK (0 warnings)
- `cargo clippy -p nvpanel-daemon --all-targets --features test-backend -- -D warnings`: OK (0 warnings)
- `env QT_QPA_PLATFORM=offscreen ./scripts/ci-check.sh`: OK (6/6 etapas, `367 passed; 0 failed; 3 ignored`)
