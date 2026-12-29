//! Widgets vetoriais flat (`iced::widget::canvas`) com cache de geometria (`canvas::Cache`).

pub mod color_preview;
pub mod fan_chart;
pub mod monitor_diagram;
pub mod realtime_chart;
pub mod vf_chart;

pub use color_preview::{apply_color_preview_rgb, ColorPreviewCanvas};
pub use fan_chart::{view_fan_curve_chart, FanDragState, InteractiveFanCurveChart};
pub use monitor_diagram::{view_monitors_section, MonitorDiagramCanvas};
pub use realtime_chart::{view_realtime_chart, RealtimeLineChart};
pub use vf_chart::{
    effective_vf_khz, vf_chart_bounds, view_vf_curve_chart, InteractiveVfCurveChart, VfChartBounds,
    VfDragState,
};

use crate::state::Message;
use crate::theme;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

pub const PAD_LEFT: f32 = 48.0;
pub const PAD_RIGHT: f32 = 16.0;
pub const PAD_TOP: f32 = 18.0;
pub const PAD_BOTTOM: f32 = 26.0;
pub const COMPACT_PLOT_PAD: f32 = 10.0;

/// Colecao de `canvas::Cache` gerenciada em `NvPanelApp` para evitar redesenho ocioso.
#[derive(Default)]
pub struct ChartCaches {
    pub rt_temp: canvas::Cache,
    pub rt_core: canvas::Cache,
    pub rt_power: canvas::Cache,
    pub rt_vram: canvas::Cache,
    pub vf_curve: canvas::Cache,
    pub fan_curve: canvas::Cache,
    pub color_preview: canvas::Cache,
    pub monitor_diagram: canvas::Cache,
    pub realtime_gen: u64,
    pub vf_gen: u64,
    pub fan_gen: u64,
    pub color_gen: u64,
    pub monitor_gen: u64,
}

impl ChartCaches {
    pub fn invalidate_realtime(&mut self) {
        self.rt_temp.clear();
        self.rt_core.clear();
        self.rt_power.clear();
        self.rt_vram.clear();
        self.realtime_gen = self.realtime_gen.wrapping_add(1);
    }

    pub fn invalidate_vf(&mut self) {
        self.vf_curve.clear();
        self.vf_gen = self.vf_gen.wrapping_add(1);
    }

    pub fn invalidate_fan(&mut self) {
        self.fan_curve.clear();
        self.fan_gen = self.fan_gen.wrapping_add(1);
    }

    pub fn invalidate_color(&mut self) {
        self.color_preview.clear();
        self.color_gen = self.color_gen.wrapping_add(1);
    }

    pub fn invalidate_monitor(&mut self) {
        self.monitor_diagram.clear();
        self.monitor_gen = self.monitor_gen.wrapping_add(1);
    }

    pub fn invalidate_all(&mut self) {
        self.invalidate_realtime();
        self.invalidate_vf();
        self.invalidate_fan();
        self.invalidate_color();
        self.invalidate_monitor();
    }
}

pub fn map_to_plot(
    x: f32,
    y: f32,
    x_min: f32,
    x_max: f32,
    y_min: f32,
    y_max: f32,
    plot: Rectangle,
) -> Point {
    let x_span = x_max - x_min;
    let y_span = y_max - y_min;
    let tx = if x_span.abs() <= f32::EPSILON {
        0.5
    } else {
        ((x - x_min) / x_span).clamp(0.0, 1.0)
    };
    let ty = if y_span.abs() <= f32::EPSILON {
        0.5
    } else {
        ((y - y_min) / y_span).clamp(0.0, 1.0)
    };
    Point::new(plot.x + tx * plot.width, plot.y + plot.height * (1.0 - ty))
}

pub fn unmap_from_plot(
    p: Point,
    x_min: f32,
    x_max: f32,
    y_min: f32,
    y_max: f32,
    plot: Rectangle,
) -> (f32, f32) {
    let tx = ((p.x - plot.x) / plot.width).clamp(0.0, 1.0);
    let ty = (1.0 - (p.y - plot.y) / plot.height).clamp(0.0, 1.0);
    (x_min + tx * (x_max - x_min), y_min + ty * (y_max - y_min))
}

