//! Widgets vetoriais flat (`iced::widget::canvas`) com cache de geometria (`canvas::Cache`).

pub mod color_preview;
pub mod fan_chart;
pub mod monitor_diagram;
pub mod realtime_chart;
pub mod vf_chart;

pub use color_preview::{apply_color_preview_rgb, ColorPreviewCanvas};
pub use fan_chart::{FanDragState, InteractiveFanCurveChart};
pub use monitor_diagram::{view_monitors_section, MonitorDiagramCanvas};
pub use realtime_chart::RealtimeLineChart;
pub use vf_chart::{
    effective_vf_khz, vf_chart_bounds, InteractiveVfCurveChart, VfChartBounds, VfDragState,
};

use crate::state::Message;
use crate::theme;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Element, Length, Point, Rectangle, Renderer, Size, Theme};

pub const PAD_LEFT: f32 = 48.0;
pub const PAD_RIGHT: f32 = 16.0;
pub const PAD_TOP: f32 = 18.0;
pub const PAD_BOTTOM: f32 = 26.0;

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

/// Estima largura em pixels de texto monoespacado para posicionamento manual
/// com `Horizontal::Left` e `Vertical::Top`.
pub(crate) fn estimate_mono_text_width(text: &str, font_size: f32) -> f32 {
    if !font_size.is_finite() || font_size <= 0.0 {
        return 0.0;
    }
    text.chars().count() as f32 * font_size * 0.62
}

/// Sanitiza e limita coordenadas locais de texto para evitar `NaN`/`Inf`
/// no fallback `tiny-skia` (sempre usado com `Horizontal::Left` e `Vertical::Top`).
pub(crate) fn clamp_finite_text_pos(
    x: f32,
    y: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) -> Point {
    let lo_x = if min_x.is_finite() {
        min_x.max(0.0)
    } else {
        0.0
    };
    let hi_x = if max_x.is_finite() {
        max_x.max(lo_x)
    } else {
        lo_x
    };
    let lo_y = if min_y.is_finite() {
        min_y.max(0.0)
    } else {
        0.0
    };
    let hi_y = if max_y.is_finite() {
        max_y.max(lo_y)
    } else {
        lo_y
    };
    let safe_x = if x.is_finite() { x } else { lo_x }.clamp(lo_x, hi_x);
    let safe_y = if y.is_finite() { y } else { lo_y }.clamp(lo_y, hi_y);
    Point::new(safe_x, safe_y)
}

/// Valida se um `canvas::Text` tem posicao/tamanho finitos e conteudo nao vazio.
pub(crate) fn is_valid_canvas_text(text: &Text) -> bool {
    !text.content.is_empty()
        && text.position.x.is_finite()
        && text.position.y.is_finite()
        && text.size.0.is_finite()
        && text.size.0 > 0.0
}

/// Renderiza texto em `Canvas` convertendo glifos em `Path` vetoriais via `frame.fill`.
///
/// Evita bug upstream em `iced_tiny_skia 0.13.0` (`geometry.rs`: `Frame::fill_text` gera
/// `Text::Cached` com `width/height = f32::INFINITY`), que ao ser multiplicado por
/// `Transformation` em `Layer::damage` produz `0.0 * INFINITY = NaN` e causa panic em
/// `iced_graphics::damage::group` (`smallsort.rs:854`).
pub(crate) fn draw_canvas_text(frame: &mut Frame, text: Text) {
    if !is_valid_canvas_text(&text) {
        return;
    }
    text.draw_with(|path, color| frame.fill(&path, color));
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
        let mut frame = Frame::new(renderer, bounds.size());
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
    fn clamp_finite_text_pos_and_inner_plot_rect_reject_nan_and_inf() {
        assert!(inner_plot_rect(Size::new(f32::NAN, 200.0)).is_none());
        assert!(inner_plot_rect(Size::new(300.0, f32::INFINITY)).is_none());

        let pos = clamp_finite_text_pos(f32::NAN, f32::INFINITY, -10.0, 100.0, 4.0, 2.0);
        assert!(pos.x.is_finite() && pos.y.is_finite());
        assert_eq!(pos, Point::new(0.0, 4.0));

        let in_range = clamp_finite_text_pos(50.0, 30.0, 10.0, 100.0, 5.0, 60.0);
        assert_eq!(in_range, Point::new(50.0, 30.0));
    }

    #[test]
    fn canvas_text_guard_rejects_non_finite_or_empty_and_draw_with_succeeds() {
        let valid = Text {
            content: String::from("35C/25%"),
            position: Point::new(12.0, 24.0),
            color: theme::TEXT_SECONDARY,
            size: iced::Pixels(theme::TEXT_MICRO),
            font: theme::font_mono(),
            horizontal_alignment: iced::alignment::Horizontal::Left,
            vertical_alignment: iced::alignment::Vertical::Top,
            ..Text::default()
        };
        assert!(is_valid_canvas_text(&valid));

        let mut path_count = 0usize;
        valid.draw_with(|_path, _color| {
            path_count += 1;
        });
        assert!(
            path_count > 0,
            "draw_with deve emitir caminhos vetoriais para texto valido"
        );

        let empty = Text {
            content: String::new(),
            ..valid.clone()
        };
        assert!(!is_valid_canvas_text(&empty));

        let nan_pos = Text {
            position: Point::new(f32::NAN, 10.0),
            ..valid.clone()
        };
        assert!(!is_valid_canvas_text(&nan_pos));

        let inf_size = Text {
            size: iced::Pixels(f32::INFINITY),
            ..valid.clone()
        };
        assert!(!is_valid_canvas_text(&inf_size));

        let zero_size = Text {
            size: iced::Pixels(0.0),
            ..valid
        };
        assert!(!is_valid_canvas_text(&zero_size));
    }
}
