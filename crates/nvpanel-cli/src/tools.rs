//! Subcomandos puros somente leitura de apoio (`cvt` e `recovery-guide`).
//!
//! Nao usam D-Bus, nao acessam disco do sistema e nao escrevem em hardware.

use anyhow::{bail, Context, Result};
use nvpanel_core::{
    bootloader_recovery_guide, compute_cvt_timing, parse_hz_to_mhz, CvtTimingPreview,
    GamescopeConfig, TimingStandard,
};

const CVT_USAGE: &str =
    "uso: nvpanel-cli cvt <width> <height> <refresh_hz> [--timing native|cvt-rb2|reduced|full]";
const GAMESCOPE_USAGE: &str =
    "uso: nvpanel-cli gamescope <w> <h> <out_w> <out_h> <hz> [--no-stretch] [-- <cmd...>]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamescopeCliAction {
    Help,
    Format {
        config: GamescopeConfig,
        command_parts: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvtCliAction {
    Help,
    Compute {
        width: u32,
        height: u32,
        refresh_mhz: u32,
        timing: TimingStandard,
    },
}

fn parse_timing(raw: &str) -> Result<TimingStandard> {
    TimingStandard::from_config_str(raw).ok_or_else(|| {
        anyhow::anyhow!("timing invalido '{raw}': use 'native', 'cvt-rb2', 'reduced' ou 'full'")
    })
}

pub fn parse_cvt_args(args: &[String]) -> Result<CvtCliAction> {
    if matches!(
        args.first().map(String::as_str),
        Some("--help") | Some("-h") | Some("help")
    ) {
        return Ok(CvtCliAction::Help);
    }

    if args.len() < 3 {
        bail!("{CVT_USAGE}");
    }

    let width: u32 = args[0]
        .parse()
        .with_context(|| format!("largura invalida: '{}'", args[0]))?;
    let height: u32 = args[1]
        .parse()
        .with_context(|| format!("altura invalida: '{}'", args[1]))?;
    let refresh_mhz =
        parse_hz_to_mhz(&args[2]).map_err(|err| anyhow::anyhow!("refresh invalido: {err}"))?;

    let timing = match &args[3..] {
        [] => TimingStandard::ReducedV2,
        [flag, val] if flag == "--timing" => parse_timing(val)?,
        [single] if single.starts_with("--timing=") => parse_timing(&single["--timing=".len()..])?,
        _ => bail!("{CVT_USAGE}"),
    };

    Ok(CvtCliAction::Compute {
        width,
        height,
        refresh_mhz,
        timing,
    })
}

pub fn format_cvt_preview(preview: &CvtTimingPreview) -> String {
    let standard = match preview.timing {
        TimingStandard::Reduced => "CVT-RB v1 (reduced)",
        TimingStandard::Full => "CVT 1.2 (full)",
        TimingStandard::ReducedV2 => "CVT-RB v2 (cvt-rb2)",
        TimingStandard::NativeMatched => "Native-Matched (fallback CVT-RB v2 sem EDID)",
    };

    [
        String::from("=== Preview de Timings CVT (Informativo) ==="),
        format!(
            "Modo solicitado:  {}x{} @ {:.3} Hz",
            preview.width,
            preview.height,
            f64::from(preview.refresh_mhz) / 1000.0
        ),
        format!("Padrao:           {standard}"),
        format!(
            "Pixel Clock:      {:.3} MHz ({} kHz)",
            preview.pixel_clock_khz as f64 / 1000.0,
            preview.pixel_clock_khz
        ),
        format!(
            "Freq. Horizontal: {:.3} kHz ({} Hz)",
            f64::from(preview.horizontal_freq_hz) / 1000.0,
            preview.horizontal_freq_hz
        ),
        format!(
            "Refresh efetivo:  {:.3} Hz",
            f64::from(preview.actual_refresh_mhz) / 1000.0
        ),
        format!(
            "H Total / Blank:  {} / {} px",
            preview.h_total, preview.h_blank
        ),
        format!(
            "V Total / Blank:  {} / {} linhas",
            preview.v_total, preview.v_blank
        ),
        format!(
            "Bandwidth RGB 8b: {:.2} Gbps ({} Mbps)",
            preview.bandwidth_rgb8_mbps as f64 / 1000.0,
            preview.bandwidth_rgb8_mbps
        ),
        format!(
            "Bandwidth RGB10b: {:.2} Gbps ({} Mbps)",
            preview.bandwidth_rgb10_mbps as f64 / 1000.0,
            preview.bandwidth_rgb10_mbps
        ),
        String::from(
            "Nota: o KWin 6 calcula os timings finais ao executar kscreen-doctor addCustomMode.",
        ),
    ]
    .join("\n")
}

pub fn run_cvt_command(args: &[String]) -> Result<()> {
    match parse_cvt_args(args)? {
        CvtCliAction::Help => {
            println!("{CVT_USAGE}");
            Ok(())
        }
        CvtCliAction::Compute {
            width,
            height,
            refresh_mhz,
            timing,
        } => {
            let preview = compute_cvt_timing(width, height, refresh_mhz, timing)
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            println!("{}", format_cvt_preview(&preview));
            Ok(())
        }
    }
}

pub fn run_recovery_guide_command(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("--help") | Some("-h") | Some("help") => {
            println!("uso: nvpanel-cli recovery-guide");
            Ok(())
        }
        None => {
            println!("{}", bootloader_recovery_guide());
            Ok(())
        }
        Some(other) => bail!("argumento desconhecido para recovery-guide: '{other}'"),
    }
}

