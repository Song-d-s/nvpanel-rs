//! Curva de ventoinha interativa (Tela 5: 5 nos arrastaveis + linha de temp ao vivo)
//! com `canvas::Cache` para camada base e overlay leve de destaque durante arraste.

use crate::state::Message;
use crate::theme;
use crate::widgets::{
    clamp_finite_text_pos, draw_canvas_text, estimate_mono_text_width, inner_plot_rect,
    map_to_plot, unmap_from_plot,
};
use iced::alignment;
use iced::event;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Pixels, Point, Rectangle, Renderer, Size, Theme};
use nvpanel_core::FanCurvePoint;

pub struct InteractiveFanCurveChart<'a> {
    pub points: &'a [FanCurvePoint],
    pub critical_temp_c: u8,
    pub live_temp_c: Option<u32>,
    pub live_fan_percent: Option<u8>,
    pub cache: &'a canvas::Cache,
}

#[derive(Default)]
pub struct FanDragState {
    dragging_idx: Option<usize>,
}

impl canvas::Program<Message> for InteractiveFanCurveChart<'_> {
    type State = FanDragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let Some(plot) = inner_plot_rect(bounds.size()) else {
            return (event::Status::Ignored, None);
        };
        let Some(pos) = cursor.position_in(bounds) else {
            if matches!(
                event,
                canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            ) {
                state.dragging_idx = None;
            }
            return (event::Status::Ignored, None);
        };

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let mut hit = None;
                for (i, p) in self.points.iter().enumerate() {
                    let pt = map_to_plot(
                        f32::from(p.temp_c),
                        f32::from(p.speed_percent),
                        20.0,
                        100.0,
                        0.0,
                        100.0,
                        plot,
                    );
                    let dx = pt.x - pos.x;
                    let dy = pt.y - pos.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist <= 16.0 {
                        hit = Some(i);
                        break;
                    }
                }
                if let Some(idx) = hit {
                    state.dragging_idx = Some(idx);
                    return (event::Status::Captured, None);
                }
                (event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(idx) = state.dragging_idx {
                    if idx >= self.points.len() {
                        state.dragging_idx = None;
                        return (event::Status::Ignored, None);
                    }
                    let (t_f, s_f) = unmap_from_plot(pos, 20.0, 100.0, 0.0, 100.0, plot);
                    let new_temp =
                        compute_fan_drag_temp_bounds(self.points, idx, self.critical_temp_c)
                            .map(|(min_t, max_t)| (t_f.round() as u8).clamp(min_t, max_t))
                            .unwrap_or(self.points[idx].temp_c);
                    let new_speed = (s_f.round() as u8).clamp(0, 100);
                    return (
                        event::Status::Captured,
                        Some(Message::FanCurveNodeDragged(idx, new_temp, new_speed)),
                    );
                }
                (event::Status::Ignored, None)
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging_idx.take().is_some() {
                    return (event::Status::Captured, None);
                }
                (event::Status::Ignored, None)
            }
            _ => (event::Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let base_geom = self.cache.draw(renderer, bounds.size(), |frame| {
            frame.fill(
                &Path::rectangle(Point::ORIGIN, bounds.size()),
                theme::BG_APP,
            );

            let Some(plot) = inner_plot_rect(bounds.size()) else {
                return;
            };

            draw_fan_grid(frame, plot, bounds.size());

            let crit_x = map_to_plot(
                f32::from(self.critical_temp_c.clamp(20, 100)),
                0.0,
                20.0,
                100.0,
                0.0,
                100.0,
                plot,
            )
            .x;
            frame.stroke(
                &Path::line(
                    Point::new(crit_x, plot.y),
                    Point::new(crit_x, plot.y + plot.height),
                ),
                Stroke {
                    style: canvas::Style::Solid(theme::SEMANTIC_ERR),
                    width: 1.25,
                    line_dash: LineDash {
                        segments: &[4.0, 3.0],
                        offset: 0,
                    },
                    ..Stroke::default()
                },
            );

            if let Some(temp) = self.live_temp_c {
                let live_x = map_to_plot(
                    (temp as f32).clamp(20.0, 100.0),
                    0.0,
                    20.0,
                    100.0,
                    0.0,
                    100.0,
                    plot,
                )
                .x;
                frame.stroke(
                    &Path::line(
                        Point::new(live_x, plot.y),
                        Point::new(live_x, plot.y + plot.height),
                    ),
                    Stroke {
                        style: canvas::Style::Solid(theme::SEMANTIC_WARN),
                        width: 1.5,
                        line_dash: LineDash {
                            segments: &[5.0, 3.0],
                            offset: 0,
                        },
                        ..Stroke::default()
                    },
                );
                if let Some(fan_pct) = self.live_fan_percent {
                    let live_pt = map_to_plot(
                        (temp as f32).clamp(20.0, 100.0),
                        f32::from(fan_pct.min(100)),
                        20.0,
                        100.0,
                        0.0,
                        100.0,
                        plot,
                    );
                    frame.fill(&Path::circle(live_pt, 4.0), theme::SEMANTIC_WARN);
                }
            }

            let pts: Vec<Point> = self
                .points
                .iter()
                .map(|p| {
                    map_to_plot(
                        f32::from(p.temp_c.clamp(20, 100)),
                        f32::from(p.speed_percent.min(100)),
                        20.0,
                        100.0,
                        0.0,
                        100.0,
                        plot,
                    )
                })
                .collect();

            if let Some(first) = pts.first() {
                let fill = Path::new(|b| {
                    b.move_to(Point::new(plot.x, plot.y + plot.height));
                    b.line_to(Point::new(plot.x, first.y));
                    for &pt in &pts {
                        b.line_to(pt);
                    }
                    if let Some(last) = pts.last() {
                        b.line_to(Point::new(plot.x + plot.width, last.y));
                    }
                    b.line_to(Point::new(plot.x + plot.width, plot.y + plot.height));
                    b.close();
                });
                frame.fill(&fill, theme::ACCENT_NV_FILL);

                let line = Path::new(|b| {
                    b.move_to(Point::new(plot.x, first.y));
                    for &pt in &pts {
                        b.line_to(pt);
                    }
                    if let Some(last) = pts.last() {
                        b.line_to(Point::new(crit_x, last.y));
                    }
                    b.line_to(Point::new(crit_x, plot.y));
                    b.line_to(Point::new(plot.x + plot.width, plot.y));
                });
                frame.stroke(
                    &line,
                    Stroke::default()
                        .with_color(theme::ACCENT_NV)
                        .with_width(2.0),
                );
            }

            for (i, &pt) in pts.iter().enumerate() {
                let node = Path::rounded_rectangle(
                    Point::new(pt.x - 5.5, pt.y - 5.5),
                    Size::new(11.0, 11.0),
                    3.0.into(),
                );
                frame.fill(&node, theme::ACCENT_NV);
                frame.stroke(
                    &node,
                    Stroke::default().with_color(theme::BG_APP).with_width(1.5),
                );
                if let Some(p) = self.points.get(i) {
                    // Defesa contra panic no fallback tiny-skia: usar apenas Left/Top com coordenadas locais.
                    let label = format!("{}C/{}%", p.temp_c, p.speed_percent);
                    let est_w = estimate_mono_text_width(&label, theme::TEXT_MICRO);
                    let label_pos = clamp_finite_text_pos(
                        pt.x - est_w * 0.5,
                        pt.y - theme::TEXT_MICRO - 8.0,
                        plot.x + 2.0,
                        plot.x + plot.width - est_w - 2.0,
                        plot.y + 2.0,
                        plot.y + plot.height - theme::TEXT_MICRO - 2.0,
                    );
                    draw_canvas_text(
                        frame,
                        Text {
                            content: label,
                            position: label_pos,
                            color: theme::TEXT_SECONDARY,
                            size: Pixels(theme::TEXT_MICRO),
                            font: theme::font_mono(),
                            horizontal_alignment: alignment::Horizontal::Left,
                            vertical_alignment: alignment::Vertical::Top,
                            ..Text::default()
                        },
                    );
                }
            }

            frame.stroke(
                &Path::rectangle(plot.position(), plot.size()),
                Stroke::default().with_color(theme::BORDER).with_width(1.0),
            );
        });

        let Some(drag_idx) = state.dragging_idx else {
            return vec![base_geom];
        };
        let (Some(plot), Some(p)) = (inner_plot_rect(bounds.size()), self.points.get(drag_idx))
        else {
            return vec![base_geom];
        };
        let pt = map_to_plot(
            f32::from(p.temp_c.clamp(20, 100)),
            f32::from(p.speed_percent.min(100)),
            20.0,
            100.0,
            0.0,
            100.0,
            plot,
        );
        let mut overlay = Frame::new(renderer, bounds.size());
        let highlight = Path::rounded_rectangle(
            Point::new(pt.x - 7.5, pt.y - 7.5),
            Size::new(15.0, 15.0),
            3.0.into(),
        );
        overlay.fill(&highlight, theme::ACCENT_NV_HOVER);
        overlay.stroke(
            &highlight,
            Stroke::default()
                .with_color(theme::TEXT_PRIMARY)
                .with_width(1.5),
        );
        vec![base_geom, overlay.into_geometry()]
    }
}

