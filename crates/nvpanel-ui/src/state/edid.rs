//! Leitura informativa e validacao de limites EDID em `/sys/class/drm/*/edid` para preview CVT.

use nvpanel_core::{
    max_cvt_refresh_mhz_for_limits, CustomModeRequest, CvtTimingPreview, TimingStandard,
};
use std::path::Path;
use tracing::{debug, warn};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdidLimitsUi {
    pub max_v_hz: u32,
    pub min_v_hz: u32,
    pub min_h_khz: u32,
    pub max_h_khz: u32,
    pub max_pclk_mhz: u32,
}

pub fn read_output_edid_bytes(output_name: &str) -> Option<Vec<u8>> {
    let drm_dir = Path::new("/sys/class/drm");
    let entries = match std::fs::read_dir(drm_dir) {
        Ok(entries) => entries,
        Err(err) => {
            warn!(error = %err, path = %drm_dir.display(), "falha ao listar /sys/class/drm para leitura de EDID");
            return None;
        }
    };

    let suffix = format!("-{output_name}");
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(err) => {
                debug!(error = %err, "entrada ilegivel em /sys/class/drm");
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") || !name.ends_with(&suffix) {
            continue;
        }
        let edid_path = entry.path().join("edid");
        match std::fs::read(&edid_path) {
            Ok(bytes) if bytes.len() >= 128 => return Some(bytes),
            Ok(bytes) => {
                debug!(
                    output = output_name,
                    path = %edid_path.display(),
                    bytes = bytes.len(),
                    "arquivo EDID vazio ou incompleto; verificando outros cards DRM"
                );
            }
            Err(err) => {
                warn!(
                    error = %err,
                    output = output_name,
                    path = %edid_path.display(),
                    "falha ao ler arquivo EDID da saida; verificando outros cards DRM"
                );
            }
        }
    }

    debug!(
        output = output_name,
        "nenhum conector /sys/class/drm encontrado para a saida"
    );
    None
}

pub fn read_output_edid_limits(output_name: &str) -> Option<EdidLimitsUi> {
    let edid_bytes = read_output_edid_bytes(output_name)?;
    let parsed = parse_edid_range_limits_simple(&edid_bytes);
    if parsed.is_none() {
        debug!(
            output = output_name,
            bytes = edid_bytes.len(),
            "EDID sem descritor 0xFD de limites de faixa"
        );
    }
    parsed
}

pub fn parse_edid_range_limits_simple(edid: &[u8]) -> Option<EdidLimitsUi> {
    if edid.len() < 128 || edid[0..8] != [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00] {
        return None;
    }
    for slot in 0..4 {
        let off = 54 + slot * 18;
        let desc = edid.get(off..off + 18)?;
        if desc[0] == 0 && desc[1] == 0 && desc[2] == 0 && desc[3] == 0xFD {
            let flags = desc[4];
            let min_v = u32::from(desc[5]) + if (flags & 0x01) != 0 { 255 } else { 0 };
            let max_v = u32::from(desc[6]) + if (flags & 0x02) != 0 { 255 } else { 0 };
            let min_h = u32::from(desc[7]) + if (flags & 0x04) != 0 { 255 } else { 0 };
            let max_h = u32::from(desc[8]) + if (flags & 0x08) != 0 { 255 } else { 0 };
            let max_pclk = u32::from(desc[9]).saturating_mul(10);
            if max_v == 0 && max_h == 0 && max_pclk == 0 {
                return None;
            }
            return Some(EdidLimitsUi {
                min_v_hz: min_v,
                max_v_hz: max_v,
                min_h_khz: min_h,
                max_h_khz: max_h,
                max_pclk_mhz: max_pclk,
            });
        }
    }
    None
}

