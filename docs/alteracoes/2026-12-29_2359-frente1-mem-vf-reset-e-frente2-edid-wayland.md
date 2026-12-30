# Relatorio de Alteracoes: Investigacao e Correcao Autonoma das Frentes 1 e 2

- **Data:** 2026-12-29
- **Branch:** `fix/mem-oc-reset-wayland-modes` (criada sobre `main` `1d0666a`)
- **Ambiente validado:** CachyOS (`linux-cachyos-lts 6.18.68-1`), KDE Plasma 6 Wayland (`kwin 6.8.4`), GTX 1060 6GB (GP106 Pascal, PCI `0000:03:00.0`), driver NVIDIA `580.196.11`, monitor `DP-1` (EDID real AOC `24G30E`, nativo `1920x1080@180Hz`).

## Resumo Executivo

Ambas as frentes foram investigadas, diagnosticadas em hardware real, corrigidas no codigo do `nvpanel-rs`, compiladas e instaladas via `./install.sh`, e validadas empiricamente na GPU e no monitor `DP-1` com rollback automatico.

---

## Frente 1: Overclock de Memoria (`Xid 13`), Curva V/F e `nvpanel-daemon --reset`

### Diagnostico Empirico
1. **Bug real em `nvapi.rs` (`b_voltage_based == 0`):**
   - A inspecao direta dos 255 slots de `ClockClientClkVfPointsInfoV1` / `ControlV1` na GTX 1060 6GB revelou que, alem dos 80 pontos de core (`idx 0..=79`, `type_=0`, `b_voltage_based=1`), a mascara inclui `idx=82` (`MCLK P2`, `4002 MHz`) e `idx=83` (`MCLK P0`, `4204 MHz`) com `type_=0` (`PROG`) e `b_voltage_based=0`.
   - Como `reset_vf_point_offsets()` e `apply_vf_point_offsets()` filtravam apenas `type_ == PROG`, chamar `reset_vf_point_offsets()` zerava `idx=82` e `idx=83` (`+200000 -> 0 kHz`) enquanto `nvmlDeviceGetMemClkVfOffset()` continuava retornando `+400 MHz` (split-brain comprovado empiricamente: `(400, 200000, 200000) -> (400, 0, 0)`).
2. **Bug real em `vf.rs` (`stabilize_vf_flatline_for_temp_drift` em GPU quente):**
   - Reproduzido ao vivo no `journalctl -u nvpanel-daemon.service`: quando a GPU esta quente (>= 55 C), o GPU Boost 3.0 reduz os bins de alta tensao em `12.5..25 MHz`; `stabilize_vf_flatline_for_temp_drift` recortava `idx 45..=79` para `cap_khz=1870000`, deixando `idx=44` em `1883000 kHz` e falhando a aplicacao do perfil de boot com `NonMonotonicVfCurve`.
3. **Auditoria de `nvpanel-daemon --reset`:**
   - Testado sob carga Vulkan ativa (`furmark-vk`, `systemctl stop`) e isoladamente apos `SIGKILL` (`ExecStopPost=/usr/bin/nvpanel-daemon --reset`): em ambos os cenarios, `reset_to_stock()` zerou todos os 80 pontos V/F (`nonzero=0`), `mem_offset=0`, `core_offset=0` e `power_limit=120 W`.
   - O `pclk=1873 MHz` observado anteriormente apos `systemctl stop` sob ~70 W ocorre porque o boost stock da GTX 1060 a ~60..62 C tambem atinge `1873 MHz` (porem em ~1050 mV, que o `nvidia-smi dmon` nao exibe), coincidindo numericamente com o plato de undervolt `1873 MHz @ 894..900 mV`.
   - Ainda assim, `--reset` nao realizava readback de verificacao nem logava o estado pos-reset nem avisava quando NvAPI estava indisponivel.
