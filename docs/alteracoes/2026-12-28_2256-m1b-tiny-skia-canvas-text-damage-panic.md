# Parcial m1.B: Correcao de Panic em `iced_graphics::damage::group` sob `ICED_BACKEND=tiny-skia`

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Causa Raiz Confirmada

1. O backtrace em `/tmp/nvpanel-m1b.log` apontou `user-provided comparison function does not correctly implement a total order` em `iced_graphics::damage::group` (`smallsort.rs:854`), chamado por `iced_tiny_skia::window::compositor::present`.
2. Verificado no `Cargo.lock` e via `cargo update --dry-run`: `iced 0.13.1`, `iced_core 0.13.2`, `iced_graphics 0.13.0` e `iced_tiny_skia 0.13.0` ja estao nos maiores patches da linha `0.13.x` (sem patch `0.13.1` publicado para `iced_graphics`/`iced_tiny_skia`).
3. Inspecionando `iced_tiny_skia-0.13.0/src/geometry.rs`, `iced_tiny_skia-0.13.0/src/layer.rs` e `iced_core-0.13.2/src/transformation.rs`:
   - `Frame::fill_text` sempre empilha `Text::Cached` com `bounds.width = f32::INFINITY`, `bounds.height = f32::INFINITY` e `clip_bounds = Rectangle::with_size(Size::INFINITY)`.
   - Em `Layer::damage`, `bounds * item.transformation()` executa `Mat4::mul_vec4(Vec4::new(INFINITY, INFINITY, 1.0, 0.0))`, onde `0.0 * INFINITY = NaN` (mesmo com `Horizontal::Left`, `Vertical::Top` e `Transformation::IDENTITY`).
   - Os retangulos `NaN` emitidos pelos 15 rotulos de texto em `fan_chart.rs` (e nos demais graficos Canvas) quebram a ordem total no `damage.sort_by(...)` com `.partial_cmp(...).unwrap_or(Ordering::Equal)` em `iced_graphics::damage::group`.

## Resumo das Alteracoes

- **`crates/nvpanel-ui/src/widgets/mod.rs`**:
  - Adicionados `is_valid_canvas_text` e `draw_canvas_text(frame, text)`, que validam finitude de posicao/tamanho e renderizam o texto em `Path` vetoriais via `Text::draw_with(|path, color| frame.fill(&path, color))`, gerando exclusivamente `Primitive::Fill` com bounds finitos e sem `Text::Cached` infinito.
  - Adicionado teste unitario `canvas_text_guard_rejects_non_finite_or_empty_and_draw_with_succeeds`.
- **`crates/nvpanel-ui/src/widgets/{fan_chart,vf_chart,realtime_chart,monitor_diagram}.rs`**:
  - Migradas todas as 11 chamadas `frame.fill_text(...)` para `draw_canvas_text(frame, ...)`.
- **`crates/nvpanel-ui/src/views/fan_control.rs`**:
  - Aplicado `.clamp(2, 8)` defensivo no valor do slider de histerese.
- **`scripts/ci-check.sh`**:
  - Adicionada regra estatica na etapa `[2/6]` proibindo uso direto de `.fill_text(` em `crates/nvpanel-ui/src/widgets/` fora de `#[cfg(test)]`.

## Validacao Executada

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `QT_QPA_PLATFORM=offscreen cargo test --workspace`
- Revisao local via `open-code-review-delegate` (`ocr delegate preview` + `ocr delegate rule`)
