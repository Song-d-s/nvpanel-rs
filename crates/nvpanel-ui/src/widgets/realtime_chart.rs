//! Grafico de linha flat em tempo real (Tela 2: grid 2x2 de telemetria) com `canvas::Cache`
//! puramente vetorial e rotulos de eixo/estado vazio em widgets `text(...)` nativos.

use crate::state::Message;
use crate::theme;
use crate::widgets::{
    canvas_frame_size_for_bounds, compact_plot_rect, draw_dashed_h_line, draw_h_line, map_to_plot,
    stroke_polyline_safe, y_axis_labels, DashStyle,
};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::widget::{column, container, row, stack, text, Space};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

/// Dados sanitizados e projetados para renderizacao do grafico em tempo real.
#[derive(Debug, Clone, PartialEq)]
pub struct RealtimePlotData {
    pub y_lo: f32,
    pub y_hi: f32,
    pub points: Vec<Point>,
    pub reference_y: Option<f32>,
}

fn sanitize_y_bounds(y_min: f32, y_max: f32) -> (f32, f32) {
    let raw_lo = if y_min.is_finite() { y_min } else { 0.0 };
    let raw_hi = if y_max.is_finite() {
        y_max
    } else {
        raw_lo + 1.0
    };
    if raw_hi.is_finite() && raw_hi > raw_lo {
        (raw_lo, raw_hi)
    } else if (raw_lo + 1.0).is_finite() && raw_lo + 1.0 > raw_lo {
        (raw_lo, raw_lo + 1.0)
    } else {
        (0.0, 1.0)
    }
}

/// Sanitiza entradas (`NaN`/`Inf` e faixa Y degenerada) e projeta pontos dentro de `plot`.
pub fn build_realtime_plot_data(
    values: &[f32],
    y_min: f32,
    y_max: f32,
    plot: Rectangle,
) -> RealtimePlotData {
    let (y_lo, y_hi) = sanitize_y_bounds(y_min, y_max);
    let plot_valid = plot.x.is_finite()
        && plot.y.is_finite()
        && plot.width.is_finite()
        && plot.height.is_finite()
        && plot.width > 0.0
        && plot.height > 0.0;
    if !plot_valid {
        return RealtimePlotData {
            y_lo,
            y_hi,
            points: Vec::new(),
            reference_y: None,
        };
    }

    let finite_values: Vec<f32> = values.iter().copied().filter(|v| v.is_finite()).collect();
    match finite_values.as_slice() {
        [] => RealtimePlotData {
            y_lo,
            y_hi,
            points: Vec::new(),
            reference_y: None,
        },
        [single] => {
            let pt = map_to_plot(0.5, *single, 0.0, 1.0, y_lo, y_hi, plot);
            RealtimePlotData {
                y_lo,
                y_hi,
                points: vec![pt],
                reference_y: Some(pt.y),
            }
        }
        many => {
            let max_idx = (many.len() - 1) as f32;
            let points = many
                .iter()
                .enumerate()
                .map(|(idx, &v)| map_to_plot(idx as f32, v, 0.0, max_idx, y_lo, y_hi, plot))
                .collect();
            RealtimePlotData {
                y_lo,
                y_hi,
                points,
                reference_y: None,
            }
        }
    }
}

pub struct RealtimeLineChart<'a> {
    pub values: Vec<f32>,
    pub y_min: f32,
    pub y_max: f32,
    pub unit: &'static str,
    pub line_color: Color,
    pub cache: &'a canvas::Cache,
}

