//! Tela 6: Mudar Resolucao (diagrama do monitor + 2/3 lista/form CVT+EDID + 1/3 refresh/escala).

use crate::app::NvPanelApp;
use crate::state::{
    evaluate_custom_mode_edid, sort_display_modes, Message, ServiceStatus, TimingChoice,
};
use crate::theme::{self, BadgeTone};
use crate::views::{offline_service_banner, section_card, status_badge};
use crate::widgets::view_monitors_section;
use iced::widget::{button, column, container, pick_list, row, text, text_input, Space};
use iced::{Alignment, Element, Length};
use nvpanel_core::{compute_cvt_timing, DisplayModeInfo, GamescopeConfig};
use std::collections::BTreeSet;

pub fn view(app: &NvPanelApp) -> Element<'_, Message> {
    if let ServiceStatus::Offline(err) = &app.kde_status {
        return offline_service_banner(
            "Agente KDE (org.nvpanel.Kde) indisponivel",
            err,
            "Verifique `systemctl --user status nvpanel-kde.service` para controlar resolucoes.",
            Message::ReconnectKde,
        );
    }

    if app.outputs.is_empty() {
        return section_card(
            "Nenhuma saida detectada",
            text("Aguardando leitura das saidas de video via kscreen-doctor.")
                .size(theme::TEXT_BODY)
                .color(theme::TEXT_SECONDARY),
        );
    }

    // 1. Diagrama visual cacheado + cards dos monitores
    let monitors_section = view_monitors_section(app);

    let Some(output) = app
        .selected_output
        .as_deref()
        .and_then(|name| app.outputs.iter().find(|o| o.name == name))
        .or_else(|| app.outputs.first())
    else {
        return section_card("Saida invalida", text("Selecione uma saida."));
    };

    let ordered_modes = sort_display_modes(&output.modes);
    let selected_id = if !app.staged.display.selected_mode_id.is_empty() {
        app.staged.display.selected_mode_id.as_str()
    } else {
        output.current_mode_id.as_str()
    };

    let preferred_res = ordered_modes
        .iter()
        .find(|m| m.is_preferred)
        .or_else(|| ordered_modes.iter().find(|m| m.is_current))
        .map(|m| (m.width, m.height));

    // 2/3 Lista de resolucoes + form inline
    let custom_indices = custom_mode_indices(&ordered_modes);
    let mut mode_list = column![].spacing(4).width(Length::Fill);
    for (mode, custom_idx) in ordered_modes.iter().zip(custom_indices) {
        let is_selected = mode.id == selected_id;
        let mut flags = Vec::new();
        if mode.is_current {
            flags.push("atual");
        }
        if mode.is_preferred {
            flags.push("nativo");
        }
        if mode.is_custom {
            flags.push("custom");
        }
        let flag_str = if flags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", flags.join(", "))
        };
        let label = format!(
            "{}x{} @ {:.3} Hz{flag_str}",
            mode.width,
            mode.height,
            f64::from(mode.refresh_mhz) / 1000.0
        );
        let select_btn = button(
            row![
                text(label).font(theme::font_mono()).size(theme::TEXT_BODY),
                Space::with_width(Length::Fill),
                text(format!("#{}", mode.id))
                    .font(theme::font_mono())
                    .size(theme::TEXT_MICRO)
                    .color(theme::TEXT_MUTED),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([6.0, 10.0])
        .width(Length::Fill)
        .style(theme::selectable_row_style(is_selected))
        .on_press(Message::SelectMode(mode.id.clone()));

        if let Some(idx) = custom_idx {
            let can_remove = !app.busy_action && !mode.is_current;
            mode_list = mode_list.push(
                row![
                    select_btn,
                    button(
                        text("Remover")
                            .font(theme::font_ui_medium())
                            .size(theme::TEXT_MICRO),
                    )
                    .padding([6.0, 10.0])
                    .style(theme::secondary_button_style)
                    .on_press_maybe(can_remove.then_some(Message::RemoveCustomMode(idx))),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            );
        } else {
            mode_list = mode_list.push(select_btn);
        }
    }

    let mut left_col = column![row![
        button(
            text(if app.custom_mode_form.expanded {
                "- Fechar Resolucao Personalizada"
            } else {
                "+ Criar Resolucao Personalizada"
            })
            .font(theme::font_ui_medium())
            .size(theme::TEXT_BODY),
        )
        .padding([5.0, 12.0])
        .style(theme::secondary_button_style)
        .on_press(Message::ToggleCustomModeForm),
        Space::with_width(Length::Fill),
        text(format!("{} modos disponiveis", ordered_modes.len()))
            .font(theme::font_mono())
            .size(theme::TEXT_MICRO)
            .color(theme::TEXT_MUTED),
    ]
    .align_y(Alignment::Center),]
    .spacing(10)
    .width(Length::Fill);

    if app.custom_mode_form.expanded {
        let (preview_box, can_add_custom_mode) =
            build_cvt_edid_preview(app, &output.name, preferred_res);
        left_col = left_col.push(
            container(
                column![
                    row![
                        column![
                            text("Largura")
                                .size(theme::TEXT_MICRO)
                                .color(theme::TEXT_MUTED),
                            text_input("1280", &app.custom_mode_form.width)
                                .on_input(Message::CustomWidthChanged)
                                .font(theme::font_mono())
                                .size(theme::TEXT_BODY)
                                .padding(6)
                                .style(theme::text_input_style),
                        ]
                        .spacing(3)
                        .width(Length::FillPortion(1)),
                        column![
                            text("Altura")
                                .size(theme::TEXT_MICRO)
                                .color(theme::TEXT_MUTED),
                            text_input("1024", &app.custom_mode_form.height)
                                .on_input(Message::CustomHeightChanged)
                                .font(theme::font_mono())
                                .size(theme::TEXT_BODY)
                                .padding(6)
                                .style(theme::text_input_style),
                        ]
                        .spacing(3)
                        .width(Length::FillPortion(1)),
                        column![
                            text("Taxa (Hz)")
                                .size(theme::TEXT_MICRO)
                                .color(theme::TEXT_MUTED),
                            text_input("144", &app.custom_mode_form.refresh_hz)
                                .on_input(Message::CustomRefreshChanged)
                                .font(theme::font_mono())
                                .size(theme::TEXT_BODY)
                                .padding(6)
                                .style(theme::text_input_style),
                        ]
                        .spacing(3)
                        .width(Length::FillPortion(1)),
                        column![
                            text("Timing CVT")
                                .size(theme::TEXT_MICRO)
                                .color(theme::TEXT_MUTED),
                            pick_list(
                                &TimingChoice::ALL[..],
                                Some(app.custom_mode_form.timing),
                                Message::CustomTimingSelected,
                            )
                            .text_size(theme::TEXT_LABEL)
                            .padding(6)
                            .width(Length::Fill)
                            .style(theme::pick_list_style)
                            .menu_style(theme::pick_list_menu_style),
                        ]
                        .spacing(3)
                        .width(Length::FillPortion(2)),
                    ]
                    .spacing(8)
                    .width(Length::Fill),
                    preview_box,
                    row![
                        Space::with_width(Length::Fill),
                        button(
                            text("Adicionar no KWin")
                                .font(theme::font_ui_semibold())
                                .size(theme::TEXT_BODY),
                        )
                        .padding([6.0, 14.0])
                        .style(theme::primary_button_style)
                        .on_press_maybe(
                            (!app.busy_action && can_add_custom_mode)
                                .then_some(Message::AddCustomMode)
                        ),
                    ],
                ]
                .spacing(10)
                .width(Length::Fill),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::inset_surface_style),
        );
    }

    left_col = left_col.push(
        iced::widget::scrollable(mode_list)
            .height(Length::Fixed(280.0))
            .width(Length::Fill)
            .style(theme::scrollable_style),
    );

    // 1/3 Refresh Rate + Escala honesta no Wayland
    let sel_mode = ordered_modes.iter().find(|m| m.id == selected_id);
    let mut refresh_options = Vec::new();
    let mut seen_hz = BTreeSet::new();
    let mut current_refresh_label = None;
    if let Some(sel) = sel_mode {
        for m in &ordered_modes {
            if m.width == sel.width && m.height == sel.height {
                let lbl = format!("{:.3} Hz", f64::from(m.refresh_mhz) / 1000.0);
                if seen_hz.insert(lbl.clone()) {
                    refresh_options.push(lbl.clone());
                }
                if m.id == sel.id {
                    current_refresh_label = Some(lbl);
                }
            }
        }
    }

    let gs_cmd = build_resolution_gamescope_command(
        &app.custom_mode_form,
        &output.name,
        sel_mode.copied(),
        preferred_res,
    );

    let right_col = column![
        column![
            text("Taxa de Atualizacao")
                .font(theme::font_ui_medium())
                .size(theme::TEXT_BODY)
                .color(theme::TEXT_PRIMARY),
            pick_list(
                refresh_options,
                current_refresh_label,
                Message::SelectRefreshForCurrentRes,
            )
            .text_size(theme::TEXT_BODY)
            .padding(6)
            .width(Length::Fill)
            .style(theme::pick_list_style)
            .menu_style(theme::pick_list_menu_style),
        ]
        .spacing(6),
        container(
            column![
                row![
                    status_badge("Wayland", BadgeTone::Warning),
                    text("Escala no Wayland")
                        .font(theme::font_ui_semibold())
                        .size(theme::TEXT_BODY)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text("O driver nvidia-drm 580xx com KWin 6 nao expoe 'scaling mode' (Full/Stretch) nativo para saidas DRM e pode rejeitar modos customizados escalados. Para resolucoes esticadas em jogos, use Gamescope:")
                    .font(theme::font_ui())
                    .size(theme::TEXT_LABEL)
                    .color(theme::TEXT_SECONDARY),
                container(
                    text(gs_cmd.clone())
                        .font(theme::font_mono())
                        .size(theme::TEXT_MICRO)
                        .color(theme::TEXT_PRIMARY),
                )
                .padding(8)
                .width(Length::Fill)
                .style(theme::app_bg_style),
                button(
                    text("Copiar comando Gamescope")
                        .font(theme::font_ui_medium())
                        .size(theme::TEXT_LABEL),
                )
                .padding([5.0, 10.0])
                .width(Length::Fill)
                .style(theme::secondary_button_style)
                .on_press(Message::CopyGamescopeCommand(gs_cmd)),
            ]
            .spacing(8)
            .width(Length::Fill),
        )
        .padding(12)
        .width(Length::Fill)
        .style(theme::inset_surface_style),
        text(format!("Escala atual do desktop: {}%", output.scale_percent))
            .font(theme::font_mono())
            .size(theme::TEXT_MICRO)
            .color(theme::TEXT_MUTED),
    ]
    .spacing(12)
    .width(Length::Fill);

    let main_grid = row![
        container(section_card("Resolucoes e Modos Customizados", left_col))
            .width(Length::FillPortion(2)),
        container(section_card("Taxa e Escala", right_col)).width(Length::FillPortion(1)),
    ]
    .spacing(12)
    .width(Length::Fill);

    column![
        section_card("Monitores Conectados", monitors_section),
        main_grid,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}

fn build_resolution_gamescope_command(
    custom_form: &crate::state::CustomModeForm,
    output_name: &str,
    sel_mode: Option<&DisplayModeInfo>,
    preferred_res: Option<(u32, u32)>,
) -> String {
    let (output_width, output_height) = preferred_res
        .filter(|(w, h)| *w > 0 && *h > 0)
        .unwrap_or((1920, 1080));
    let custom_dims = if custom_form.expanded {
        custom_form.build_request(output_name).ok().map(|req| {
            let hz = ((u64::from(req.refresh_mhz) + 500) / 1000) as u32;
            (req.width, req.height, hz)
        })
    } else {
        None
    };
    let (width, height, refresh_hz) = custom_dims.unwrap_or_else(|| {
        (
            sel_mode.map(|m| m.width).unwrap_or(1280),
            sel_mode.map(|m| m.height).unwrap_or(1024),
            sel_mode
                .map(|m| ((u64::from(m.refresh_mhz) + 500) / 1000) as u32)
                .unwrap_or(180),
        )
    });
    GamescopeConfig {
        enabled: true,
        width,
        height,
        output_width,
        output_height,
        refresh_hz,
        stretch: true,
    }
    .format_command("%command%")
    .unwrap_or_else(|_| {
        format!(
            "gamescope -w 1280 -h 1024 -W {output_width} -H {output_height} -S stretch -r 180 -- %command%"
        )
    })
}

/// Mapeia cada modo ordenado por `mode.id` numerico para seu indice 0-based
/// na lista `Custom modes:` do `kscreen-doctor` (ex.: `#30 -> Some(0)`, `#31 -> Some(1)`).
pub(crate) fn custom_mode_indices(ordered_modes: &[&DisplayModeInfo]) -> Vec<Option<u32>> {
    let mut next_idx: u32 = 0;
    ordered_modes
        .iter()
        .map(|mode| {
            if mode.is_custom {
                let idx = next_idx;
                next_idx = next_idx.saturating_add(1);
                Some(idx)
            } else {
                None
            }
        })
        .collect()
}

fn build_cvt_edid_preview<'a>(
    app: &'a NvPanelApp,
    output_name: &str,
    preferred_res: Option<(u32, u32)>,
) -> (Element<'a, Message>, bool) {
    match app.custom_mode_form.build_request(output_name) {
        Ok(req) => match compute_cvt_timing(req.width, req.height, req.refresh_mhz, req.timing) {
            Ok(preview) => {
                let mut lines = column![text(format!(
                    "CVT: {}x{} total | pclk {:.2} MHz | H {:.1} kHz | V {:.3} Hz",
                    preview.h_total,
                    preview.v_total,
                    preview.pixel_clock_khz as f64 / 1000.0,
                    f64::from(preview.horizontal_freq_hz) / 1000.0,
                    f64::from(preview.actual_refresh_mhz) / 1000.0,
                ))
                .font(theme::font_mono())
                .size(theme::TEXT_MICRO)
                .color(theme::TEXT_SECONDARY),]
                .spacing(4);

                let mut edid_ok = true;
                if let Some(ref limits) = app.selected_edid_limits {
                    match evaluate_custom_mode_edid(&req, &preview, limits) {
                        Err(warn_msg) => {
                            edid_ok = false;
                            lines = lines.push(
                                text(warn_msg)
                                    .font(theme::font_mono())
                                    .size(theme::TEXT_MICRO)
                                    .color(theme::SEMANTIC_WARN),
                            );
                        }
                        Ok(()) => {
                            let h_desc =
                                if limits.min_h_khz > 0 && limits.min_h_khz < limits.max_h_khz {
                                    format!("H {}..{} kHz", limits.min_h_khz, limits.max_h_khz)
                                } else if limits.max_h_khz > 0 {
                                    format!("H max {} kHz", limits.max_h_khz)
                                } else {
                                    String::from("H N/D")
                                };
                            let v_desc = if limits.min_v_hz > 0 && limits.max_v_hz > 0 {
                                format!("V {}..{} Hz", limits.min_v_hz, limits.max_v_hz)
                            } else if limits.max_v_hz > 0 {
                                format!("V max {} Hz", limits.max_v_hz)
                            } else {
                                String::from("V N/D")
                            };
                            let pclk_desc = if limits.max_pclk_mhz > 0 {
                                format!("PClk max {} MHz", limits.max_pclk_mhz)
                            } else {
                                String::from("PClk N/D")
                            };
                            lines = lines.push(
                                text(format!(
                                    "EDID OK: dentro dos limites ({v_desc}, {h_desc}, {pclk_desc})."
                                ))
                                .font(theme::font_mono())
                                .size(theme::TEXT_MICRO)
                                .color(theme::SEMANTIC_OK),
                            );
                        }
                    }
                }

                if edid_ok {
                    if let Some((nat_w, nat_h)) = preferred_res {
                        if req.width != nat_w || req.height != nat_h {
                            lines = lines.push(
                                text("Nota Wayland: mesmo dentro do EDID, KWin 6 + nvidia-drm 580xx pode rejeitar resolucoes customizadas fora da nativa ao aplicar; nesse caso, use Gamescope ao lado.")
                                    .font(theme::font_ui())
                                    .size(theme::TEXT_MICRO)
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    }
                }
                (lines.into(), edid_ok)
            }
            Err(err) => (
                text(format!("Erro CVT: {err}"))
                    .font(theme::font_mono())
                    .size(theme::TEXT_MICRO)
                    .color(theme::SEMANTIC_ERR)
                    .into(),
                false,
            ),
        },
        Err(err) => (
            text(err)
                .font(theme::font_mono())
                .size(theme::TEXT_MICRO)
                .color(theme::SEMANTIC_ERR)
                .into(),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_mode_indices_maps_only_custom_modes_sequentially() {
        let modes = vec![
            DisplayModeInfo {
                id: String::from("1"),
                width: 1920,
                height: 1080,
                refresh_mhz: 60_000,
                is_current: false,
                is_preferred: true,
                is_custom: false,
            },
            DisplayModeInfo {
                id: String::from("30"),
                width: 1280,
                height: 1080,
                refresh_mhz: 179_801,
                is_current: false,
                is_preferred: false,
                is_custom: true,
            },
            DisplayModeInfo {
                id: String::from("31"),
                width: 1280,
                height: 1080,
                refresh_mhz: 169_908,
                is_current: false,
                is_preferred: false,
                is_custom: true,
            },
        ];
        let ordered = sort_display_modes(&modes);
        assert_eq!(custom_mode_indices(&ordered), vec![None, Some(0), Some(1)]);
    }

    #[test]
    fn resolution_gamescope_command_uses_native_output_and_reflects_expanded_custom_inputs() {
        let mut form = crate::state::CustomModeForm {
            expanded: false,
            width: String::from("1280"),
            height: String::from("1080"),
            refresh_hz: String::from("170"),
            timing: TimingChoice::Reduced,
        };
        let sel = DisplayModeInfo {
            id: String::from("2"),
            width: 1920,
            height: 1080,
            refresh_mhz: 179_999,
            is_current: true,
            is_preferred: false,
            is_custom: false,
        };

        let closed =
            build_resolution_gamescope_command(&form, "DP-1", Some(&sel), Some((2560, 1440)));
        assert_eq!(
            closed,
            "gamescope -w 1920 -h 1080 -W 2560 -H 1440 -S stretch -r 180 -- %command%"
        );

        form.expanded = true;
        let open =
            build_resolution_gamescope_command(&form, "DP-1", Some(&sel), Some((1920, 1080)));
        assert_eq!(
            open,
            "gamescope -w 1280 -h 1080 -W 1920 -H 1080 -S stretch -r 170 -- %command%"
        );
    }
}