fn parse_gamescope_hz(raw: &str) -> Result<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("taxa Hz invalida: '{raw}'");
    }
    let lower = trimmed.to_ascii_lowercase();
    let num_part = if lower.ends_with("hz") && !lower.ends_with("mhz") {
        trimmed[..trimmed.len() - 2].trim()
    } else {
        trimmed
    };
    if num_part == "0" {
        return Ok(0);
    }
    if num_part.contains('.') || num_part.contains(',') {
        let mhz = parse_hz_to_mhz(num_part)
            .map_err(|err| anyhow::anyhow!("taxa Hz invalida '{raw}': {err}"))?;
        let rounded = ((u64::from(mhz) + 500) / 1000) as u32;
        return Ok(rounded);
    }
    num_part
        .parse::<u32>()
        .with_context(|| format!("taxa Hz invalida: '{raw}'"))
}

fn format_shell_token(arg: &str) -> String {
    if arg == "%command%" {
        return arg.to_owned();
    }
    let needs_quotes = arg.is_empty()
        || arg.chars().any(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '\'' | '"' | '\\' | '$' | '`' | ';' | '&' | '|' | '<' | '>' | '(' | ')'
                )
        });
    if !needs_quotes {
        return arg.to_owned();
    }
    let escaped = arg.replace('\'', "'\\''");
    format!("'{escaped}'")
}

pub fn parse_gamescope_args(args: &[String]) -> Result<GamescopeCliAction> {
    if matches!(
        args.first().map(String::as_str),
        Some("--help") | Some("-h") | Some("help")
    ) {
        return Ok(GamescopeCliAction::Help);
    }
    if args.len() < 5 {
        bail!("{GAMESCOPE_USAGE}");
    }
    let width: u32 = args[0].trim().parse().context("largura interna invalida")?;
    let height: u32 = args[1].trim().parse().context("altura interna invalida")?;
    let output_width: u32 = args[2]
        .trim()
        .parse()
        .context("largura de saida invalida")?;
    let output_height: u32 = args[3].trim().parse().context("altura de saida invalida")?;
    let refresh_hz = parse_gamescope_hz(&args[4])?;

    let mut stretch = true;
    let mut command_parts: Vec<String> = Vec::new();
    let mut idx = 5;
    while idx < args.len() {
        match args[idx].as_str() {
            "--no-stretch" => {
                stretch = false;
                idx += 1;
            }
            "--" => {
                command_parts.extend(args[idx + 1..].iter().cloned());
                break;
            }
            other => bail!("opcao desconhecida para gamescope: {other}"),
        }
    }

    let config = GamescopeConfig {
        enabled: true,
        width,
        height,
        output_width,
        output_height,
        refresh_hz,
        stretch,
    };
    config.validate().map_err(|err| anyhow::anyhow!("{err}"))?;
    if command_parts
        .iter()
        .any(|part| part.chars().any(char::is_control))
    {
        bail!("comando gamescope nao pode conter caracteres de controle");
    }

    Ok(GamescopeCliAction::Format {
        config,
        command_parts,
    })
}

pub fn format_gamescope_command(
    config: &GamescopeConfig,
    command_parts: &[String],
) -> Result<String> {
    let target = command_parts
        .iter()
        .map(|part| format_shell_token(part))
        .collect::<Vec<_>>()
        .join(" ");
    config
        .format_command(&target)
        .map_err(|err| anyhow::anyhow!("{err}"))
}