pub fn inner_plot_rect(bounds: Size) -> Option<Rectangle> {
    let width = bounds.width - PAD_LEFT - PAD_RIGHT;
    let height = bounds.height - PAD_TOP - PAD_BOTTOM;
    if !width.is_finite() || !height.is_finite() || width < 24.0 || height < 24.0 {
        return None;
    }
    Some(Rectangle::new(
        Point::new(PAD_LEFT, PAD_TOP),
        Size::new(width, height),
    ))
}

/// Area util interna para graficos `Canvas` puramente vetoriais (sem texto dentro do Canvas,
/// ja que os rotulos dos eixos X/Y ficam em widgets `text(...)` nativos externos).
pub fn compact_plot_rect(bounds: Size) -> Option<Rectangle> {
    let width = bounds.width - COMPACT_PLOT_PAD * 2.0;
    let height = bounds.height - COMPACT_PLOT_PAD * 2.0;
    if !width.is_finite() || !height.is_finite() || width < 24.0 || height < 24.0 {
        return None;
    }
    Some(Rectangle::new(
        Point::new(COMPACT_PLOT_PAD, COMPACT_PLOT_PAD),
        Size::new(width, height),
    ))
}

/// Gera 5 rotulos ordenados de cima para baixo (`max -> min`) para o eixo Y nativo.
pub(crate) fn y_axis_labels(min: f32, max: f32, unit: &str) -> Vec<String> {
    let lo = if min.is_finite() { min } else { 0.0 };
    let hi = if max.is_finite() && max > lo {
        max
    } else {
        lo + 1.0
    };
    (0..=4)
        .rev()
        .map(|i| {
            let t = i as f32 / 4.0;
            let val = lo + (hi - lo) * t;
            format!("{val:.0}{unit}")
        })
        .collect()
}

/// Gera 5 rotulos ordenados da esquerda para a direita (`min -> max`) para o eixo X nativo.
pub(crate) fn x_axis_labels(min: f32, max: f32, suffix: &str) -> Vec<String> {
    let lo = if min.is_finite() { min } else { 0.0 };
    let hi = if max.is_finite() && max > lo {
        max
    } else {
        lo + 1.0
    };
    (0..=4)
        .map(|i| {
            let t = i as f32 / 4.0;
            let val = lo + (hi - lo) * t;
            format!("{val:.0}{suffix}")
        })
        .collect()
}

/// Calcula o `Size` passado a `Frame::new` / `Cache::draw` contornando dois bugs
/// do `iced_tiny_skia 0.13.0`:
/// 1) `Renderer::draw` intersecta `group.clip_bounds()` (sem aplicar `transformation`)
///    com `clip_bounds` em coordenadas de janela;
/// 2) `Layer::damage` para `Item::Cached` emite `clip_bounds` sem `transformation`.
///
/// Como todos os widgets desenham estritamente dentro de `(0, 0)..bounds.size()`,
/// expandir o tamanho do frame para cobrir `(0, 0)..(bounds.x + bounds.width, bounds.y + bounds.height)`
/// garante que o retangulo real na janela fique 100% contido em `group.clip_bounds()`
/// no `tiny-skia`, preservando renderizacao identica no `wgpu`.
pub fn canvas_frame_size_for_bounds(bounds: Rectangle) -> Size {
    let calc = |origin: f32, extent: f32| -> f32 {
        if !extent.is_finite() || extent <= 0.0 {
            return 1.0;
        }
        let base = if origin.is_finite() {
            origin.max(0.0)
        } else {
            0.0
        };
        let total = base + extent + 2.0;
        if total.is_finite() && total > 1.0 {
            total
        } else {
            extent.max(1.0)
        }
    };
    Size::new(calc(bounds.x, bounds.width), calc(bounds.y, bounds.height))
}

/// Desenha linha horizontal via `fill_rectangle` para evitar culling de `Primitive::Stroke`
/// com `bounds.height() == 0.0` no `iced_tiny_skia 0.13.0`.
pub(crate) fn draw_h_line(
    frame: &mut Frame,
    x1: f32,
    x2: f32,
    y: f32,
    thickness: f32,
    color: Color,
) {
    if !x1.is_finite() || !x2.is_finite() || !y.is_finite() || !thickness.is_finite() {
        return;
    }
    let lo = x1.min(x2);
    let hi = x1.max(x2);
    let w = hi - lo;
    let h = thickness.max(0.5);
    if w > 0.0 {
        frame.fill_rectangle(Point::new(lo, y - h * 0.5), Size::new(w, h), color);
    }
}

