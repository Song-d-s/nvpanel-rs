# Relatorio de Alteracoes: Timings Genericos DisplayID 1.2 (CVT-RB v2 + Native-Matched Blanking + Aspecto) e Capacidades Dinamicas de Scaling

- **Data**: 2026-12-30 00:39
- **Branch**: `fix/mem-oc-reset-wayland-modes`
- **Principio arquitetural**: ZERO hardcode para modelos de monitor, GPU, conectores ou resolucoes fixas. Todo timing, aspecto, limite EDID e capacidade KMS e derivado dinamicamente em runtime a partir do EDID real e das propriedades DRM/KMS do conector ativo.

## 1. Resumo das Alteracoes

### 1.1 `nvpanel-core` (`lib.rs`, `cvt.rs`, `edid_builder.rs`, `dbus_contract.rs`)
- **Padroes de timing (`TimingStandard`)**:
  - Estendido de forma retrocompativel na fronteira wire `u8`: `Reduced = 0` (CVT-RB v1), `Full = 1` (CVT Full), `ReducedV2 = 2` (CVT-RB v2) e `NativeMatched = 3` (Native-Matched Blanking com fallback CVT-RB v2).
  - Adicionados `TimingStandard::as_config_str()` (`"reduced"`, `"full"`, `"cvt-rb2"`, `"native"`) e `TimingStandard::from_config_str()`.
- **CVT-RB v2 (`cvt.rs`)**:
  - Implementada formula VESA CVT 1.2 RB v2 (`Hblank = 80`, `Hfp = 8`, `Hsync = 32`, `Vsync = 8`, `Vbp = 6`, `Vblank` minimo de `460 us`, precisao de pixel clock em passos de `1 kHz` na formula CVT e quantizacao em `10 kHz` no descritor DisplayID 1.2).
- **Bits de aspecto no DisplayID 1.2 Type I (`edid_builder.rs`)**:
  - Corrigido o byte 3 (bits `3..0`) do descritor Type I de 20 bytes para mapear razoes exatas (`1:1` = `0x00`, `5:4` = `0x01`, `4:3` = `0x02`, `15:9` = `0x03`, `16:9` = `0x04`, `16:10` = `0x05`, `64:27` = `0x06`, `256:135` = `0x07`) e usar `0x08` (`aspect undefined` segundo VESA DisplayID 1.2/1.3 e validado diretamente no `edid-decode`) para proporcoes customizadas como `1280x1080`.
- **Native-Matched Blanking e analise dinamica de EDID (`edid_builder.rs`)**:
  - Implementados `parse_edid_detailed_timings` (DTDs de 18 bytes do Block 0 e extensao CTA-861), `analyze_edid_capabilities` (resolucao nativa, maior refresh/H-freq/pixel clock nativo e maior refresh declarado pelo fabricante em modos nao-nativos via Established Timings I/II, Standard Timings, DTDs nao-nativos e CTA-861 VDB), `compute_native_matched_timing_params`, `compute_displayid_timing_params_for_edid` e `compute_edid_aware_timing_preview`.
  - Quando `Hactive <= native_Hactive` e `Vactive <= native_Vactive`, deriva `Hblank`, `Vblank`, porches e polaridades diretamente dos DTDs nativos do monitor sem exceder a frequencia horizontal nem o pixel clock do envelope nativo.
- **Contrato D-Bus plano (`lib.rs`, `dbus_contract.rs`)**:
  - Adicionada struct plana `DisplayScalingCapabilities` (sem `Option<T>`, sem variants `v`) e o metodo somente leitura `GetDisplayScalingCapabilities(String) -> DisplayScalingCapabilities` em `org.nvpanel.Daemon` (agora `22` metodos no total: `10` de leitura e `12` mutaveis).

### 1.2 `nvpanel-daemon` (`edid_override.rs`, `dbus_service.rs`, `system/systemd/nvpanel-daemon.service`)
- **Deteccao dinamica de scaling KMS (`edid_override.rs`)**:
  - Implementada sonda somente leitura via `libdrm.so.2` (`drmModeGetResources`, `drmModeGetConnectorCurrent`, `drmModeGetProperty`) para detectar se o conector DRM expoe a propriedade KMS `"scaling mode"` (GPU Scaling via KMS) e listar seus modos enum, ou se opera em Display Scaling puro.
  - Exposto `EdidOverrideManager::get_scaling_capabilities(&self, output_name)` combinando a sonda KMS com `analyze_edid_capabilities` sobre o EDID de hardware original do conector.
  - `validate_against_hw_edid` atualizado para validar usando `compute_edid_aware_timing_preview(Some(hw_edid), ...)` e persistencia em `/etc/nvpanel/edid-modes.conf` atualizada para salvar todos os 4 padroes de timing.
- **D-Bus e systemd**:
  - Registrado `GetDisplayScalingCapabilities` em `dbus_service.rs` (somente leitura, executado via `self.runtime.spawn_blocking`).
  - Adicionado `DeviceAllow=char-drm r` em `system/systemd/nvpanel-daemon.service` para consulta somente leitura de `/dev/dri/card*`.

