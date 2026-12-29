//! Curva de ventoinha interativa (Tela 5: 5 nos arrastaveis + linha de temp ao vivo)
//! com `canvas::Cache` puramente vetorial e rotulos nativos externos de eixos e nos.

use crate::state::Message;
use crate::theme;
use crate::widgets::{
    canvas_frame_size_for_bounds, compact_plot_rect, draw_dashed_v_line, draw_h_line, draw_v_line,
    map_to_plot, stroke_polyline_safe, unmap_from_plot, x_axis_labels, y_axis_labels, DashStyle,
};
use iced::event;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{column, container, row, text, Space};
use iced::{Alignment, Element, Length, Point, Rectangle, Renderer, Size, Theme};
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
        let Some(plot) = compact_plot_rect(bounds.size()) else {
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
        let frame_size = canvas_frame_size_for_bounds(bounds);
        let base_geom = self.cache.draw(renderer, frame_size, |frame| {
            frame.fill(
                &Path::rectangle(Point::ORIGIN, bounds.size()),
                theme::BG_APP,
            );

            let Some(plot) = compact_plot_rect(bounds.size()) else {
                return;
            };

            draw_fan_grid(frame, plot);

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
            draw_dashed_v_line(
                frame,
                crit_x,
                plot.y,
                plot.y + plot.height,
                DashStyle {
                    thickness: 1.25,
                    dash: 4.0,
                    gap: 3.0,
                    color: theme::SEMANTIC_ERR,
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
                draw_dashed_v_line(
                    frame,
                    live_x,
                    plot.y,
                    plot.y + plot.height,
                    DashStyle {
                        thickness: 1.5,
                        dash: 5.0,
                        gap: 3.0,
                        color: theme::SEMANTIC_WARN,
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

            if let Some(&first) = pts.first() {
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

                let mut line_pts = Vec::with_capacity(pts.len() + 4);
                line_pts.push(Point::new(plot.x, first.y));
                line_pts.extend_from_slice(&pts);
                if let Some(&last) = pts.last() {
                    line_pts.push(Point::new(crit_x, last.y));
                }
                line_pts.push(Point::new(crit_x, plot.y));
                line_pts.push(Point::new(plot.x + plot.width, plot.y));
                stroke_polyline_safe(frame, &line_pts, 2.0, theme::ACCENT_NV);
            }

            for &pt in &pts {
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
            }

            frame.stroke(
                &Path::rectangle(plot.position(), plot.size()),
                Stroke::default().with_color(theme::BORDER).with_width(1.0),
            );
        });

        let Some(drag_idx) = state.dragging_idx else {
            return vec![base_geom];
        };
        let (Some(plot), Some(p)) = (compact_plot_rect(bounds.size()), self.points.get(drag_idx))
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
        let mut overlay = Frame::new(renderer, frame_size);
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

fn draw_fan_grid(frame: &mut Frame, plot: Rectangle) {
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

        let x = plot.x + plot.width * t;
        draw_v_line(
            frame,
            x,
            plot.y,
            plot.y + plot.height,
            1.0,
            theme::CHART_GRID,
        );
    }
}

/// Compoe `InteractiveFanCurveChart` puramente vetorial com eixos X/Y e tabela
/// compacta dos pontos em widgets `text(...)` nativos (sem texto dentro do `Canvas`).
pub fn view_fan_curve_chart<'a>(
    points: &'a [FanCurvePoint],
    critical_temp_c: u8,
    live_temp_c: Option<u32>,
    live_fan_percent: Option<u8>,
    cache: &'a canvas::Cache,
) -> Element<'a, Message> {
    let chart_h = 265.0;
    let y_w = 38.0;

    let mut y_col = column![].width(Length::Fill).height(Length::Fill);
    for (idx, lbl) in y_axis_labels(0.0, 100.0, "%").into_iter().enumerate() {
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
        .width(Length::Fixed(y_w))
        .height(Length::Fixed(chart_h))
        .padding([4.0, 0.0]);

    let canvas = Canvas::new(InteractiveFanCurveChart {
        points,
        critical_temp_c,
        live_temp_c,
        live_fan_percent,
        cache,
    })
    .width(Length::Fill)
    .height(Length::Fixed(chart_h));

    let mut x_row = row![Space::with_width(Length::Fixed(y_w + 6.0))]
        .align_y(Alignment::Center)
        .width(Length::Fill);
    for (idx, lbl) in x_axis_labels(20.0, 100.0, " C").into_iter().enumerate() {
        if idx > 0 {
            x_row = x_row.push(Space::with_width(Length::Fill));
        }
        x_row = x_row.push(
            text(lbl)
                .font(theme::font_mono())
                .size(theme::TEXT_MICRO)
                .color(theme::TEXT_MUTED),
        );
    }

    let mut nodes_row = row![].spacing(6).width(Length::Fill);
    for (idx, p) in points.iter().enumerate() {
        nodes_row = nodes_row.push(
            container(
                text(format!("#{} {}C / {}%", idx + 1, p.temp_c, p.speed_percent))
                    .font(theme::font_mono())
                    .size(theme::TEXT_MICRO)
                    .color(theme::TEXT_PRIMARY),
            )
            .padding([3.0, 7.0])
            .style(theme::inset_surface_style),
        );
    }

    let legend = row![
        container(Space::new(6.0, 6.0)).style(theme::dot_style(theme::ACCENT_NV)),
        text("Curva")
            .font(theme::font_mono())
            .size(theme::TEXT_MICRO)
            .color(theme::TEXT_SECONDARY),
        container(Space::new(6.0, 6.0)).style(theme::dot_style(theme::SEMANTIC_WARN)),
        text("Ao vivo")
            .font(theme::font_mono())
            .size(theme::TEXT_MICRO)
            .color(theme::TEXT_SECONDARY),
        container(Space::new(6.0, 6.0)).style(theme::dot_style(theme::SEMANTIC_ERR)),
        text(format!("Critica ({critical_temp_c} C)"))
            .font(theme::font_mono())
            .size(theme::TEXT_MICRO)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    column![
        row![y_axis, canvas].spacing(6).width(Length::Fill),
        x_row,
        nodes_row,
        legend,
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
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
