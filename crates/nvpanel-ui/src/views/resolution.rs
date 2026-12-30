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
use nvpanel_core::{
    analyze_edid_capabilities, compute_edid_aware_timing_preview, DisplayModeInfo,
    DisplayScalingCapabilities, GamescopeConfig,
};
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

    let detected_caps = app
        .scaling_capabilities
        .get(&output.name)
        .cloned()
        .or_else(|| {
            app.selected_edid_bytes
                .as_deref()
                .and_then(analyze_edid_capabilities)
                .map(|edid_caps| DisplayScalingCapabilities {
                    output_name: output.name.clone(),
                    kms_scaling_mode_supported: false,
                    kms_scaling_modes: Vec::new(),
                    native_width: edid_caps.native_width,
                    native_height: edid_caps.native_height,
                    max_native_refresh_mhz: edid_caps.max_native_refresh_mhz,
                    max_native_hfreq_hz: edid_caps.max_native_hfreq_hz,
                    max_native_pclk_khz: edid_caps.max_native_pclk_khz,
                    max_non_native_refresh_mhz: edid_caps.max_non_native_refresh_mhz,
                    native_matched_available: edid_caps.native_width > 0
                        && edid_caps.native_height > 0,
                })
        });

    let scaling_card = build_scaling_guidance_card(detected_caps.as_ref(), gs_cmd);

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
        scaling_card,
        text(format!(
            "Escala atual do desktop: {}%",
            output.scale_percent
        ))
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

fn build_scaling_guidance_card<'a>(
    caps: Option<&DisplayScalingCapabilities>,
    gs_cmd: String,
) -> Element<'a, Message> {
    let (badge_label, badge_tone, summary_text, detail_line) = match caps {
        Some(c) if c.kms_scaling_mode_supported => {
            let modes = if c.kms_scaling_modes.is_empty() {
                String::from("suportado")
            } else {
                c.kms_scaling_modes.join(", ")
            };
            (
                "GPU Scaling (KMS)",
                BadgeTone::Success,
                format!(
                    "O conector expoe a propriedade KMS 'scaling mode' ({modes}). Modos customizados DisplayID podem usar escalonamento via KMS com rollback automatico de 15s."
                ),
                format_caps_envelope_line(c),
            )
        }
        Some(c) => (
            "Display Scaling",
            BadgeTone::Accent,
            String::from(
                "Conector sem propriedade KMS 'scaling mode': modos DisplayID usam o scaler fisico do monitor (rollback automatico obrigatorio de 15s). Se o painel nao travar o sinal fisico, use GPU Scaling via Gamescope:",
            ),
            format_caps_envelope_line(c),
        ),
        None => (
            "DisplayID",
            BadgeTone::Accent,
            String::from(
                "Novas resolucoes sao injetadas via DisplayID (nvpanel-daemon) com rollback automatico de 15s. Para GPU Scaling independente do monitor, use Gamescope:",
            ),
            String::new(),
        ),
    };

    let mut content = column![
        row![
            status_badge(badge_label, badge_tone),
            text("Capacidades de Scaling")
                .font(theme::font_ui_semibold())
                .size(theme::TEXT_BODY)
                .color(theme::TEXT_PRIMARY),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text(summary_text)
            .font(theme::font_ui())
            .size(theme::TEXT_LABEL)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(8)
    .width(Length::Fill);

    if !detail_line.is_empty() {
        content = content.push(
            text(detail_line)
                .font(theme::font_mono())
                .size(theme::TEXT_MICRO)
                .color(theme::TEXT_MUTED),
        );
    }

    content = content
        .push(
            container(
                text(gs_cmd.clone())
                    .font(theme::font_mono())
                    .size(theme::TEXT_MICRO)
                    .color(theme::TEXT_PRIMARY),
            )
            .padding(8)
            .width(Length::Fill)
            .style(theme::app_bg_style),
        )
        .push(
            button(
                text("Copiar comando Gamescope")
                    .font(theme::font_ui_medium())
                    .size(theme::TEXT_LABEL),
            )
            .padding([5.0, 10.0])
            .width(Length::Fill)
            .style(theme::secondary_button_style)
            .on_press(Message::CopyGamescopeCommand(gs_cmd)),
        );

    container(content)
        .padding(12)
        .width(Length::Fill)
        .style(theme::inset_surface_style)
        .into()
}

fn format_caps_envelope_line(c: &DisplayScalingCapabilities) -> String {
    let mut parts = Vec::new();
    if c.native_width > 0 && c.native_height > 0 {
        parts.push(format!(
            "Nativo: {}x{}@{:.1} Hz (H max {:.1} kHz)",
            c.native_width,
            c.native_height,
            f64::from(c.max_native_refresh_mhz) / 1000.0,
            f64::from(c.max_native_hfreq_hz) / 1000.0,
        ));
    }
    if c.max_non_native_refresh_mhz > 0 {
        parts.push(format!(
            "EDID nao-nativo max: {:.1} Hz",
            f64::from(c.max_non_native_refresh_mhz) / 1000.0
        ));
    }
    parts.join(" | ")
}

fn build_cvt_edid_preview<'a>(
    app: &'a NvPanelApp,
    output_name: &str,
    preferred_res: Option<(u32, u32)>,
) -> (Element<'a, Message>, bool) {
    match app.custom_mode_form.build_request(output_name) {
        Ok(req) => match compute_edid_aware_timing_preview(
            app.selected_edid_bytes.as_deref(),
            req.width,
            req.height,
            req.refresh_mhz,
            req.timing,
        ) {
            Ok(preview) => {
                let mut lines = column![text(format!(
                    "Timing ({}): {}x{} total | pclk {:.2} MHz | H {:.1} kHz | V {:.3} Hz",
                    req.timing.as_config_str(),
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
                            let kms_gpu = app
                                .scaling_capabilities
                                .get(output_name)
                                .is_some_and(|c| c.kms_scaling_mode_supported);
                            let note = if kms_gpu {
                                "Nota: o conector suporta GPU Scaling via KMS; ao aplicar, o rollback automatico de 15s permanece ativo ate confirmacao."
                            } else {
                                "Nota Display Scaling: o sinal vai direto ao scaler fisico do monitor (rollback automatico de 15s). Prefira Native-Matched ou use Gamescope se o painel nao sincronizar."
                            };
                            lines = lines.push(
                                text(note)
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