4. **Varredura empirica Vulkan (`furmark-knot-vk 1920x1080 4X MSAA + artifact-scanner`, `vkmark`, `furmark-vk`):**
   - Memoria isolada com V/F stock (`1031..1044 mV`, `65..76 C`): estavel em `+0` (`4006 MHz`), `+100` (`4050 MHz`), `+200` (`4104 MHz`), `+300` (`4151 MHz`), `+400` (`4201 MHz`), `+600` (`4303 MHz`) e `+800 MHz` (`4404 MHz`) com `0 Xid` e FPS estavel (`34 / 35 / 35`).
   - Plato agressivo `894..900 mV @ 1873 MHz` (`+212.5 MHz` no rail `NVVDD` compartilhado com o controlador de memoria/L2/ROP) combinado com degraus de memoria: `+0..+300 MHz` estavel (`35 / 35 / 36 FPS`, `0 Xid`), mas `+400 MHz` (`4201 MHz`) degradou `min/avg FPS` para `31 / 34` (`83.5 W`), confirmando que a combinacao de undervolt extremo de core (`894..900 mV`) + `mem=+400 MHz` estoura a margem de tensao `NVVDD` sob transicoes de carga Vulkan (`Xid 13, Class 0000c197`).

### Correcoes Aplicadas (Frente 1)
- [nvapi.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/hw/nvapi.rs): extraidos `is_programmable_voltage_vf_point`, `apply_vf_offsets_to_control` e `zero_voltage_based_vf_offsets_in_control` exigindo `b_voltage_based == 1 && type_ == PROG`, impedindo corrupcao/zeramento dos pontos MCLK (`idx=82/83`). Adicionado teste unitario `vf_control_write_and_reset_preserve_non_voltage_based_mclk_points`.
- [vf.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-core/src/vf.rs): corrigido `stabilize_vf_flatline_for_temp_drift` para recortar tambem o prefixo contiguo excedente (`pos < start_pos`) quando ja era monotonico antes do recorte e dentro de `VF_THERMAL_FLATLINE_DRIFT_MAX_KHZ`, preservando a rejeicao de curvas quebradas (`5a`). Adicionado teste `stabilize_vf_flatline_trims_warm_prefix_boundary_above_cap`.
- [nvml.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/hw/nvml.rs): `reset_to_stock()` agora avisa explicitamente se NvAPI estiver ausente, executa readback pos-reset com retry se restarem offsets nao-zero e registra log estruturado `reset_to_stock verificado (power/core/mem/fan/VF em stock)`.
- Perfil estavel validado em `/etc/nvpanel/profiles/stable-uv-oc.toml` e `/etc/nvpanel/boot.toml`: `1860 MHz @ ~931..950 mV` + `mem=+300 MHz` (`4151 MHz`) + `140 W` + curva de fan (`0 Xid` em 20s+ de `furmark-knot-vk`).

---

## Frente 2: Resolucoes Customizadas (Tela Esticada) no Desktop KDE Plasma 6 Wayland

### Diagnostico Empirico
1. Modos criados apenas em userspace via `kscreen-doctor addCustomMode` sao rejeitados no `atomic_check` pelo driver `nvidia-drm 580.196.11` / KWin `6.8.4` (`applying config failed! The driver rejected the output configuration` e `GL_FRAMEBUFFER_INCOMPLETE_ATTACHMENT`).
2. O EDID real do monitor em `DP-1` (`AOC 24G30E`, 256 bytes) declara `Display Range Limits` degenerado (`223-223 kHz H`, `48-180 Hz V`, `400 MHz` max dotclock).
3. Modos presentes no EDID do conector DRM (incluindo resolucoes nao-16:9 como `1024x768`) sao aceitos nativamente pelo `nvidia-drm` e pelo KWin Wayland.
4. Validado empiricamente que anexar um bloco `DisplayID 1.2` (`0x70`, Type I Detailed Timings de 20 bytes) com normalizacao de `minH == maxH` -> `30..maxH` via `/sys/kernel/debug/dri/<N>/<OUT>/edid_override` + `status=detect` + `uevent=change` expoe imediatamente os modos customizados no kernel DRM e no KWin Wayland sem reiniciar a sessao; `reset` (exatamente 5 bytes sem quebra de linha) restaura o EDID original de hardware (256 bytes).

