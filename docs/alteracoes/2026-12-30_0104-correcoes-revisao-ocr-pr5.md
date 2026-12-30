# Relatorio de Alteracoes: Remediacao Integral dos Achados da Revisao OCR do PR #5

- **Data:** 2026-12-30 01:04
- **Branch:** `fix/mem-oc-reset-wayland-modes` (PR #5)
- **Escopo:** Correcao dos 11 achados (2 Alta, 5 Media, 4 Baixa) identificados na revisao `open-code-review-delegate` do PR #5, cobertura de testes de caminhos de falha, reinstalacao via `./install.sh` e validacao ao vivo nos servicos systemd.

## 1. Correcoes Aplicadas

### 1.1 Severidade Alta
1. **Validacao de limites EDID no startup (`crates/nvpanel-daemon/src/edid_override.rs`):**
   - `reapply_persisted_on_startup()` agora valida cada modo persistido contra o EDID do monitor atualmente conectado via `validate_against_hw_edid`, descartando com `warn!` os modos incompativeis (ex.: apos troca de monitor na mesma porta) e retornando a quantidade de saidas efetivamente aplicadas.
2. **Protecao contra envenenamento do cache de EDID original (`crates/nvpanel-daemon/src/edid_override.rs`):**
   - `load_or_capture_hw_edid()` passou a propagar `reset_edid_override_kernel(paths)?;` em vez de descartar erros com `let _ = ...`, impedindo que um EDID ja sobrescrito seja salvo como snapshot original em `/var/lib/nvpanel/edid-orig/`.

### 1.2 Severidade Media
3. **Selecao de conector DRM em sistemas multi-GPU (`crates/nvpanel-daemon/src/edid_override.rs`, `crates/nvpanel-ui/src/state/edid.rs`):**
   - `find_connector_paths()` coleta todos os candidatos `card<N>-<OUT>` e prioriza conectores `connected` com EDID `>= 128` bytes (desempate deterministico por `card_num`).
   - `read_output_edid_bytes()` continua a iteracao em `/sys/class/drm` quando encontra um arquivo `edid` vazio ou ilegivel em outro card, evitando falha precoce em sistemas iGPU+dGPU.
4. **Eliminacao de mascaramento de Polkit fail-closed no fallback para `nvpanel-kde` (`crates/nvpanel-ui/src/ipc.rs`, `crates/nvpanel-cli/src/display.rs`):**
   - `classify_zbus_error` agora trata `fdo::Error::AccessDenied` e `AuthFailed` antes de qualquer heuristica textual de `ServiceUnknown`, evitando classificar indisponibilidade de `org.freedesktop.PolicyKit1` como falha de transporte do `org.nvpanel.Daemon`.
   - Introduzida `should_fallback_edid_to_kde(&zbus::Error)` tipada na UI e no CLI: nunca permite fallback em `AccessDenied`/`AuthFailed`, permitindo-o apenas quando `org.nvpanel.Daemon`, metodo D-Bus ou `debugfs` estiverem indisponiveis.
5. **Robustez em `reset_output` (`crates/nvpanel-daemon/src/edid_override.rs`):**
   - Quando o conector fisico esta ausente (`ConnectorNotFound`), `reset_output()` agora limpa entradas orfas da saida em `/etc/nvpanel/edid-modes.conf` (retornando `ConnectorNotFound` apenas se tambem nao houver nada persistido).
   - Em caso de falha ao gravar `edid-modes.conf` apos o reset no kernel, registra `error!` explicito sinalizando a divergencia.
6. **Recuperacao unificada no `--reset` e protecao `applying.lock` no startup EDID (`crates/nvpanel-daemon/src/edid_override.rs`, `crates/nvpanel-daemon/src/main.rs`):**
   - Adicionados `has_persisted_modes()` e `reset_all_persisted_kernel_overrides()`.
   - `nvpanel-daemon --reset` (`ExecStopPost`) agora restaura tambem os overrides de kernel das saidas persistidas sem apagar `/etc/nvpanel/edid-modes.conf`.
   - `run_daemon()` adquire `applying.lock` antes de reaplicar modos EDID persistidos no startup (caso o lock de boot ainda nao esteja ativo) e libera imediatamente se nenhuma saida for aplicada ou apos a janela de estabilizacao.
7. **Quantizacao O(1) em `quantize_displayid_pclk_10khz` (`crates/nvpanel-core/src/edid_builder.rs`):**
   - Loops lineares `while pclk_10khz -= 1` substituidos por divisao inteira direta em O(1).

### 1.3 Severidade Baixa e Cobertura de Testes
8. **Decodificacao limitada de strings FFI (`crates/nvpanel-daemon/src/edid_override.rs`):**
   - Substituido `CStr::from_ptr` em `[c_char; 32]` (`prop.name` e `e.name`) pelo helper seguro `c_char_array_to_string(&[c_char])`, estritamente limitado ao tamanho do array.
9. **Log fiel de verificacao pos-reset V/F (`crates/nvpanel-daemon/src/hw/nvml.rs`):**
   - Extraida `verify_vf_reset_with_retry`; `info!("reset_to_stock verificado ...")` so e emitido quando `first_err.is_none()` e o readback V/F confirmou `0` offsets nao-zero.
10. **Log IPC consistente (`crates/nvpanel-daemon/src/dbus_service.rs`):**
    - `add_edid_custom_mode_as` passou a logar `req.timing.as_config_str()` (`native`/`cvt-rb2`/`reduced`/`full`) em vez de `as_kscreen_str()`.
11. **+12 novos testes unitarios de caminhos de falha:**
    - `edid_override.rs`: troca de monitor no startup, erro de reset nao envenenando cache, rollback de kernel quando persistencia falha (diretorio `0555`), limpeza de modo orfao com conector desconectado + `reset_all_persisted_kernel_overrides`, selecao multi-GPU, parse de linhas malformadas / limite de 5 modos, e `c_char_array_to_string` sem terminador NUL.
    - `edid_builder.rs`: `quantize_displayid_pclk_10khz` em O(1) sob limites extremos.
    - `nvml.rs`: `verify_vf_reset_with_retry` (limpo, retry com sucesso, falha persistente e erro de readback).
    - `ipc.rs` e `display.rs`: `classify_zbus_error` e `should_fallback_edid_to_kde` nao mascarando `AccessDenied` nem Polkit fail-closed (`ServiceUnknown` interno).

## 2. Validacao Automatizada e Ao Vivo

- `cargo fmt --all` e `./scripts/ci-check.sh`: **APROVADO** (`[0/6]` a `[6/6]`, `0 warnings` no Clippy, `406 passed; 0 failed; 3 ignored`).
- `./install.sh`: pacote Arch compilado, instalado via `pacman` e servicos `nvpanel-daemon.service` e `nvpanel-kde.service` reiniciados a partir de `/usr/bin/`.
- **Validacao real no `journalctl -u nvpanel-daemon.service`:**
  - `nvpanel-daemon --reset` restaurou GPU para stock (`vf_points=80`), restaurou `edid_override` de `DP-1` para hardware original (`outputs=1`) e removeu `applying.lock`.
  - Startup seguinte aplicou `stable-uv-oc` com estabilizacao termica (`start=48 end=79`), validou e reaplicou os 2 modos EDID em `DP-1` (`1280x1080@179.999 Hz [custom]` e `1024x768@179.993 Hz [custom]`), mantendo `safe_mode_active: false` e monitor em `2:1920x1080@180.00*`.