pub fn run_gamescope_command(args: &[String]) -> Result<()> {
    match parse_gamescope_args(args)? {
        GamescopeCliAction::Help => {
            println!("{GAMESCOPE_USAGE}");
            Ok(())
        }
        GamescopeCliAction::Format {
            config,
            command_parts,
        } => {
            let line = format_gamescope_command(&config, &command_parts)?;
            println!("{line}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| (*i).to_owned()).collect()
    }

    #[test]
    fn parse_cvt_args_supports_reduced_full_decimals_and_help() {
        assert_eq!(parse_cvt_args(&s(&["--help"])).unwrap(), CvtCliAction::Help);
        assert_eq!(
            parse_cvt_args(&s(&["1920", "1080", "143,998"])).unwrap(),
            CvtCliAction::Compute {
                width: 1920,
                height: 1080,
                refresh_mhz: 143_998,
                timing: TimingStandard::ReducedV2,
            }
        );
        assert_eq!(
            parse_cvt_args(&s(&["1920", "1080", "180", "--timing", "native"])).unwrap(),
            CvtCliAction::Compute {
                width: 1920,
                height: 1080,
                refresh_mhz: 180_000,
                timing: TimingStandard::NativeMatched,
            }
        );
        assert_eq!(
            parse_cvt_args(&s(&["1920", "1080", "180", "--timing", "full"])).unwrap(),
            CvtCliAction::Compute {
                width: 1920,
                height: 1080,
                refresh_mhz: 180_000,
                timing: TimingStandard::Full,
            }
        );
        assert_eq!(
            parse_cvt_args(&s(&["2560", "1440", "144", "--timing=reduced"])).unwrap(),
            CvtCliAction::Compute {
                width: 2560,
                height: 1440,
                refresh_mhz: 144_000,
                timing: TimingStandard::Reduced,
            }
        );
        assert!(parse_cvt_args(&s(&["1920", "1080"])).is_err());
        assert!(parse_cvt_args(&s(&["1920", "1080", "60", "--timing", "gtf"])).is_err());
    }

    #[test]
    fn format_cvt_preview_contains_expected_fields_without_forbidden_chars() {
        let preview = compute_cvt_timing(1920, 1080, 60_000, TimingStandard::Reduced).unwrap();
        let text = format_cvt_preview(&preview);
        for needle in [
            "CVT-RB v1 (reduced)",
            "138.500 MHz",
            "2080 / 160 px",
            "1111 / 31 linhas",
            "Bandwidth RGB 8b:",
            "Bandwidth RGB10b:",
            "kscreen-doctor addCustomMode",
        ] {
            assert!(text.contains(needle), "campo ausente: '{needle}'\n{text}");
        }
        assert!(!text.contains('\u{2013}'));
        assert!(!text.contains('\u{2014}'));
    }

    #[test]
    fn parse_and_format_gamescope_accepts_hz_suffix_decimals_and_safe_quoting() {
        assert_eq!(
            parse_gamescope_args(&s(&["--help"])).unwrap(),
            GamescopeCliAction::Help
        );

        let GamescopeCliAction::Format {
            config,
            command_parts,
        } = parse_gamescope_args(&s(&[
            "1280",
            "1080",
            "1920",
            "1080",
            "170Hz",
            "--",
            "%command%",
        ]))
        .unwrap()
        else {
            panic!("esperava Format");
        };
        assert_eq!(config.refresh_hz, 170);
        assert_eq!(
            format_gamescope_command(&config, &command_parts).unwrap(),
            "gamescope -w 1280 -h 1080 -W 1920 -H 1080 -S stretch -r 170 -- %command%"
        );

        let GamescopeCliAction::Format {
            config: dec_cfg,
            command_parts: dec_parts,
        } = parse_gamescope_args(&s(&[
            "1280",
            "1080",
            "1920",
            "1080",
            "169.908",
            "--no-stretch",
            "--",
            "meu jogo",
            "--flag",
        ]))
        .unwrap()
        else {
            panic!("esperava Format");
        };
        assert_eq!(dec_cfg.refresh_hz, 170);
        assert!(!dec_cfg.stretch);
        assert_eq!(
            format_gamescope_command(&dec_cfg, &dec_parts).unwrap(),
            "gamescope -w 1280 -h 1080 -W 1920 -H 1080 -r 170 -- 'meu jogo' --flag"
        );

        assert!(parse_gamescope_args(&s(&["1280", "1080", "1920", "1080"])).is_err());
        assert!(parse_gamescope_args(&s(&["1280", "1080", "1920", "1080", "abc"])).is_err());
        assert!(parse_gamescope_args(&s(&["1280", "1080", "1920", "1080", "10"])).is_err());
    }
}
