# Parcial m2: Parse e Formatacao de Strings de Input em `nvpanel-cli` (display e gamescope)

Data: 2026-12-29
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

1. **Parse e validacao de inputs em string no `nvpanel-cli display` (`crates/nvpanel-cli/src/display.rs`)**:
   - Implementado `parse_refresh_input_to_mhz`: aceita mHz exato (`170000`, `170000mHz`), Hz com sufixo (`170Hz`, `169.908Hz`, `143,998Hz`), decimais (`169.908`, `170.0`) e inteiros `1..1000` em Hz (`170` -> `170_000 mHz`), preservando 100% de compatibilidade com inteiros `>= 1000` em mHz.
   - Implementado `parse_mode_spec` (`<W>x<H>@<refresh>`, tolerando sufixos `*`/`!` de `kscreen-doctor -o`) e suporte em `add-mode` tanto na forma tradicional (`<output> <width> <height> <refresh>`) quanto na forma compacta (`<output> 1280x1080@170Hz --timing reduced|full|cvt-rb`), com validacao antecipada via `CustomModeRequest::validate()`.
   - Implementado `normalize_mode_selector` e `resolve_mode_id_from_outputs` para `apply-mode`:
     - Normaliza IDs com prefixo `#` (`#32` -> `32`) e entradas completas do `kscreen-doctor -o` (`32:1280x1080@169.91*` -> `32`).
     - Aceita especificacoes textuais como `1280x1080@170Hz`, resolvendo o `mode.id` contra `ListOutputs` (tolerancia de `<= 1500 mHz` para casar taxa solicitada com a efetiva CVT-RB `169.908 Hz`).
   - Endurecida a validacao no parser para `remove-mode` (suportando `#0`), `confirm` (rejeitando token vazio ou com espacos/controle), `set-vibrance` (`validate_vibrance`) e `validate_output_name` em todos os subcomandos com `<output>`.
   - Extraidos `format_apply_mode_output` e `format_pending_output`, incluindo explicitamente os comandos `nvpanel-cli display confirm <token>` e `nvpanel-cli display revert`.

2. **Parser e formatacao de `nvpanel-cli gamescope` (`crates/nvpanel-cli/src/tools.rs`, `crates/nvpanel-cli/src/main.rs`)**:
   - Movido `run_gamescope` para `tools.rs` (`parse_gamescope_args`, `format_gamescope_command`, `run_gamescope_command`) com suporte a `--help`, `<hz>` com sufixo/decimal (`170Hz`, `169.908`), rejeicao de caracteres de controle e quoting shell seguro para argumentos com espacos apos `--`.

3. **Cobertura de testes unitarios e E2E (`crates/nvpanel-cli/src/display.rs`, `tools.rs`, `tests/tests/e2e_04_kwin_silent_rejection.rs`)**:
   - Novos testes unitarios cobrindo `parse_refresh_input_to_mhz`, `parse_mode_spec`, `normalize_mode_selector`, `resolve_mode_id_from_outputs`, `format_apply_mode_output`, `format_pending_output` e `parse_gamescope_args`/`format_gamescope_command`.
   - Novo teste E2E `cli_display_add_mode_apply_mode_string_rejection_and_revert_e2e` executando o binario real `nvpanel-cli` contra `nvpanel-kde` real + `kscreen-doctor` fake em barramento D-Bus privado: valida `add-mode DP-1 1280x1080@170Hz --timing reduced`, rejeicao silenciosa do modo `32` com sugestao `gamescope` e sem pendencia residual, e `apply-mode DP-1 "#2"` -> `pending` -> `revert` restaurando modo `1`.

## Validacao Executada

- `cargo fmt --all -- --check`: OK
- `bash -n scripts/ci-check.sh`: OK
- `QT_QPA_PLATFORM=offscreen ./scripts/ci-check.sh`: OK (6/6 etapas, 0 warnings no `clippy -D warnings`, todos os testes unitarios e E2E aprovados)
- Revisao local `open-code-review-delegate` (`ocr delegate preview` + `ocr delegate rule`): 3/3 arquivos revisaveis (100%) + arquivo E2E inspecionado, 0 defeitos Critical/High/Medium pendentes.