### 1.3 `nvpanel-kde`, `nvpanel-cli`, `nvpanel-ui` e `tests/`
- **`nvpanel-kde` (`edid.rs`)**: atualizado `timing_label` para as 4 variantes de `TimingStandard`.
- **`nvpanel-cli` (`proxy.rs`, `display.rs`, `tools.rs`, `main.rs`, `tests/cli_subprocess.rs`)**:
  - `display add-mode` agora usa `native` (`NativeMatched`) por padrao e aceita `--timing native|cvt-rb2|reduced|full`.
  - `cvt` agora usa `cvt-rb2` por padrao e aceita `--timing native|cvt-rb2|reduced|full`.
  - `display list` e `display diagnostics` consultam `GetDisplayScalingCapabilities` e exibem o modo de scaling detectado (GPU Scaling KMS vs Display Scaling), envelope nativo do EDID, maior refresh nao-nativo declarado e orientacao honesta de rollback de 15s / Gamescope.
- **`nvpanel-ui` (`state/forms.rs`, `state/edid.rs`, `ipc.rs`, `app/mod.rs`, `app/sync.rs`, `app/update_display.rs`, `views/resolution.rs`, `tests/ipc_e2e.rs`)**:
  - `TimingChoice` ampliado com `Native-Matched (EDID)` (padrao), `CVT-RB v2 (DisplayID)`, `CVT-RB v1 (Reduzido)` e `CVT Padrao (Full Blanking)`.
  - Preview de timing na aba `Mudar Resolucao` atualizado para `compute_edid_aware_timing_preview`, exibindo H-freq, pixel clock e totais reais calculados contra o EDID do conector.
  - Card de capacidades de scaling dinamico na aba `Mudar Resolucao` refletindo GPU Scaling (KMS) ou Display Scaling com envelope nativo/nao-nativo detectado, aviso de rollback obrigatorio de 15s e comando Gamescope de fallback.
  - Paridade estatica D-Bus em `ipc_e2e.rs` atualizada para `22` metodos em `org.nvpanel.Daemon` e proxy E2E atualizado em `tests/src/lib.rs`.

## 2. Validacao Automatizada e Empirica

### 2.1 Suite CI e Instalacao
- `cargo fmt --all` e `./scripts/ci-check.sh`: **APROVADO** (`[0/6]` a `[6/6]`, zero warnings no `cargo clippy --workspace --all-targets -- -D warnings`, `69` testes em `nvpanel-core`, `89` em `nvpanel-daemon`, `16 + 3` em `nvpanel-cli`, `95 + 4` em `nvpanel-ui`, alem de `nvpanel-kde`, `nvpanel-nvkms` e `nvpanel-e2e`).
- `./install.sh`: pacote Arch compilado, instalado via `pacman` e servicos `nvpanel-daemon.service` e `nvpanel-kde.service` reiniciados com sucesso.

### 2.2 Diagnostico Dinamico de Scaling em Runtime (`nvpanel-cli display diagnostics`)
```text
=== Capacidades de Scaling (DP-1) ===
Scaling KMS:      Display Scaling apenas (propriedade KMS 'scaling mode' ausente no conector)
EDID Nativo:      1920x1080 @ max 179.998 Hz (H max 200.158 kHz, PClk max 404.32 MHz)
EDID Nao-Nativo:  maior refresh declarado pelo fabricante = 75.029 Hz
Native-Matched:   disponivel (blanking derivado dos DTDs nativos)
Orientacao:       modos EDID dependem do scaler fisico do monitor (rollback automatico 15s); para GPU Scaling independente do monitor, use `nvpanel-cli gamescope`.
```

### 2.3 Validacao `edid-decode` dos Novos DTDs DisplayID 1.2 (Zero Erros/Avisos nos DTDs)
Modos recriados com `Native-Matched` em `/etc/nvpanel/edid-modes.conf`:
- `DP-1 1280 1080 180000 native` -> `12 : 1280x1080@179.999 Hz [custom]`
- `DP-1 1024 768 180000 native` -> `23 : 1024x768@179.993 Hz [custom]`

Saida real de `edid-decode /sys/class/drm/card1-DP-1/edid` (comparando o DTD nativo 180 Hz com o Block 2 gerado):
```text
    DTD 4:  1920x1080  179.998575 Hz  16:9    200.158 kHz    404.320000 MHz (599 mm x 336 mm)
                 Hfront   48 Hsync  32 Hback   20 Hpol P
                 Vfront    3 Vsync   5 Vback   24 Vpol N

Block 2, DisplayID Extension Block:
  Version: 1.2
  Extension Count: 0
  Display Product Type: Extension Section
  Video Timing Modes Type 1 - Detailed Timings Data Block:
    DTD:  1280x1080  179.999479 Hz   0:0    200.159 kHz    276.220000 MHz (aspect undefined, no 3D stereo)
               Hfront   48 Hsync  32 Hback   20 Hpol P
               Vfront    3 Vsync   5 Vback   24 Vpol N
    DTD:  1024x768   179.993327 Hz   4:3    143.995 kHz    161.850000 MHz (aspect 4:3, no 3D stereo)
               Hfront   48 Hsync  32 Hback   20 Hpol P
               Vfront    3 Vsync   5 Vback   24 Vpol N
  Checksum: 0xda
Checksum: 0x90  Unused space in Extension Block: 78 bytes
```

### 2.4 Estado Final do Sistema
- **Monitor `DP-1`**: mantido em `2:1920x1080@180.00*` (`Geometry: 0,0 1920x1080`), com os modos `12` (`1280x1080@180.00`) e `23` (`1024x768@179.99`) prontos para teste visual de 10 segundos na tela fisica (rollback automatico de 15s ativo ao aplicar via `nvpanel-cli display apply-mode` ou `nvpanel-ui`).
- **GPU**: perfil `stable-uv-oc` ativo (`46 C`, `140 W`, `mem=+300 MHz`), zero processos de estresse ativos.
