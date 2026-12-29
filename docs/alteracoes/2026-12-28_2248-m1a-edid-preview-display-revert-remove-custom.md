# Parcial m1.A: Preview EDID Completo, Limpeza de Staged em Falha de ApplyMode e Remocao de Modos Customizados

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

1. **Validacao completa de limites EDID na UI (`crates/nvpanel-ui/src/state/edid.rs`, `views/resolution.rs`, `app/update_display.rs`)**:
   - Adicionado `min_h_khz` em `EdidLimitsUi` com parse do byte `desc[7]` e bit de offset `0x04` do descritor `0xFD`, ignorando descritores totalmente zerados.
   - Implementado `evaluate_custom_mode_edid` alinhado a `nvpanel-kde::edid::validate_custom_mode_against_edid`, validando `min_v_hz`, `max_v_hz`, `min_h_khz` (quando `min_h_khz < max_h_khz`, preservando monitores com faixa H degenerada), `max_h_khz` e `max_pclk_mhz`, sem falsos positivos para limites zerados e sugerindo a maior taxa compativel em CVT-RB quando limites superiores sao excedidos.
   - `build_cvt_edid_preview` agora usa `evaluate_custom_mode_edid`, desabilita o botao `Adicionar no KWin` quando o modo esta fora dos limites EDID e exibe nota honesta de Wayland/Gamescope quando a resolucao customizada difere da nativa.
   - `Message::AddCustomMode` revalida contra `selected_edid_limits` antes de disparar IPC.

2. **Limpeza do estado pendente quando `ApplyMode` falha ou modo customizado e removido (`crates/nvpanel-ui/src/app/apply.rs`, `app/sync.rs`)**:
   - Adicionado `display_failed` em `BatchApplyProgress` (marcado exclusivamente quando `ipc::apply_mode` falha).
   - Quando `ApplyMode` falha (ex.: KWin/nvidia-drm rejeita modo customizado), `staged.display` e revertido para `applied.display` (desde que o usuario nao tenha selecionado outro modo enquanto o IPC estava em voo), limpando `ChangeDomain::Display` de `failed_domains` e mantendo o erro/toast visivel.
   - Em `handle_kde_snapshot_loaded`, se `staged.display.selected_mode_id` deixou de existir em `out.modes`, `staged.display` volta para `applied.display`; alem disso, `Message::CustomModeRemoved(Ok(()))` limpa `staged.display` imediatamente quando apontava para um modo customizado (evitando deslocamento de ID no KWin apos remocao).

3. **Botao de remocao de modos customizados na UI (`crates/nvpanel-ui/src/views/resolution.rs`)**:
   - Adicionado `custom_mode_indices` mapeando modos marcados como `is_custom` (ordenados numericamente por `mode.id`) para o indice 0-based esperado por `kscreen-doctor removeCustomMode.<idx>`.
   - Adicionado botao `Remover` em cada modo `[custom]` (desabilitado enquanto `busy_action` estiver ativo ou se o modo for o atual).

## Validacao Executada

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `QT_QPA_PLATFORM=offscreen cargo test --workspace`
- Revisao local via `open-code-review-delegate` (`ocr delegate preview` + `ocr delegate rule`)