impl canvas::Program<Message> for RealtimeLineChart<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let geom = self
            .cache
            .draw(renderer, canvas_frame_size_for_bounds(bounds), |frame| {
                let bg = Path::rectangle(Point::ORIGIN, bounds.size());
                frame.fill(&bg, theme::BG_APP);

                let Some(plot) = compact_plot_rect(bounds.size()) else {
                    return;
                };

                let data = build_realtime_plot_data(&self.values, self.y_min, self.y_max, plot);

                for i in 0..=4 {
                    let t = i as f32 / 4.0;
                    let y = plot.y + plot.height * (1.0 - t);
                    draw_h_line(
                        frame,
                        plot.x,
                        plot.x + plot.width,
                        y,
                        1.0,
                        theme::CHART_GRID,
                    );
                }

                if data.points.len() >= 2 {
                    if let (Some(&first), Some(&last)) = (data.points.first(), data.points.last()) {
                        let fill_color = Color::from_rgba(
                            self.line_color.r,
                            self.line_color.g,
                            self.line_color.b,
                            0.14,
                        );
                        let fill_path = Path::new(|b| {
                            b.move_to(Point::new(first.x, plot.y + plot.height));
                            for &pt in &data.points {
                                b.line_to(pt);
                            }
                            b.line_to(Point::new(last.x, plot.y + plot.height));
                            b.close();
                        });
                        frame.fill(&fill_path, fill_color);

                        stroke_polyline_safe(frame, &data.points, 1.75, self.line_color);

                        let last_dot = Path::circle(last, 3.5);
                        frame.fill(&last_dot, self.line_color);
                    }
                } else if let (Some(&pt), Some(ref_y)) = (data.points.first(), data.reference_y) {
                    draw_dashed_h_line(
                        frame,
                        plot.x,
                        plot.x + plot.width,
                        ref_y,
                        DashStyle {
                            thickness: 1.25,
                            dash: 4.0,
                            gap: 4.0,
                            color: self.line_color,
                        },
                    );
                    let dot = Path::circle(pt, 4.0);
                    frame.fill(&dot, self.line_color);
                }

                let border = Path::rectangle(plot.position(), plot.size());
                frame.stroke(
                    &border,
                    Stroke::default().with_color(theme::BORDER).with_width(1.0),
                );
            });

        vec![geom]
    }
}