/// Valida um modo customizado (CVT ja calculado) contra os limites EDID do monitor,
/// alinhado a `nvpanel-kde::edid::validate_custom_mode_against_edid`.
pub fn evaluate_custom_mode_edid(
    req: &CustomModeRequest,
    preview: &CvtTimingPreview,
    limits: &EdidLimitsUi,
) -> Result<(), String> {
    let min_v_mhz = limits.min_v_hz.saturating_mul(1000);
    let max_v_mhz = limits.max_v_hz.saturating_mul(1000);
    let min_h_hz = limits.min_h_khz.saturating_mul(1000);
    let max_h_hz = limits.max_h_khz.saturating_mul(1000);
    let max_pclk_khz = u64::from(limits.max_pclk_mhz).saturating_mul(1000);

    let min_v_exceeded = limits.min_v_hz > 0 && req.refresh_mhz < min_v_mhz;
    let max_v_exceeded = limits.max_v_hz > 0 && req.refresh_mhz > max_v_mhz;
    // Alguns monitores reportam faixa degenerada (minH == maxH) no descritor 0xFD;
    // so valida limite inferior H quando min_h < max_h.
    let min_h_exceeded = limits.min_h_khz > 0
        && limits.min_h_khz < limits.max_h_khz
        && preview.horizontal_freq_hz < min_h_hz;
    let max_h_exceeded = limits.max_h_khz > 0 && preview.horizontal_freq_hz > max_h_hz;
    let pclk_exceeded = limits.max_pclk_mhz > 0 && preview.pixel_clock_khz > max_pclk_khz;

    if !min_v_exceeded && !max_v_exceeded && !min_h_exceeded && !max_h_exceeded && !pclk_exceeded {
        return Ok(());
    }

    let mut reasons = Vec::new();
    if min_v_exceeded {
        reasons.push(format!(
            "V-freq {:.3} Hz < minimo {} Hz",
            f64::from(req.refresh_mhz) / 1000.0,
            limits.min_v_hz
        ));
    }
    if max_v_exceeded {
        reasons.push(format!(
            "V-freq {:.3} Hz > limite {} Hz",
            f64::from(req.refresh_mhz) / 1000.0,
            limits.max_v_hz
        ));
    }
    if min_h_exceeded {
        reasons.push(format!(
            "H-freq {:.3} kHz < minimo {} kHz",
            f64::from(preview.horizontal_freq_hz) / 1000.0,
            limits.min_h_khz
        ));
    }
    if max_h_exceeded {
        reasons.push(format!(
            "H-freq {:.3} kHz > limite {} kHz",
            f64::from(preview.horizontal_freq_hz) / 1000.0,
            limits.max_h_khz
        ));
    }
    if pclk_exceeded {
        reasons.push(format!(
            "Pixel Clock {:.2} MHz > limite {} MHz",
            preview.pixel_clock_khz as f64 / 1000.0,
            limits.max_pclk_mhz
        ));
    }

    let suggestion = if max_v_exceeded || max_h_exceeded || pclk_exceeded {
        max_cvt_refresh_mhz_for_limits(
            req.width,
            req.height,
            TimingStandard::Reduced,
            max_h_hz,
            if limits.max_v_hz > 0 {
                limits.max_v_hz
            } else {
                540
            },
            max_pclk_khz,
        )
        .map(|mhz| {
            format!(
                " Maior taxa compativel estimada em CVT-RB: {} Hz.",
                mhz / 1000
            )
        })
        .unwrap_or_default()
    } else {
        String::new()
    };

    Err(format!(
        "AVISO EDID: excede limites de {} ({}).{suggestion}",
        req.output_name,
        reasons.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvpanel_core::compute_cvt_timing;

    #[test]
    fn parses_valid_edid_range_descriptor_and_rejects_short_header() {
        assert!(parse_edid_range_limits_simple(&[]).is_none());
        let mut edid = vec![0u8; 128];
        edid[0..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        let off = 54;
        edid[off + 3] = 0xFD;
        edid[off + 4] = 0x00;
        edid[off + 5] = 48;
        edid[off + 6] = 180;
        edid[off + 7] = 100;
        edid[off + 8] = 210;
        edid[off + 9] = 45;
        let parsed = parse_edid_range_limits_simple(&edid);
        assert_eq!(
            parsed,
            Some(EdidLimitsUi {
                min_v_hz: 48,
                max_v_hz: 180,
                min_h_khz: 100,
                max_h_khz: 210,
                max_pclk_mhz: 450,
            })
        );

        // Descritor 0xFD totalmente zerado deve ser ignorado.
        let mut zero_edid = vec![0u8; 128];
        zero_edid[0..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        zero_edid[54 + 3] = 0xFD;
        assert!(parse_edid_range_limits_simple(&zero_edid).is_none());
    }

    #[test]
    fn evaluate_custom_mode_edid_validates_min_v_max_v_min_h_max_h_and_pclk() {
        let philips = EdidLimitsUi {
            min_v_hz: 48,
            max_v_hz: 180,
            min_h_khz: 200,
            max_h_khz: 200,
            max_pclk_mhz: 600,
        };

        // Abaixo de min_v_hz (30 Hz < 48 Hz) deve rejeitar sem sugerir taxa maxima.
        let low_v = CustomModeRequest {
            output_name: String::from("DP-1"),
            width: 1920,
            height: 1080,
            refresh_mhz: 30_000,
            timing: TimingStandard::Reduced,
        };
        let low_v_prev =
            compute_cvt_timing(low_v.width, low_v.height, low_v.refresh_mhz, low_v.timing).unwrap();
        let err_low_v = evaluate_custom_mode_edid(&low_v, &low_v_prev, &philips).unwrap_err();
        assert!(err_low_v.contains("< minimo 48 Hz"), "erro: {err_low_v}");
        assert!(!err_low_v.contains("Maior taxa compativel"));

        // Acima de max_v_hz (185 Hz > 180 Hz) mesmo com H/PClk baixos deve rejeitar.
        let high_v = CustomModeRequest {
            output_name: String::from("DP-1"),
            width: 800,
            height: 600,
            refresh_mhz: 185_000,
            timing: TimingStandard::Reduced,
        };
        let high_v_prev = compute_cvt_timing(
            high_v.width,
            high_v.height,
            high_v.refresh_mhz,
            high_v.timing,
        )
        .unwrap();
        let err_high_v = evaluate_custom_mode_edid(&high_v, &high_v_prev, &philips).unwrap_err();
        assert!(err_high_v.contains("> limite 180 Hz"), "erro: {err_high_v}");
        assert!(err_high_v.contains("180 Hz"));

        // 1280x1080 @ 179 Hz CVT-RB (210.59 kHz > 200 kHz no Philips) deve avisar e sugerir 170 Hz.
        let mode_179 = CustomModeRequest {
            output_name: String::from("DP-1"),
            width: 1280,
            height: 1080,
            refresh_mhz: 179_000,
            timing: TimingStandard::Reduced,
        };
        let prev_179 = compute_cvt_timing(
            mode_179.width,
            mode_179.height,
            mode_179.refresh_mhz,
            mode_179.timing,
        )
        .unwrap();
        let err_179 = evaluate_custom_mode_edid(&mode_179, &prev_179, &philips).unwrap_err();
        assert!(err_179.contains("> limite 200 kHz"), "erro: {err_179}");
        assert!(err_179.contains("170 Hz"), "erro: {err_179}");

        // Min/Max H degenerados (200..200) nao devem rejeitar 1920x1080 @ 60 Hz;
        // mas min_h < max_h (100..200) deve rejeitar H-freq abaixo de 100 kHz.
        let mode_60 = CustomModeRequest {
            output_name: String::from("DP-1"),
            width: 1920,
            height: 1080,
            refresh_mhz: 60_000,
            timing: TimingStandard::Reduced,
        };
        let prev_60 = compute_cvt_timing(
            mode_60.width,
            mode_60.height,
            mode_60.refresh_mhz,
            mode_60.timing,
        )
        .unwrap();
        assert!(evaluate_custom_mode_edid(&mode_60, &prev_60, &philips).is_ok());

        let strict_h = EdidLimitsUi {
            min_h_khz: 100,
            ..philips.clone()
        };
        let err_low_h = evaluate_custom_mode_edid(&mode_60, &prev_60, &strict_h).unwrap_err();
        assert!(err_low_h.contains("< minimo 100 kHz"), "erro: {err_low_h}");

        // Limite zerado (nao declarado no EDID) nao deve gerar falso positivo.
        let partial_limits = EdidLimitsUi {
            min_v_hz: 0,
            max_v_hz: 180,
            min_h_khz: 0,
            max_h_khz: 0,
            max_pclk_mhz: 0,
        };
        assert!(evaluate_custom_mode_edid(&mode_179, &prev_179, &partial_limits).is_ok());
    }
}