fn draw_fan_grid(frame: &mut Frame, plot: Rectangle, bounds: Size) {
    let max_tick_y = (bounds.height - theme::TEXT_MICRO - 1.0).max(0.0);
    for i in 0..=4 {
        let t = i as f32 / 4.0;
        let pct = t * 100.0;
        let y = plot.y + plot.height * (1.0 - t);
        frame.stroke(
            &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
            Stroke::default()
                .with_color(theme::CHART_GRID)
                .with_width(1.0),
        );
        // Defesa contra panic no fallback tiny-skia: usar apenas Left/Top com coordenadas locais.
        let y_label = format!("{pct:.0}%");
        let y_est_w = estimate_mono_text_width(&y_label, theme::TEXT_MICRO);
        let y_pos = clamp_finite_text_pos(
            plot.x - 6.0 - y_est_w,
            y - theme::TEXT_MICRO * 0.6,
            2.0,
            bounds.width - 4.0,
            0.0,
            max_tick_y,
        );
        draw_canvas_text(
            frame,
            Text {
                content: y_label,
                position: y_pos,
                color: theme::TEXT_MUTED,
                size: Pixels(theme::TEXT_MICRO),
                font: theme::font_mono(),
                horizontal_alignment: alignment::Horizontal::Left,
                vertical_alignment: alignment::Vertical::Top,
                ..Text::default()
            },
        );

        let deg = 20.0 + t * 80.0;
        let x = plot.x + plot.width * t;
        frame.stroke(
            &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
            Stroke::default()
                .with_color(theme::CHART_GRID)
                .with_width(1.0),
        );
        let x_label = format!("{deg:.0} C");
        let x_est_w = estimate_mono_text_width(&x_label, theme::TEXT_MICRO);
        let x_pos = clamp_finite_text_pos(
            x - x_est_w * 0.5,
            plot.y + plot.height + 6.0,
            2.0,
            bounds.width - x_est_w - 2.0,
            0.0,
            max_tick_y,
        );
        draw_canvas_text(
            frame,
            Text {
                content: x_label,
                position: x_pos,
                color: theme::TEXT_MUTED,
                size: Pixels(theme::TEXT_MICRO),
                font: theme::font_mono(),
                horizontal_alignment: alignment::Horizontal::Left,
                vertical_alignment: alignment::Vertical::Top,
                ..Text::default()
            },
        );
    }
}

pub(crate) fn compute_fan_drag_temp_bounds(
    points: &[FanCurvePoint],
    idx: usize,
    critical_temp_c: u8,
) -> Option<(u8, u8)> {
    if idx >= points.len() {
        return None;
    }
    let min_t = if idx == 0 {
        20
    } else {
        points[idx - 1].temp_c.saturating_add(1)
    };
    let max_t = if idx + 1 >= points.len() {
        critical_temp_c.saturating_sub(1)
    } else {
        points[idx + 1].temp_c.saturating_sub(1)
    };
    (min_t <= max_t).then_some((min_t, max_t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fan_drag_bounds_preserve_monotonicity_with_1c_adjacent_points() {
        let pts = vec![
            FanCurvePoint {
                temp_c: 50,
                speed_percent: 40,
            },
            FanCurvePoint {
                temp_c: 51,
                speed_percent: 50,
            },
            FanCurvePoint {
                temp_c: 52,
                speed_percent: 60,
            },
        ];
        assert_eq!(compute_fan_drag_temp_bounds(&pts, 1, 85), Some((51, 51)));
    }
}