/// Desenha linha vertical via `fill_rectangle` para evitar culling de `Primitive::Stroke`
/// com `bounds.width() == 0.0` no `iced_tiny_skia 0.13.0`.
pub(crate) fn draw_v_line(
    frame: &mut Frame,
    x: f32,
    y1: f32,
    y2: f32,
    thickness: f32,
    color: Color,
) {
    if !x.is_finite() || !y1.is_finite() || !y2.is_finite() || !thickness.is_finite() {
        return;
    }
    let lo = y1.min(y2);
    let hi = y1.max(y2);
    let h = hi - lo;
    let w = thickness.max(0.5);
    if h > 0.0 {
        frame.fill_rectangle(Point::new(x - w * 0.5, lo), Size::new(w, h), color);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DashStyle {
    pub thickness: f32,
    pub dash: f32,
    pub gap: f32,
    pub color: Color,
}

/// Desenha linha horizontal tracejada via segmentos `fill_rectangle` (sem culling no `tiny-skia`).
pub(crate) fn draw_dashed_h_line(frame: &mut Frame, x1: f32, x2: f32, y: f32, style: DashStyle) {
    if !x1.is_finite()
        || !x2.is_finite()
        || !y.is_finite()
        || !style.thickness.is_finite()
        || !style.dash.is_finite()
        || !style.gap.is_finite()
        || style.dash <= 0.0
    {
        return;
    }
    let lo = x1.min(x2);
    let hi = x1.max(x2);
    let h = style.thickness.max(0.5);
    let step = style.dash + style.gap.max(0.0);
    if step <= 0.0 || hi <= lo {
        return;
    }
    let mut cur = lo;
    while cur < hi {
        let seg_w = (hi - cur).min(style.dash);
        if seg_w > 0.0 {
            frame.fill_rectangle(
                Point::new(cur, y - h * 0.5),
                Size::new(seg_w, h),
                style.color,
            );
        }
        let next = cur + step;
        if next <= cur {
            break;
        }
        cur = next;
    }
}

/// Desenha linha vertical tracejada via segmentos `fill_rectangle` (sem culling no `tiny-skia`).
pub(crate) fn draw_dashed_v_line(frame: &mut Frame, x: f32, y1: f32, y2: f32, style: DashStyle) {
    if !x.is_finite()
        || !y1.is_finite()
        || !y2.is_finite()
        || !style.thickness.is_finite()
        || !style.dash.is_finite()
        || !style.gap.is_finite()
        || style.dash <= 0.0
    {
        return;
    }
    let lo = y1.min(y2);
    let hi = y1.max(y2);
    let w = style.thickness.max(0.5);
    let step = style.dash + style.gap.max(0.0);
    if step <= 0.0 || hi <= lo {
        return;
    }
    let mut cur = lo;
    while cur < hi {
        let seg_h = (hi - cur).min(style.dash);
        if seg_h > 0.0 {
            frame.fill_rectangle(
                Point::new(x - w * 0.5, cur),
                Size::new(w, seg_h),
                style.color,
            );
        }
        let next = cur + step;
        if next <= cur {
            break;
        }
        cur = next;
    }
}

fn polyline_extents(points: &[Point]) -> Option<(f32, f32, f32, f32)> {
    let mut iter = points
        .iter()
        .copied()
        .filter(|p| p.x.is_finite() && p.y.is_finite());
    let first = iter.next()?;
    let mut count = 1usize;
    let mut min_x = first.x;
    let mut max_x = first.x;
    let mut min_y = first.y;
    let mut max_y = first.y;
    for p in iter {
        count += 1;
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (count >= 2).then_some((min_x, max_x, min_y, max_y))
}

/// Desenha polilinha solida protegida contra o culling de `Path` degenerado
/// (totalmente horizontal ou vertical) no `iced_tiny_skia 0.13.0`.
pub(crate) fn stroke_polyline_safe(frame: &mut Frame, points: &[Point], width: f32, color: Color) {
    if !width.is_finite() || width <= 0.0 {
        return;
    }
    let Some((min_x, max_x, min_y, max_y)) = polyline_extents(points) else {
        return;
    };
    if (max_y - min_y) < 0.05 {
        draw_h_line(frame, min_x, max_x, (min_y + max_y) * 0.5, width, color);
        return;
    }
    if (max_x - min_x) < 0.05 {
        draw_v_line(frame, (min_x + max_x) * 0.5, min_y, max_y, width, color);
        return;
    }
    let path = Path::new(|b| {
        let mut started = false;
        for &pt in points {
            if !pt.x.is_finite() || !pt.y.is_finite() {
                continue;
            }
            if !started {
                b.move_to(pt);
                started = true;
            } else {
                b.line_to(pt);
            }
        }
    });
    frame.stroke(&path, Stroke::default().with_color(color).with_width(width));
}

/// Desenha polilinha tracejada protegida contra culling de `Path` degenerado no `tiny-skia`.
pub(crate) fn stroke_dashed_polyline_safe(frame: &mut Frame, points: &[Point], style: DashStyle) {
    if !style.thickness.is_finite()
        || style.thickness <= 0.0
        || !style.dash.is_finite()
        || !style.gap.is_finite()
        || style.dash <= 0.0
        || style.gap <= 0.0
    {
        return;
    }
    let Some((min_x, max_x, min_y, max_y)) = polyline_extents(points) else {
        return;
    };
    if (max_y - min_y) < 0.05 {
        draw_dashed_h_line(frame, min_x, max_x, (min_y + max_y) * 0.5, style);
        return;
    }
    if (max_x - min_x) < 0.05 {
        draw_dashed_v_line(frame, (min_x + max_x) * 0.5, min_y, max_y, style);
        return;
    }
    let segments = [style.dash, style.gap];
    let path = Path::new(|b| {
        let mut started = false;
        for &pt in points {
            if !pt.x.is_finite() || !pt.y.is_finite() {
                continue;
            }
            if !started {
                b.move_to(pt);
                started = true;
            } else {
                b.line_to(pt);
            }
        }
    });
    frame.stroke(
        &path,
        Stroke {
            style: canvas::Style::Solid(style.color),
            width: style.thickness,
            line_dash: LineDash {
                segments: &segments,
                offset: 0,
            },
            ..Stroke::default()
        },
    );
}

/// Logo geometrico minimalista `N` (moldura `#1d2128` + borda `#76b900` + `N` verde).
pub struct LogoCanvas;

impl LogoCanvas {
    pub fn element<'a>(size: f32) -> Element<'a, Message> {
        canvas::Canvas::new(Self)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

impl canvas::Program<Message> for LogoCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, canvas_frame_size_for_bounds(bounds));
        let s = bounds.width.min(bounds.height);
        let pad = s * 0.08;
        let rect_size = s - pad * 2.0;

        let outer = Path::rounded_rectangle(
            Point::new(pad, pad),
            Size::new(rect_size, rect_size),
            (s * 0.16).into(),
        );
        frame.fill(&outer, theme::BG_PANEL);
        frame.stroke(
            &outer,
            Stroke::default()
                .with_color(theme::ACCENT_NV)
                .with_width((s * 0.07).max(1.2)),
        );

        let left = s * 0.30;
        let right = s * 0.70;
        let top = s * 0.27;
        let bottom = s * 0.73;
        let n_path = Path::new(|b| {
            b.move_to(Point::new(left, bottom));
            b.line_to(Point::new(left, top));
            b.line_to(Point::new(right, bottom));
            b.line_to(Point::new(right, top));
        });
        frame.stroke(
            &n_path,
            Stroke::default()
                .with_color(theme::ACCENT_NV)
                .with_width((s * 0.12).max(2.0)),
        );

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_caches_increment_generation_counters_per_domain() {
        let mut caches = ChartCaches::default();
        assert_eq!(caches.realtime_gen, 0);
        caches.invalidate_realtime();
        assert_eq!(caches.realtime_gen, 1);
        assert_eq!(caches.vf_gen, 0);

        caches.invalidate_vf();
        caches.invalidate_fan();
        caches.invalidate_color();
        caches.invalidate_monitor();
        assert_eq!(caches.vf_gen, 1);
        assert_eq!(caches.fan_gen, 1);
        assert_eq!(caches.color_gen, 1);
        assert_eq!(caches.monitor_gen, 1);

        caches.invalidate_all();
        assert_eq!(caches.realtime_gen, 2);
        assert_eq!(caches.vf_gen, 2);
        assert_eq!(caches.fan_gen, 2);
        assert_eq!(caches.color_gen, 2);
        assert_eq!(caches.monitor_gen, 2);
    }

    #[test]
    fn map_to_plot_works_deterministically() {
        let plot = Rectangle::new(Point::new(10.0, 20.0), Size::new(100.0, 50.0));
        assert_eq!(
            map_to_plot(0.0, 0.0, 0.0, 100.0, 0.0, 100.0, plot),
            Point::new(10.0, 70.0)
        );
        assert_eq!(
            map_to_plot(100.0, 100.0, 0.0, 100.0, 0.0, 100.0, plot),
            Point::new(110.0, 20.0)
        );
    }

    #[test]
    fn compact_plot_rect_and_axis_labels_reject_nan_and_inf() {
        assert!(inner_plot_rect(Size::new(f32::NAN, 200.0)).is_none());
        assert!(inner_plot_rect(Size::new(300.0, f32::INFINITY)).is_none());
        assert!(compact_plot_rect(Size::new(f32::NAN, 200.0)).is_none());
        assert!(compact_plot_rect(Size::new(300.0, f32::INFINITY)).is_none());
        assert!(compact_plot_rect(Size::new(40.0, 40.0)).is_none());

        let rect = compact_plot_rect(Size::new(300.0, 200.0)).unwrap();
        assert_eq!(rect.x, COMPACT_PLOT_PAD);
        assert_eq!(rect.y, COMPACT_PLOT_PAD);
        assert_eq!(rect.width, 280.0);
        assert_eq!(rect.height, 180.0);

        assert_eq!(
            y_axis_labels(0.0, 100.0, "%"),
            vec!["100%", "75%", "50%", "25%", "0%"]
        );
        assert_eq!(
            x_axis_labels(20.0, 100.0, " C"),
            vec!["20 C", "40 C", "60 C", "80 C", "100 C"]
        );
        assert_eq!(y_axis_labels(f32::NAN, f32::INFINITY, "").len(), 5);
    }

    #[test]
    fn canvas_frame_size_covers_window_translated_bounds_and_rejects_non_finite() {
        let translated = Rectangle::new(Point::new(340.0, 420.0), Size::new(500.0, 265.0));
        let sz = canvas_frame_size_for_bounds(translated);
        assert!(sz.width >= translated.x + translated.width);
        assert!(sz.height >= translated.y + translated.height);

        let negative = Rectangle::new(Point::new(-40.0, -20.0), Size::new(300.0, 180.0));
        let neg_sz = canvas_frame_size_for_bounds(negative);
        assert!(neg_sz.width >= 300.0 && neg_sz.height >= 180.0);

        let invalid = Rectangle::new(
            Point::new(f32::NAN, f32::INFINITY),
            Size::new(f32::NAN, 0.0),
        );
        let inv_sz = canvas_frame_size_for_bounds(invalid);
        assert!(inv_sz.width.is_finite() && inv_sz.width >= 1.0);
        assert!(inv_sz.height.is_finite() && inv_sz.height >= 1.0);
    }

    #[test]
    fn polyline_extents_detects_flat_vertical_and_filters_non_finite() {
        let flat = [
            Point::new(10.0, 50.0),
            Point::new(f32::NAN, 50.0),
            Point::new(200.0, 50.0),
        ];
        let (min_x, max_x, min_y, max_y) = polyline_extents(&flat).unwrap();
        assert_eq!((min_x, max_x), (10.0, 200.0));
        assert!((max_y - min_y).abs() < 1e-6);

        let single = [Point::new(10.0, 20.0), Point::new(f32::INFINITY, 20.0)];
        assert!(polyline_extents(&single).is_none());
    }
}