/// Compoe o `RealtimeLineChart` puramente vetorial com rotulos nativos do eixo Y
/// e estado vazio nativo via `stack!` (sem texto dentro do `Canvas`).
pub fn view_realtime_chart<'a>(
    values: Vec<f32>,
    y_min: f32,
    y_max: f32,
    unit: &'static str,
    line_color: Color,
    cache: &'a canvas::Cache,
) -> Element<'a, Message> {
    let (y_lo, y_hi) = sanitize_y_bounds(y_min, y_max);
    let has_samples = values.iter().any(|v| v.is_finite());
    let labels = y_axis_labels(y_lo, y_hi, unit);

    let mut y_col = column![].width(Length::Fill).height(Length::Fill);
    for (idx, lbl) in labels.into_iter().enumerate() {
        if idx > 0 {
            y_col = y_col.push(Space::with_height(Length::Fill));
        }
        y_col = y_col.push(
            container(
                text(lbl)
                    .font(theme::font_mono())
                    .size(theme::TEXT_MICRO)
                    .color(theme::TEXT_MUTED),
            )
            .align_right(Length::Fill),
        );
    }

    let y_axis = container(y_col)
        .width(Length::Fixed(54.0))
        .height(Length::Fixed(185.0))
        .padding([4.0, 0.0]);

    let canvas_el: Element<'a, Message> = Canvas::new(RealtimeLineChart {
        values,
        y_min,
        y_max,
        unit,
        line_color,
        cache,
    })
    .width(Length::Fill)
    .height(Length::Fixed(185.0))
    .into();

    let plot_area: Element<'a, Message> = if has_samples {
        canvas_el
    } else {
        stack![
            canvas_el,
            container(
                text("Aguardando amostras de telemetria...")
                    .font(theme::font_ui())
                    .size(theme::TEXT_LABEL)
                    .color(theme::TEXT_MUTED),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fixed(185.0)),
        ]
        .width(Length::Fill)
        .height(Length::Fixed(185.0))
        .into()
    };

    row![y_axis, plot_area]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Size;

    fn test_plot() -> Rectangle {
        Rectangle::new(Point::new(48.0, 18.0), Size::new(300.0, 140.0))
    }

    fn assert_in_plot(pt: Point, plot: Rectangle) {
        assert!(
            pt.x.is_finite() && pt.y.is_finite(),
            "ponto nao finito: {pt:?}"
        );
        assert!(
            pt.x >= plot.x - 1e-4 && pt.x <= plot.x + plot.width + 1e-4,
            "x fora do plot: {pt:?} em {plot:?}"
        );
        assert!(
            pt.y >= plot.y - 1e-4 && pt.y <= plot.y + plot.height + 1e-4,
            "y fora do plot: {pt:?} em {plot:?}"
        );
    }

    #[test]
    fn build_plot_data_handles_zero_samples() {
        let plot = test_plot();
        let data = build_realtime_plot_data(&[], 20.0, 95.0, plot);
        assert_eq!(data.y_lo, 20.0);
        assert_eq!(data.y_hi, 95.0);
        assert!(data.points.is_empty());
        assert_eq!(data.reference_y, None);
    }

    #[test]
    fn build_plot_data_handles_single_sample_with_reference_line() {
        let plot = test_plot();
        let data = build_realtime_plot_data(&[57.5], 20.0, 95.0, plot);
        assert_eq!(data.points.len(), 1);
        assert!(data.reference_y.is_some());
        let pt = data.points[0];
        assert_in_plot(pt, plot);
        assert!((pt.x - (plot.x + plot.width * 0.5)).abs() < 1e-3);
        assert_eq!(data.reference_y, Some(pt.y));
    }

    #[test]
    fn build_plot_data_handles_multiple_samples() {
        let plot = test_plot();
        let data = build_realtime_plot_data(&[20.0, 57.5, 95.0], 20.0, 95.0, plot);
        assert_eq!(data.points.len(), 3);
        assert_eq!(data.reference_y, None);
        for &pt in &data.points {
            assert_in_plot(pt, plot);
        }
        assert!((data.points[0].x - plot.x).abs() < 1e-3);
        assert!((data.points[2].x - (plot.x + plot.width)).abs() < 1e-3);
        assert!((data.points[0].y - (plot.y + plot.height)).abs() < 1e-3);
        assert!((data.points[2].y - plot.y).abs() < 1e-3);
    }

    #[test]
    fn build_plot_data_sanitizes_nan_inf_and_degenerate_bounds() {
        let plot = test_plot();
        let mixed = [f32::NAN, 50.0, f32::INFINITY, f32::NEG_INFINITY, 80.0];
        let data = build_realtime_plot_data(&mixed, 50.0, 50.0, plot);
        assert!(data.y_lo.is_finite() && data.y_hi.is_finite() && data.y_hi > data.y_lo);
        assert_eq!(data.points.len(), 2);
        for &pt in &data.points {
            assert_in_plot(pt, plot);
        }

        let nan_bounds =
            build_realtime_plot_data(&[f32::NAN, f32::INFINITY], f32::NAN, f32::INFINITY, plot);
        assert!(nan_bounds.y_lo.is_finite() && nan_bounds.y_hi.is_finite());
        assert!(nan_bounds.y_hi > nan_bounds.y_lo);
        assert!(nan_bounds.points.is_empty());
        assert_eq!(nan_bounds.reference_y, None);

        let inverted = build_realtime_plot_data(&[10.0, 20.0], 100.0, 50.0, plot);
        assert!(inverted.y_lo.is_finite() && inverted.y_hi.is_finite());
        assert!(inverted.y_hi > inverted.y_lo);
        assert_eq!(inverted.points.len(), 2);
        for &pt in &inverted.points {
            assert_in_plot(pt, plot);
        }
    }
}
