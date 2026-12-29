# Fechamento P1: Comando Gamescope Dinamico em `views/resolution.rs` e Atualizacao de Contexto

Data: 2026-12-29
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

1. **Comando Gamescope da tela Mudar Resolucao (`crates/nvpanel-ui/src/views/resolution.rs`)**:
   - Extraido helper puro `build_resolution_gamescope_command`.
   - Substituido o hardcode `1920x1080` de `output_width`/`output_height` pela resolucao nativa/preferida real da saida (`preferred_res`, mantendo fallback `1920x1080` quando indisponivel).
   - Quando o formulario de resolucao customizada (`custom_mode_form.expanded`) esta aberto com inputs validos, o comando Gamescope exibido ao lado passa a refletir imediatamente os valores digitados (ex.: `1280x1080 @ 170 Hz`), mantendo o comportamento anterior sobre o modo selecionado na lista quando fechado.
   - Adicionado teste unitario `resolution_gamescope_command_uses_native_output_and_reflects_expanded_custom_inputs`.

2. **Memoria tecnica atualizada (`docs/CONTEXTO_PROJETO.md`)**:
   - Registrado o fechamento da auditoria P1 da branch `fix/audit-p1-security-ui-canvas` (PR #3): `BUG-01`, `BUG-04`, `SUSP-01`, validacao de parent symlink, `m1.A`, `m1.B` e `m2`.

## Validacao Executada

- `cargo fmt --all -- --check`: OK
- `bash -n scripts/ci-check.sh`: OK
- `QT_QPA_PLATFORM=offscreen ./scripts/ci-check.sh`: OK (6/6 etapas)
- Revisao local `open-code-review-delegate` (`ocr delegate preview` + `ocr delegate rule`): 1/1 arquivo revisavel (100%), 0 defeitos Critical/High/Medium.