### Correcoes Aplicadas (Frente 2)
- [edid_builder.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-core/src/edid_builder.rs), [cvt.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-core/src/cvt.rs), [lib.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-core/src/lib.rs): construtor puro (zero `unsafe`, zero I/O) de extensao `DisplayID 1.2` com ate 5 modos por saida, pixel clock em passos de 10 kHz limitado a `<= max_v_hz`, normalizacao de Range Limits `0xFD` degenerado e calculo exato de checksums EDID/DisplayID.
- [dbus_contract.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-core/src/dbus_contract.rs): contrato canonico `org.nvpanel.Daemon` expandido para `21` metodos planos (`9` leitura, `12` mutaveis com Polkit fail-closed) com `ListEdidCustomModes`, `AddEdidCustomMode`, `RemoveEdidCustomMode` e `ResetEdidOverride` sob nova acao `org.nvpanel.daemon.manage-display`.
- [edid_override.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/edid_override.rs), [dbus_service.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/dbus_service.rs), [main.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/main.rs), [polkit.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-daemon/src/polkit.rs): gerenciador privilegiado com validacao contra limites EDID de hardware, snapshot do EDID original em `/var/lib/nvpanel/edid-orig/`, persistencia atomica em `/etc/nvpanel/edid-modes.conf`, reaplicacao no startup (quando `!safe_mode_active`) e protecao Polkit fail-closed.
- [org.nvpanel.daemon.policy](file:///home/eduardo/Desktop/nvpanel-rs/system/polkit/org.nvpanel.daemon.policy) e [nvpanel-daemon.service](file:///home/eduardo/Desktop/nvpanel-rs/system/systemd/nvpanel-daemon.service): adicionada acao Polkit `org.nvpanel.daemon.manage-display` (`auth_admin_keep`, fail-closed) e `ReadWritePaths=/etc/nvpanel /var/lib/nvpanel -/sys/kernel/debug/dri -/sys/class/drm`.
- [dbus_service.rs (nvpanel-kde)](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-kde/src/dbus_service.rs): enriquecimento de `[custom]` em `ListOutputs` a partir de `/etc/nvpanel/edid-modes.conf` e retry automatico unico (400 ms via `spawn_blocking`) em `ApplyMode` para absorver erro transitorio de framebuffer do KWin logo apos uevent DRM.
- [display.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-cli/src/display.rs), [proxy.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-cli/src/proxy.rs), [main.rs (nvpanel-cli)](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-cli/src/main.rs), [ipc.rs (nvpanel-ui)](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-ui/src/ipc.rs), [resolution.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-ui/src/views/resolution.rs): integracao transparente no CLI e na UI (com fallback seguro para `nvpanel-kde`) e novo subcomando `nvpanel-cli display reset-edid <output>`.
- [lib.rs (tests)](file:///home/eduardo/Desktop/nvpanel-rs/tests/src/lib.rs), [e2e_02_polkit_fail_closed.rs](file:///home/eduardo/Desktop/nvpanel-rs/tests/tests/e2e_02_polkit_fail_closed.rs), [ipc_e2e.rs](file:///home/eduardo/Desktop/nvpanel-rs/crates/nvpanel-ui/tests/ipc_e2e.rs): atualizacao dos contratos E2E (12 metodos mutaveis verificados em Polkit fail-closed e paridade 21/21 na UI).

### Validacao E2E em Hardware Real (`DP-1`)
Executada apos `./install.sh` usando `org.nvpanel.Daemon` (systemd), `nvpanel-kde.service` e `nvpanel-cli` com rollback automatico:
1. `1024x768@180Hz` -> aplicado nativamente (`25:1024x768@179.99*`, `Geometry: 0,0 1024x768`, `crtc-pos=1024x768+0+0`), revertido com sucesso.
2. `1280x1080@144Hz` -> aplicado nativamente (`14:1280x1080@144.00*`, `Geometry: 0,0 1280x1080`, `crtc-pos=1280x1080+0+0`), revertido com sucesso.
3. `1280x1080@165Hz` -> aplicado nativamente (`13:1280x1080@165.00*`, `Geometry: 0,0 1280x1080`, `crtc-pos=1280x1080+0+0`), revertido com sucesso.
4. `1280x1080@180Hz` -> aplicado nativamente (`12:1280x1080@180.00*`, `Geometry: 0,0 1280x1080`, `crtc-pos=1280x1080+0+0`), revertido com sucesso.
5. `RemoveEdidCustomMode`, `ResetEdidOverride` (`384 -> 256 bytes`) e reaplicacao automatica no `systemctl restart nvpanel-daemon.service` (`count=4`, `384 bytes`) validados.
6. Monitor restaurado em `2:1920x1080@180.00*` (`Geometry: 0,0 1920x1080`).
