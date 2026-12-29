# Parcial m1.B: Canvas Vetorial Puro e Paridade Visual entre wgpu e tiny-skia

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

1. **Migracao completa dos widgets Canvas para vetor puro + rotulos nativos (`crates/nvpanel-ui/src/widgets/`)**:
   - Removidos todos os `.fill_text(` e `.draw_with(` dos widgets Canvas (`realtime_chart.rs`, `vf_chart.rs`, `fan_chart.rs`, `monitor_diagram.rs`), movendo eixos X/Y, estados vazios (`stack!`), pilulas de nos da ventoinha e diagrama de monitores para widgets `text(...)`/`container`/`button` nativos do `iced`.
   - Adicionados helpers em `crates/nvpanel-ui/src/widgets/mod.rs`:
     - `canvas_frame_size_for_bounds(bounds)`: contorna os bugs de clip/damage do `iced_tiny_skia 0.13.0` (`group.clip_bounds()` sem `transformation` em `Renderer::draw` e `Layer::damage`), garantindo renderizacao integral no `tiny-skia` sem regressao no `wgpu`.
     - `draw_h_line`, `draw_v_line`, `draw_dashed_h_line`, `draw_dashed_v_line`, `stroke_polyline_safe` e `stroke_dashed_polyline_safe`: evitam culling de `Primitive::Stroke` com largura/altura zero no `iced_tiny_skia 0.13.0` e filtram coordenadas nao finitas.
     - `compact_plot_rect`, `y_axis_labels` e `x_axis_labels` com sanitizacao contra `NaN`/`Inf`.
   - Aplicado `canvas_frame_size_for_bounds` tambem em `ColorPreviewCanvas` (`color_preview.rs`) e `LogoCanvas` (`widgets/mod.rs`).

2. **Integracao nas telas e suporte opcional a `NVPANEL_START_SCREEN` (`crates/nvpanel-ui/src/views/`, `app/mod.rs`, `app/update.rs`)**:
   - Atualizadas `views/realtime.rs`, `views/vf_curve.rs` e `views/fan_control.rs` para usar `view_realtime_chart`, `view_vf_curve_chart` e `view_fan_curve_chart`, alem de `.clamp(2, 8)` no slider de histerese em `fan_control.rs`.
   - Invalidadas as caches de graficos em `Message::SelectScreen` (`app/update.rs`) ao abrir telas com widgets Canvas.
   - Adicionado suporte leve e opcional a variavel de ambiente `NVPANEL_START_SCREEN` (`realtime`, `vf`, `fan`, `resolution`, `color`, etc.) via `parse_start_screen` em `app/mod.rs` com testes unitarios (sem alterar o comportamento padrao `Screen::Overview` quando ausente).

3. **Guarda estatica de CI (`scripts/ci-check.sh`)**:
   - Adicionadas verificacoes na etapa `[2/6]` bloqueando `.fill_text(`, `.draw_with(` e `Path::line(` em `crates/nvpanel-ui/src/widgets/` fora de `#[cfg(test)]`.

## Validacao Executada

- **Inspecao visual por screenshot (`spectacle`) nos 2 backends (`wgpu`/Vulkan e `ICED_BACKEND=tiny-skia`)**:
  - Telas verificadas lado a lado: `realtime`, `vf`, `fan`, `resolution` e `color` (alem de `overview`, `clocks`, `3d`, `profiles`, `logs` em `tiny-skia`).
  - Resultado: 100% integras, sem cortes, sem graficos vazios/borrados e sem panic (`Exit code != 101`) em ambos os backends.
- **Gate automatizado**:
  - `bash -n scripts/ci-check.sh`: OK
  - `QT_QPA_PLATFORM=offscreen ./scripts/ci-check.sh`: OK (6/6 etapas: `fmt`, lint `zruntime`, higiene estatica, isolamento, packaging/SVG, `clippy -D warnings` e testes do workspace).
- **Revisao local (`open-code-review-delegate`)**:
  - `ocr delegate preview --format json` + `ocr delegate rule --format json`: 12/12 arquivos revisados (100%), 0 defeitos Critical/High/Medium.
