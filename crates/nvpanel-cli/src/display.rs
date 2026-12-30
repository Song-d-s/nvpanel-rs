//! Parsing e execucao dos subcomandos `nvpanel-cli display ...` via Session D-Bus.

use crate::kde_proxy::connect_kde;
use crate::proxy::{connect_daemon, format_dbus_error};
use anyhow::{bail, Context, Result};
use nvpanel_core::{
    parse_hz_to_mhz, validate_output_name, validate_vibrance, ColorCalibration, ColorProfileTarget,
    ColorRangeKind, ColorSpaceKind, CustomModeRequest, DisplayModeInfo, DisplayOutputInfo,
    DisplayScalingCapabilities, PendingDisplayChange, TimingStandard,
};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSpec {
    pub width: u32,
    pub height: u32,
    pub refresh_mhz: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayCommand {
    List,
    Diagnostics,
    Pending,
    AddMode(CustomModeRequest),
    RemoveMode {
        output_name: String,
        mode_index: u32,
    },
    ResetEdid {
        output_name: String,
    },
    ApplyMode {
        output_name: String,
        mode_id: String,
    },
    Confirm {
        token: String,
    },
    Revert,
    SetIcc {
        output_name: String,
        target: ColorProfileTarget,
        icc_path: String,
    },
    SetVibrance {
        output_name: String,
        value: i32,
    },
    SetColorOutput {
        output_name: String,
        color_space: ColorSpaceKind,
        color_range: ColorRangeKind,
    },
    Calibrate {
        output_name: String,
        target: ColorProfileTarget,
        calibration: ColorCalibration,
    },
    ReapplyColor,
}

pub fn parse_display_args(args: &[String]) -> Result<DisplayCommand> {
    match args.first().map(String::as_str) {
        Some("list") => {
            if args.len() != 1 {
                bail!("uso: nvpanel-cli display list");
            }
            Ok(DisplayCommand::List)
        }
        Some("diagnostics") => {
            if args.len() != 1 {
                bail!("uso: nvpanel-cli display diagnostics");
            }
            Ok(DisplayCommand::Diagnostics)
        }
        Some("pending") => {
            if args.len() != 1 {
                bail!("uso: nvpanel-cli display pending");
            }
            Ok(DisplayCommand::Pending)
        }
        Some("add-mode") => parse_add_mode(&args[1..]),
        Some("remove-mode") => {
            if args.len() != 3 {
                bail!("uso: nvpanel-cli display remove-mode <output> <index>");
            }
            let output_name = validate_cli_output_name(&args[1])?;
            let raw_idx = args[2].trim().strip_prefix('#').unwrap_or(args[2].trim());
            let mode_index: u32 = raw_idx
                .parse()
                .with_context(|| format!("indice de modo customizado invalido: '{}'", args[2]))?;
            Ok(DisplayCommand::RemoveMode {
                output_name,
                mode_index,
            })
        }
        Some("reset-edid") => {
            if args.len() != 2 {
                bail!("uso: nvpanel-cli display reset-edid <output>");
            }
            let output_name = validate_cli_output_name(&args[1])?;
            Ok(DisplayCommand::ResetEdid { output_name })
        }
        Some("apply-mode") => {
            if args.len() != 3 {
                bail!("uso: nvpanel-cli display apply-mode <output> <mode_id|WxH@Hz>");
            }
            let output_name = validate_cli_output_name(&args[1])?;
            let mode_id = normalize_mode_selector(&args[2])?;
            Ok(DisplayCommand::ApplyMode {
                output_name,
                mode_id,
            })
        }
        Some("confirm") => {
            if args.len() != 2 {
                bail!("uso: nvpanel-cli display confirm <token>");
            }
            let token = args[1].trim();
            if token.is_empty() || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
                bail!("token de confirmacao invalido: '{}'", args[1]);
            }
            Ok(DisplayCommand::Confirm {
                token: token.to_owned(),
            })
        }
        Some("revert") => {
            if args.len() != 1 {
                bail!("uso: nvpanel-cli display revert");
            }
            Ok(DisplayCommand::Revert)
        }
        Some("set-icc") => parse_set_icc(&args[1..]),
        Some("set-vibrance") => {
            if args.len() != 3 {
                bail!("uso: nvpanel-cli display set-vibrance <output> <value>");
            }
            let output_name = validate_cli_output_name(&args[1])?;
            let value: i32 = args[2]
                .trim()
                .parse()
                .with_context(|| format!("valor de vibrance invalido: '{}'", args[2]))?;
            validate_vibrance(value).map_err(|err| anyhow::anyhow!("{err}"))?;
            Ok(DisplayCommand::SetVibrance { output_name, value })
        }
        Some("set-color-output") => {
            if args.len() != 4 {
                bail!("uso: nvpanel-cli display set-color-output <output> <rgb|ycbcr444|ycbcr422> <full|limited>");
            }
            let output_name = validate_cli_output_name(&args[1])?;
            let color_space = ColorSpaceKind::parse_str(&args[2])?;
            let color_range = ColorRangeKind::parse_str(&args[3])?;
            Ok(DisplayCommand::SetColorOutput {
                output_name,
                color_space,
                color_range,
            })
        }
        Some("calibrate") => parse_calibrate(&args[1..]),
        Some("reapply-color") => {
            if args.len() != 1 {
                bail!("uso: nvpanel-cli display reapply-color");
            }
            Ok(DisplayCommand::ReapplyColor)
        }
        _ => bail!(
            "uso: nvpanel-cli display <list|diagnostics|pending|add-mode|remove-mode|apply-mode|confirm|revert|set-icc|set-vibrance|set-color-output|calibrate|reapply-color>"
        ),
    }
}

fn validate_cli_output_name(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    validate_output_name(trimmed).map_err(|err| anyhow::anyhow!("{err}"))?;
    Ok(trimmed.to_owned())
}

/// Interpreta uma taxa de atualizacao informada pelo usuario no CLI em mHz:
/// - `<int>mHz` ou inteiro `>= 1000` (ex.: `60000`, `170000`, `170000mHz`): milliHz exato;
/// - `<num>Hz` (ex.: `170Hz`, `169.908Hz`), decimal (`170.0`, `143,998`) ou inteiro `1..1000` (`170`): Hz -> mHz.
pub fn parse_refresh_input_to_mhz(raw: &str) -> Result<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("taxa de atualizacao vazia");
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.ends_with("mhz") {
        let num_part = trimmed[..trimmed.len() - 3].trim();
        let mhz: u32 = num_part
            .parse()
            .with_context(|| format!("refresh_mhz invalido: '{raw}'"))?;
        if mhz == 0 {
            bail!("refresh_mhz invalido: '{raw}'");
        }
        return Ok(mhz);
    }

    if lower.ends_with("hz") {
        let num_part = trimmed[..trimmed.len() - 2].trim();
        return parse_hz_to_mhz(num_part)
            .map_err(|err| anyhow::anyhow!("refresh invalido '{raw}': {err}"));
    }

    if trimmed.contains('.') || trimmed.contains(',') {
        return parse_hz_to_mhz(trimmed)
            .map_err(|err| anyhow::anyhow!("refresh invalido '{raw}': {err}"));
    }

    let value: u32 = trimmed
        .parse()
        .with_context(|| format!("refresh_mhz invalido: '{raw}'"))?;
    if value == 0 {
        bail!("refresh_mhz invalido: '{raw}'");
    }
    if value < 1_000 {
        return value
            .checked_mul(1_000)
            .context("overflow ao converter Hz para mHz");
    }
    Ok(value)
}

/// Interpreta especificacao textual de modo `<W>x<H>@<refresh>` (ex.: `1280x1080@170Hz`,
/// `1280x1080@169.908`, `1280x1080@170000mHz`), tolerando sufixos `*`/`!` de `kscreen-doctor -o`.
pub fn parse_mode_spec(raw: &str) -> Result<ModeSpec> {
    let cleaned = raw.trim().trim_end_matches(['*', '!']).trim();
    let (res_part, refresh_part) = cleaned.split_once('@').with_context(|| {
        format!("especificacao de modo invalida '{raw}': esperado <W>x<H>@<Hz>")
    })?;
    let (w_str, h_str) = res_part
        .split_once(['x', 'X'])
        .with_context(|| format!("resolucao invalida em '{raw}': esperado <W>x<H>@<Hz>"))?;
    let width: u32 = w_str
        .trim()
        .parse()
        .with_context(|| format!("largura invalida em '{raw}'"))?;
    let height: u32 = h_str
        .trim()
        .parse()
        .with_context(|| format!("altura invalida em '{raw}'"))?;
    if width == 0 || height == 0 {
        bail!("resolucao invalida em '{raw}': largura e altura devem ser maiores que zero");
    }
    let refresh_mhz = parse_refresh_input_to_mhz(refresh_part)?;
    Ok(ModeSpec {
        width,
        height,
        refresh_mhz,
    })
}

/// Normaliza o seletor de modo aceito por `display apply-mode`:
/// - ID direto (`"2"`, `"32"`) ou com prefixo da UI (`"#32"` -> `"32"`);
/// - Entrada completa do `kscreen-doctor -o` (`"32:1280x1080@169.91*"` -> `"32"`);
/// - Especificacao textual (`"1280x1080@170Hz"`), validada aqui e resolvida contra `ListOutputs`.
pub fn normalize_mode_selector(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        bail!("mode_id invalido: '{raw}'");
    }
    let without_hash = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if without_hash.is_empty() {
        bail!("mode_id invalido: '{raw}'");
    }

    if let Some((prefix, rest)) = without_hash.split_once(':') {
        let id = prefix.trim();
        if !id.is_empty()
            && !id.chars().any(|c| c.is_whitespace() || c.is_control())
            && rest.contains('@')
            && (rest.contains('x') || rest.contains('X'))
        {
            let _ = parse_mode_spec(rest)?;
            return Ok(id.to_owned());
        }
    }

    if without_hash.contains('@') && (without_hash.contains('x') || without_hash.contains('X')) {
        let spec = parse_mode_spec(without_hash)?;
        return Ok(format!(
            "{}x{}@{}mHz",
            spec.width, spec.height, spec.refresh_mhz
        ));
    }

    if without_hash.chars().any(char::is_whitespace) {
        bail!("mode_id invalido (nao pode conter espacos): '{raw}'");
    }
    Ok(without_hash.to_owned())
}

/// Resolve uma especificacao `<W>x<H>@<refresh>` contra os modos reportados pela saida.
/// Usa tolerancia de ate `1500 mHz` (1.5 Hz) para casar taxas solicitadas (ex.: `170 Hz`)
/// com a taxa efetiva calculada por CVT-RB (ex.: `169.908 Hz`).
pub fn resolve_mode_id_from_outputs(
    outputs: &[DisplayOutputInfo],
    output_name: &str,
    spec: ModeSpec,
) -> Result<String> {
    let output = outputs
        .iter()
        .find(|o| o.name == output_name)
        .with_context(|| format!("saida de video '{output_name}' nao encontrada"))?;

    let mut matches: Vec<(&DisplayModeInfo, u32)> = output
        .modes
        .iter()
        .filter(|m| m.width == spec.width && m.height == spec.height)
        .filter_map(|m| {
            let diff = m.refresh_mhz.abs_diff(spec.refresh_mhz);
            (diff <= 1_500).then_some((m, diff))
        })
        .collect();

    matches.sort_by(|(ma, da), (mb, db)| da.cmp(db).then_with(|| compare_mode_ids(&ma.id, &mb.id)));

    if let Some((best, _)) = matches.first() {
        return Ok(best.id.clone());
    }

    let same_res: Vec<String> = sort_display_modes(&output.modes)
        .into_iter()
        .filter(|m| m.width == spec.width && m.height == spec.height)
        .map(|m| format!("{} ({:.3} Hz)", m.id, f64::from(m.refresh_mhz) / 1000.0))
        .collect();

    if same_res.is_empty() {
        bail!(
            "modo {}x{}@{:.3} Hz nao encontrado na saida '{output_name}'. Crie-o antes com `nvpanel-cli display add-mode {output_name} {} {} {} --timing native` ou consulte `nvpanel-cli display list`",
            spec.width,
            spec.height,
            f64::from(spec.refresh_mhz) / 1000.0,
            spec.width,
            spec.height,
            spec.refresh_mhz
        );
    }

    bail!(
        "nenhum modo {}x{} proximo de {:.3} Hz encontrado na saida '{output_name}'. Modos disponiveis nessa resolucao: {}",
        spec.width,
        spec.height,
        f64::from(spec.refresh_mhz) / 1000.0,
        same_res.join(", ")
    )
}

fn parse_add_mode(args: &[String]) -> Result<DisplayCommand> {
    const USAGE: &str = "uso: nvpanel-cli display add-mode <output> <width> <height> <refresh_mhz|refresh_hz> [--timing native|cvt-rb2|reduced|full] (ou <output> <W>x<H>@<refresh> [--timing native|cvt-rb2|reduced|full])";

    if args.len() < 2 {
        bail!("{USAGE}");
    }

    let output_name = validate_cli_output_name(&args[0])?;

    let (width, height, refresh_mhz, rest) =
        if args[1].contains('@') && (args[1].contains('x') || args[1].contains('X')) {
            let spec = parse_mode_spec(&args[1])?;
            (spec.width, spec.height, spec.refresh_mhz, &args[2..])
        } else {
            if args.len() < 4 {
                bail!("{USAGE}");
            }
            let width: u32 = args[1]
                .trim()
                .parse()
                .with_context(|| format!("largura invalida: '{}'", args[1]))?;
            let height: u32 = args[2]
                .trim()
                .parse()
                .with_context(|| format!("altura invalida: '{}'", args[2]))?;
            let refresh_mhz = parse_refresh_input_to_mhz(&args[3])?;
            (width, height, refresh_mhz, &args[4..])
        };

    let mut timing = TimingStandard::NativeMatched;
    match rest {
        [] => {}
        [flag, val] if flag == "--timing" => {
            timing = parse_timing(val)?;
        }
        [single] if single.starts_with("--timing=") => {
            timing = parse_timing(&single["--timing=".len()..])?;
        }
        _ => {
            bail!("{USAGE}");
        }
    }

    let req = CustomModeRequest {
        output_name,
        width,
        height,
        refresh_mhz,
        timing,
    };
    req.validate().map_err(|err| anyhow::anyhow!("{err}"))?;

    Ok(DisplayCommand::AddMode(req))
}

fn parse_timing(raw: &str) -> Result<TimingStandard> {
    TimingStandard::from_config_str(raw).ok_or_else(|| {
        anyhow::anyhow!("timing invalido '{raw}': use 'native', 'cvt-rb2', 'reduced' ou 'full'")
    })
}

fn parse_set_icc(args: &[String]) -> Result<DisplayCommand> {
    if args.len() != 3 {
        bail!("uso: nvpanel-cli display set-icc <output> <sdr|hdr> <path|--reset>");
    }

    let output_name = validate_cli_output_name(&args[0])?;
    let target = match args[1].trim().to_ascii_lowercase().as_str() {
        "sdr" => ColorProfileTarget::Sdr,
        "hdr" => ColorProfileTarget::Hdr,
        other => bail!("alvo de cor invalido '{other}': use 'sdr' ou 'hdr'"),
    };

    let icc_path = if args[2] == "--reset" {
        String::new()
    } else if args[2].starts_with("--") {
        bail!("opcao desconhecida '{}': use <path> ou --reset", args[2]);
    } else {
        args[2].clone()
    };

    Ok(DisplayCommand::SetIcc {
        output_name,
        target,
        icc_path,
    })
}

fn parse_target_flag(raw: &str) -> Result<ColorProfileTarget> {
    match raw.to_ascii_lowercase().as_str() {
        "sdr" => Ok(ColorProfileTarget::Sdr),
        "hdr" => Ok(ColorProfileTarget::Hdr),
        other => bail!("alvo de cor invalido '{other}': use 'sdr' ou 'hdr'"),
    }
}

fn parse_milli_i32(flag: &str, raw: &str) -> Result<i32> {
    let val: f64 = raw
        .parse()
        .with_context(|| format!("valor invalido para {flag}: '{raw}'"))?;
    if !val.is_finite() {
        bail!("valor nao finito para {flag}: '{raw}'");
    }
    let scaled = (val * 1000.0).round();
    if scaled < f64::from(i32::MIN) || scaled > f64::from(i32::MAX) {
        bail!("valor fora de escala para {flag}: '{raw}'");
    }
    Ok(scaled as i32)
}

fn parse_milli_u32(flag: &str, raw: &str) -> Result<u32> {
    let val: f64 = raw
        .parse()
        .with_context(|| format!("valor invalido para {flag}: '{raw}'"))?;
    if !val.is_finite() || val < 0.0 {
        bail!("valor invalido para {flag}: '{raw}'");
    }
    let scaled = (val * 1000.0).round();
    if scaled > f64::from(u32::MAX) {
        bail!("valor fora de escala para {flag}: '{raw}'");
    }
    Ok(scaled as u32)
}

fn parse_calibrate(args: &[String]) -> Result<DisplayCommand> {
    const USAGE: &str = "uso: nvpanel-cli display calibrate <output> [--target sdr|hdr] [--brightness <F>] [--contrast <F>] [--gamma <F>] [--gamma-r <F>] [--gamma-g <F>] [--gamma-b <F>] [--reset]";

    if args.is_empty() || args[0].starts_with("--") {
        bail!("{USAGE}");
    }

    let output_name = validate_cli_output_name(&args[0])?;
    let mut target = ColorProfileTarget::Sdr;
    let mut reset = false;
    let mut brightness: Option<i32> = None;
    let mut contrast: Option<u32> = None;
    let mut gamma_all: Option<u32> = None;
    let mut gamma_r: Option<u32> = None;
    let mut gamma_g: Option<u32> = None;
    let mut gamma_b: Option<u32> = None;

    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--reset" {
            reset = true;
            i += 1;
            continue;
        }

        let (flag, value) = if let Some((f, v)) = arg.split_once('=') {
            (f, v)
        } else {
            if i + 1 >= args.len() {
                bail!("valor ausente para {arg}\n{USAGE}");
            }
            i += 1;
            (arg, args[i].as_str())
        };

        match flag {
            "--target" => target = parse_target_flag(value)?,
            "--brightness" => brightness = Some(parse_milli_i32(flag, value)?),
            "--contrast" => contrast = Some(parse_milli_u32(flag, value)?),
            "--gamma" => gamma_all = Some(parse_milli_u32(flag, value)?),
            "--gamma-r" => gamma_r = Some(parse_milli_u32(flag, value)?),
            "--gamma-g" => gamma_g = Some(parse_milli_u32(flag, value)?),
            "--gamma-b" => gamma_b = Some(parse_milli_u32(flag, value)?),
            other => bail!("opcao desconhecida '{other}'\n{USAGE}"),
        }

        i += 1;
    }

    let has_adjustments = brightness.is_some()
        || contrast.is_some()
        || gamma_all.is_some()
        || gamma_r.is_some()
        || gamma_g.is_some()
        || gamma_b.is_some();

    if reset && has_adjustments {
        bail!("--reset nao pode ser combinado com --brightness/--contrast/--gamma");
    }

    let calibration = if reset {
        ColorCalibration::identity()
    } else {
        let base_gamma = gamma_all.unwrap_or(1000);
        ColorCalibration {
            brightness_milli: brightness.unwrap_or(0),
            contrast_milli: contrast.unwrap_or(1000),
            gamma_r_milli: gamma_r.unwrap_or(base_gamma),
            gamma_g_milli: gamma_g.unwrap_or(base_gamma),
            gamma_b_milli: gamma_b.unwrap_or(base_gamma),
        }
    };

    calibration
        .validate()
        .map_err(|err| anyhow::anyhow!("{err}"))?;

    Ok(DisplayCommand::Calibrate {
        output_name,
        target,
        calibration,
    })
}

fn default_color_source_label(target: ColorProfileTarget) -> &'static str {
    match target {
        ColorProfileTarget::Sdr => "sRGB",
        ColorProfileTarget::Hdr => "EDID",
    }
}

/// Determina se um erro de `AddEdidCustomMode` no `org.nvpanel.Daemon` permite fallback
/// seguro para o `nvpanel-kde` (daemon/metodo/debugfs indisponiveis).
/// Nunca permite fallback em `AccessDenied` ou `AuthFailed`, evitando mascarar negacao
/// ou indisponibilidade fail-closed do Polkit.
fn should_fallback_edid_to_kde(err: &zbus::Error) -> bool {
    match err {
        zbus::Error::InputOutput(_) => true,
        zbus::Error::FDO(fdo_err) => match fdo_err.as_ref() {
            zbus::fdo::Error::AccessDenied(_) | zbus::fdo::Error::AuthFailed(_) => false,
            zbus::fdo::Error::ServiceUnknown(_)
            | zbus::fdo::Error::NameHasNoOwner(_)
            | zbus::fdo::Error::UnknownMethod(_) => true,
            zbus::fdo::Error::Failed(msg) => {
                msg.contains("DebugfsUnavailable")
                    || msg.contains("edid_override indisponivel")
                    || msg.contains("debugfs")
            }
            _ => false,
        },
        _ => false,
    }
}

fn kde_dbus_err(action: &str, err: zbus::Error) -> anyhow::Error {
    format_dbus_error(
        "org.nvpanel.Kde",
        "systemctl --user status nvpanel-kde.service",
        action,
        err,
    )
}

pub fn format_pending_output(pending: &PendingDisplayChange) -> String {
    if !pending.active {
        return String::from("Nenhuma mudanca de display pendente.");
    }
    [
        String::from("Mudanca de display pendente:"),
        format!("  Saida:      {}", pending.output_name),
        format!("  Resumo:     {}", pending.summary),
        format!("  Token:      {}", pending.token),
        format!("  Expira em:  {} (unix)", pending.expires_unix_secs),
        format!(
            "Confirme com: nvpanel-cli display confirm {}",
            pending.token
        ),
        String::from("Reverta com:  nvpanel-cli display revert"),
    ]
    .join("\n")
}

pub fn format_apply_mode_output(pending: &PendingDisplayChange) -> String {
    [
        format!("Modo aplicado em {} ({}).", pending.output_name, pending.summary),
        format!("Token de confirmacao: {}", pending.token),
        String::from(
            "AVISO: a configuracao sera revertida automaticamente em 15 segundos caso nao seja confirmada.",
        ),
        format!(
            "Para confirmar: nvpanel-cli display confirm {}",
            pending.token
        ),
        String::from("Para reverter agora: nvpanel-cli display revert"),
    ]
    .join("\n")
}

pub fn format_scaling_capabilities_lines(caps: &DisplayScalingCapabilities) -> Vec<String> {
    let mut lines = Vec::new();
    if caps.kms_scaling_mode_supported {
        let modes = if caps.kms_scaling_modes.is_empty() {
            String::from("(disponivel)")
        } else {
            caps.kms_scaling_modes.join(", ")
        };
        lines.push(format!("Scaling KMS:      GPU Scaling via KMS ({modes})"));
    } else {
        lines.push(String::from(
            "Scaling KMS:      Display Scaling apenas (propriedade KMS 'scaling mode' ausente no conector)",
        ));
    }
    if caps.native_width > 0 && caps.native_height > 0 {
        lines.push(format!(
            "EDID Nativo:      {}x{} @ max {:.3} Hz (H max {:.3} kHz, PClk max {:.2} MHz)",
            caps.native_width,
            caps.native_height,
            f64::from(caps.max_native_refresh_mhz) / 1000.0,
            f64::from(caps.max_native_hfreq_hz) / 1000.0,
            caps.max_native_pclk_khz as f64 / 1000.0,
        ));
    }
    if caps.max_non_native_refresh_mhz > 0 {
        lines.push(format!(
            "EDID Nao-Nativo:  maior refresh declarado pelo fabricante = {:.3} Hz",
            f64::from(caps.max_non_native_refresh_mhz) / 1000.0
        ));
    }
    lines.push(format!(
        "Native-Matched:   {}",
        if caps.native_matched_available {
            "disponivel (blanking derivado dos DTDs nativos)"
        } else {
            "indisponivel (fallback CVT-RB v2)"
        }
    ));
    if !caps.kms_scaling_mode_supported {
        lines.push(String::from(
            "Orientacao:       modos EDID dependem do scaler fisico do monitor (rollback automatico 15s); para GPU Scaling independente do monitor, use `nvpanel-cli gamescope`.",
        ));
    }
    lines
}

pub async fn execute_display_command(cmd: DisplayCommand) -> Result<()> {
    let (_conn, proxy) = connect_kde().await?;

    match cmd {
        DisplayCommand::List => {
            let outputs = proxy.list_outputs().await.map_err(|err| {
                kde_dbus_err("falha ao consultar ListOutputs no nvpanel-kde", err)
            })?;
            if outputs.is_empty() {
                println!("Nenhuma saida de video reportada.");
                return Ok(());
            }

            let daemon_conn = connect_daemon().await.ok();

            for out in outputs {
                println!(
                    "=== Saida #{}: {} (enabled={}, connected={}) ===",
                    out.id, out.name, out.enabled, out.connected
                );
                println!("Modo atual:       {}", out.current_mode_id);
                println!("Escala:           {}%", out.scale_percent);
                println!("HDR ativo:        {}", out.hdr_enabled);
                println!(
                    "ICC SDR:          {}",
                    if out.sdr_icc_path.is_empty() {
                        "(nenhum / sRGB)"
                    } else {
                        out.sdr_icc_path.as_str()
                    }
                );
                println!(
                    "ICC HDR:          {}",
                    if out.hdr_icc_path.is_empty() {
                        "(nenhum / EDID)"
                    } else {
                        out.hdr_icc_path.as_str()
                    }
                );
                println!(
                    "Color Source SDR: {}",
                    if out.color_profile_source.is_empty() {
                        "(desconhecido)"
                    } else {
                        out.color_profile_source.as_str()
                    }
                );
                println!(
                    "Color Source HDR: {}",
                    if out.hdr_color_profile_source.is_empty() {
                        "(desconhecido)"
                    } else {
                        out.hdr_color_profile_source.as_str()
                    }
                );
                println!("Color Space:      {}", out.color_space.as_str());
                println!("Color Range:      {}", out.color_range.as_str());
                println!("Digital Vibrance: {}", out.vibrance);
                if let Some((_, ref dproxy)) = daemon_conn {
                    if let Ok(caps) = dproxy.get_display_scaling_capabilities(&out.name).await {
                        for line in format_scaling_capabilities_lines(&caps) {
                            println!("{line}");
                        }
                    }
                }
                let modes = sort_display_modes(&out.modes);
                println!("Modos ({}):", modes.len());
                for mode in modes {
                    let mut flags = Vec::new();
                    if mode.is_current {
                        flags.push("atual");
                    }
                    if mode.is_preferred {
                        flags.push("preferido");
                    }
                    if mode.is_custom {
                        flags.push("custom");
                    }
                    let flag_str = if flags.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", flags.join(", "))
                    };
                    println!(
                        "  {:>4} : {}x{}@{:.3} Hz{}",
                        mode.id,
                        mode.width,
                        mode.height,
                        f64::from(mode.refresh_mhz) / 1000.0,
                        flag_str
                    );
                }
            }
            Ok(())
        }
        DisplayCommand::Diagnostics => {
            let diag = proxy.get_diagnostics().await.map_err(|err| {
                kde_dbus_err("falha ao consultar GetDiagnostics no nvpanel-kde", err)
            })?;
            println!("=== Diagnostico nvpanel-kde ===");
            println!("kscreen disponivel:   {}", diag.kscreen_available);
            println!("nvkms disponivel:     {}", diag.nvkms_available);
            println!("nvkms ABI status:     {}", diag.nvkms_abi_status);
            println!(
                "nvkms driver versao:  {}",
                if diag.nvkms_driver_version.is_empty() {
                    "(indisponivel)"
                } else {
                    diag.nvkms_driver_version.as_str()
                }
            );
            println!(
                "Sessao (XDG):         {}",
                if diag.session_type.is_empty() {
                    "(desconhecida)"
                } else {
                    diag.session_type.as_str()
                }
            );
            if let (Ok(outputs), Ok((_, dproxy))) =
                (proxy.list_outputs().await, connect_daemon().await)
            {
                for out in outputs {
                    if let Ok(caps) = dproxy.get_display_scaling_capabilities(&out.name).await {
                        println!();
                        println!("=== Capacidades de Scaling ({}) ===", out.name);
                        for line in format_scaling_capabilities_lines(&caps) {
                            println!("{line}");
                        }
                    }
                }
            }
            Ok(())
        }
        DisplayCommand::Pending => {
            let pending = proxy.get_pending_change().await.map_err(|err| {
                kde_dbus_err("falha ao consultar GetPendingChange no nvpanel-kde", err)
            })?;
            println!("{}", format_pending_output(&pending));
            Ok(())
        }
        DisplayCommand::AddMode(req) => {
            let mut used_edid_override = false;
            if let Ok((_dconn, dproxy)) = connect_daemon().await {
                match dproxy.add_edid_custom_mode(&req).await {
                    Ok(()) => {
                        used_edid_override = true;
                        for _ in 0..8 {
                            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                            if let Ok(outputs) = proxy.list_outputs().await {
                                let found = outputs.iter().any(|o| {
                                    o.name == req.output_name
                                        && o.modes.iter().any(|m| {
                                            m.width == req.width
                                                && m.height == req.height
                                                && m.refresh_mhz.abs_diff(req.refresh_mhz) <= 500
                                        })
                                });
                                if found {
                                    break;
                                }
                            }
                        }
                    }
                    Err(err) => {
                        if !should_fallback_edid_to_kde(&err) {
                            return Err(format_dbus_error(
                                "org.nvpanel.Daemon",
                                "systemctl status nvpanel-daemon.service",
                                "falha ao adicionar modo customizado via EDID override",
                                err,
                            ));
                        }
                    }
                }
            }
            if !used_edid_override {
                proxy.add_custom_mode(&req).await.map_err(|err| {
                    kde_dbus_err("falha ao adicionar modo customizado no nvpanel-kde", err)
                })?;
            }
            let backend_label = if used_edid_override {
                "EDID DisplayID (kernel DRM)"
            } else {
                "KWin userspace"
            };
            println!(
                "Modo customizado adicionado em {} via {backend_label}: {}x{}@{:.3} Hz ({} mHz, {}).",
                req.output_name,
                req.width,
                req.height,
                f64::from(req.refresh_mhz) / 1000.0,
                req.refresh_mhz,
                req.timing.as_config_str()
            );
            Ok(())
        }
        DisplayCommand::RemoveMode {
            output_name,
            mode_index,
        } => {
            let mut removed_via_edid = false;
            if let Ok((_dconn, dproxy)) = connect_daemon().await {
                if let Ok(modes) = dproxy.list_edid_custom_modes(&output_name).await {
                    if usize::try_from(mode_index).is_ok_and(|idx| idx < modes.len()) {
                        dproxy
                            .remove_edid_custom_mode(&output_name, mode_index)
                            .await
                            .map_err(|err| {
                                format_dbus_error(
                                    "org.nvpanel.Daemon",
                                    "systemctl status nvpanel-daemon.service",
                                    "falha ao remover modo customizado EDID",
                                    err,
                                )
                            })?;
                        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                        removed_via_edid = true;
                    }
                }
            }
            if !removed_via_edid {
                proxy
                    .remove_custom_mode(&output_name, mode_index)
                    .await
                    .map_err(|err| {
                        kde_dbus_err("falha ao remover modo customizado no nvpanel-kde", err)
                    })?;
            }
            println!("Modo customizado #{mode_index} removido da saida {output_name}.");
            Ok(())
        }
        DisplayCommand::ResetEdid { output_name } => {
            let (_dconn, dproxy) = connect_daemon().await?;
            dproxy
                .reset_edid_override(&output_name)
                .await
                .map_err(|err| {
                    format_dbus_error(
                        "org.nvpanel.Daemon",
                        "systemctl status nvpanel-daemon.service",
                        "falha ao restaurar EDID original no nvpanel-daemon",
                        err,
                    )
                })?;
            println!("EDID original restaurado na saida {output_name}.");
            Ok(())
        }
        DisplayCommand::ApplyMode {
            output_name,
            mode_id,
        } => {
            let resolved_mode_id =
                if mode_id.contains('@') && (mode_id.contains('x') || mode_id.contains('X')) {
                    let spec = parse_mode_spec(&mode_id)?;
                    let outputs = proxy.list_outputs().await.map_err(|err| {
                        kde_dbus_err("falha ao consultar ListOutputs no nvpanel-kde", err)
                    })?;
                    resolve_mode_id_from_outputs(&outputs, &output_name, spec)?
                } else {
                    mode_id
                };
            let pending = proxy
                .apply_mode(&output_name, &resolved_mode_id)
                .await
                .map_err(|err| {
                    kde_dbus_err("falha ao aplicar modo de display no nvpanel-kde", err)
                })?;
            println!("{}", format_apply_mode_output(&pending));
            Ok(())
        }
        DisplayCommand::Confirm { token } => {
            proxy.confirm_display_change(&token).await.map_err(|err| {
                kde_dbus_err("falha ao confirmar mudanca de display no nvpanel-kde", err)
            })?;
            println!("Mudanca de display confirmada (token {token}).");
            Ok(())
        }
        DisplayCommand::Revert => {
            proxy.revert_display_change().await.map_err(|err| {
                kde_dbus_err("falha ao reverter mudanca de display no nvpanel-kde", err)
            })?;
            println!("Mudanca de display revertida para o modo anterior.");
            Ok(())
        }
        DisplayCommand::SetIcc {
            output_name,
            target,
            icc_path,
        } => {
            let target_label = match target {
                ColorProfileTarget::Sdr => "SDR",
                ColorProfileTarget::Hdr => "HDR",
            };
            let default_source = default_color_source_label(target);
            proxy
                .set_icc_profile(&output_name, target, &icc_path)
                .await
                .map_err(|err| {
                    kde_dbus_err("falha ao configurar perfil ICC no nvpanel-kde", err)
                })?;
            if icc_path.is_empty() {
                println!(
                    "Perfil de cor {target_label} da saida {output_name} restaurado para {default_source}."
                );
            } else {
                println!("Perfil ICC {target_label} aplicado na saida {output_name}: {icc_path}");
            }
            Ok(())
        }
        DisplayCommand::SetVibrance { output_name, value } => {
            proxy
                .set_vibrance(&output_name, value)
                .await
                .map_err(|err| {
                    kde_dbus_err("falha ao ajustar Digital Vibrance no nvpanel-kde", err)
                })?;
            println!("Digital Vibrance da saida {output_name} ajustado para {value}.");
            Ok(())
        }
        DisplayCommand::SetColorOutput {
            output_name,
            color_space,
            color_range,
        } => {
            proxy
                .set_color_output(&output_name, color_space, color_range)
                .await
                .map_err(|err| {
                    kde_dbus_err("falha ao configurar saida de cor no nvpanel-kde", err)
                })?;
            println!(
                "Saida de cor de {output_name} configurada para {} / {}.",
                color_space.as_str(),
                color_range.as_str()
            );
            Ok(())
        }
        DisplayCommand::Calibrate {
            output_name,
            target,
            calibration,
        } => {
            let target_label = match target {
                ColorProfileTarget::Sdr => "SDR",
                ColorProfileTarget::Hdr => "HDR",
            };
            let default_source = default_color_source_label(target);
            let generated = proxy
                .apply_color_calibration(&output_name, target, &calibration)
                .await
                .map_err(|err| {
                    kde_dbus_err("falha ao aplicar calibracao de cor no nvpanel-kde", err)
                })?;
            if generated.is_empty() {
                println!(
                    "Calibracao de cor {target_label} da saida {output_name} restaurada para {default_source}."
                );
            } else {
                println!(
                    "Calibracao de cor {target_label} aplicada na saida {output_name} (ICC: {generated})."
                );
            }
            Ok(())
        }
        DisplayCommand::ReapplyColor => {
            let count = proxy.reapply_saved_color().await.map_err(|err| {
                kde_dbus_err(
                    "falha ao reaplicar configuracoes salvas de cor no nvpanel-kde",
                    err,
                )
            })?;
            println!("Digital Vibrance salvo reaplicado em {count} saida(s) conectada(s).");
            Ok(())
        }
    }
}

fn compare_mode_ids(a: &str, b: &str) -> Ordering {
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(na), Ok(nb)) => na.cmp(&nb).then_with(|| a.cmp(b)),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

pub(crate) fn sort_display_modes(modes: &[DisplayModeInfo]) -> Vec<&DisplayModeInfo> {
    let mut ordered: Vec<&DisplayModeInfo> = modes.iter().collect();
    ordered.sort_by(|a, b| compare_mode_ids(&a.id, &b.id));
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| (*i).to_owned()).collect()
    }

    #[test]
    fn parse_display_args_handles_all_subcommands() {
        assert_eq!(
            parse_display_args(&s(&["list"])).unwrap(),
            DisplayCommand::List
        );
        assert_eq!(
            parse_display_args(&s(&["diagnostics"])).unwrap(),
            DisplayCommand::Diagnostics
        );
        assert_eq!(
            parse_display_args(&s(&["pending"])).unwrap(),
            DisplayCommand::Pending
        );
        assert_eq!(
            parse_display_args(&s(&["revert"])).unwrap(),
            DisplayCommand::Revert
        );

        assert_eq!(
            parse_display_args(&s(&["add-mode", "DP-1", "1920", "1080", "75000"])).unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1920,
                height: 1080,
                refresh_mhz: 75_000,
                timing: TimingStandard::NativeMatched,
            })
        );

        assert_eq!(
            parse_display_args(&s(&[
                "add-mode", "DP-1", "1280", "1080", "180000", "--timing", "cvt-rb2"
            ]))
            .unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1280,
                height: 1080,
                refresh_mhz: 180_000,
                timing: TimingStandard::ReducedV2,
            })
        );

        assert_eq!(
            parse_display_args(&s(&[
                "add-mode", "DP-1", "2560", "1440", "144000", "--timing", "full"
            ]))
            .unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 2560,
                height: 1440,
                refresh_mhz: 144_000,
                timing: TimingStandard::Full,
            })
        );

        assert_eq!(
            parse_display_args(&s(&[
                "add-mode",
                "DP-1",
                "1920",
                "1080",
                "120000",
                "--timing=reduced"
            ]))
            .unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1920,
                height: 1080,
                refresh_mhz: 120_000,
                timing: TimingStandard::Reduced,
            })
        );

        assert_eq!(
            parse_display_args(&s(&["remove-mode", "DP-1", "0"])).unwrap(),
            DisplayCommand::RemoveMode {
                output_name: String::from("DP-1"),
                mode_index: 0,
            }
        );

        assert_eq!(
            parse_display_args(&s(&["apply-mode", "DP-1", "2"])).unwrap(),
            DisplayCommand::ApplyMode {
                output_name: String::from("DP-1"),
                mode_id: String::from("2"),
            }
        );

        assert_eq!(
            parse_display_args(&s(&["confirm", "disp-abc-1"])).unwrap(),
            DisplayCommand::Confirm {
                token: String::from("disp-abc-1"),
            }
        );

        assert_eq!(
            parse_display_args(&s(&["set-icc", "DP-1", "sdr", "/tmp/cal.icc"])).unwrap(),
            DisplayCommand::SetIcc {
                output_name: String::from("DP-1"),
                target: ColorProfileTarget::Sdr,
                icc_path: String::from("/tmp/cal.icc"),
            }
        );

        assert_eq!(
            parse_display_args(&s(&["set-icc", "DP-1", "hdr", "--reset"])).unwrap(),
            DisplayCommand::SetIcc {
                output_name: String::from("DP-1"),
                target: ColorProfileTarget::Hdr,
                icc_path: String::new(),
            }
        );

        assert_eq!(
            parse_display_args(&s(&["set-vibrance", "DP-1", "-256"])).unwrap(),
            DisplayCommand::SetVibrance {
                output_name: String::from("DP-1"),
                value: -256,
            }
        );

        assert_eq!(
            parse_display_args(&s(&["reapply-color"])).unwrap(),
            DisplayCommand::ReapplyColor
        );

        assert_eq!(
            parse_display_args(&s(&[
                "calibrate",
                "DP-1",
                "--brightness",
                "0.05",
                "--contrast",
                "1.1",
                "--gamma",
                "1.2",
                "--gamma-r",
                "1.35",
                "--gamma-b=0.95",
                "--target",
                "hdr",
            ]))
            .unwrap(),
            DisplayCommand::Calibrate {
                output_name: String::from("DP-1"),
                target: ColorProfileTarget::Hdr,
                calibration: ColorCalibration {
                    brightness_milli: 50,
                    contrast_milli: 1100,
                    gamma_r_milli: 1350,
                    gamma_g_milli: 1200,
                    gamma_b_milli: 950,
                },
            }
        );

        // Ordem invertida: --gamma-r antes de --gamma continua prevalecendo para o canal R
        assert_eq!(
            parse_display_args(&s(&[
                "calibrate",
                "DP-1",
                "--gamma-r",
                "1.05",
                "--gamma",
                "1.25",
            ]))
            .unwrap(),
            DisplayCommand::Calibrate {
                output_name: String::from("DP-1"),
                target: ColorProfileTarget::Sdr,
                calibration: ColorCalibration {
                    brightness_milli: 0,
                    contrast_milli: 1000,
                    gamma_r_milli: 1050,
                    gamma_g_milli: 1250,
                    gamma_b_milli: 1250,
                },
            }
        );

        assert_eq!(
            parse_display_args(&s(&["calibrate", "DP-1", "--target", "sdr", "--reset"])).unwrap(),
            DisplayCommand::Calibrate {
                output_name: String::from("DP-1"),
                target: ColorProfileTarget::Sdr,
                calibration: ColorCalibration::identity(),
            }
        );
    }

    #[test]
    fn parse_display_args_rejects_invalid_inputs() {
        assert!(parse_display_args(&s(&[])).is_err());
        assert!(parse_display_args(&s(&["add-mode", "DP-1", "1920"])).is_err());
        assert!(parse_display_args(&s(&[
            "add-mode", "DP-1", "1920", "1080", "60000", "--timing", "invalid"
        ]))
        .is_err());
        assert!(parse_display_args(&s(&["set-icc", "DP-1", "p3", "/a.icc"])).is_err());
        assert!(parse_display_args(&s(&["set-icc", "DP-1", "sdr", "--unknown"])).is_err());
        assert!(parse_display_args(&s(&["set-vibrance", "DP-1", "abc"])).is_err());
        assert!(parse_display_args(&s(&["reapply-color", "extra"])).is_err());
        assert!(parse_display_args(&s(&["calibrate"])).is_err());
        assert!(
            parse_display_args(&s(&["calibrate", "DP-1", "--reset", "--gamma", "1.2"])).is_err()
        );
        assert!(parse_display_args(&s(&["calibrate", "DP-1", "--brightness", "0.9"])).is_err());
        assert!(parse_display_args(&s(&["calibrate", "DP-1", "--gamma", "NaN"])).is_err());
    }

    #[test]
    fn sort_display_modes_orders_numerically_with_lexicographical_fallback() {
        let make_mode = |id: &str| DisplayModeInfo {
            id: id.to_owned(),
            width: 1920,
            height: 1080,
            refresh_mhz: 60_000,
            is_current: false,
            is_preferred: false,
            is_custom: false,
        };

        let modes = vec![
            make_mode("10"),
            make_mode("custom-b"),
            make_mode("2"),
            make_mode("1"),
            make_mode("20"),
            make_mode("custom-a"),
            make_mode("9"),
        ];

        let sorted_ids: Vec<&str> = sort_display_modes(&modes)
            .into_iter()
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(
            sorted_ids,
            vec!["1", "2", "9", "10", "20", "custom-a", "custom-b"]
        );
    }

    #[test]
    fn default_color_source_label_distinguishes_sdr_srgb_from_hdr_edid() {
        assert_eq!(default_color_source_label(ColorProfileTarget::Sdr), "sRGB");
        assert_eq!(default_color_source_label(ColorProfileTarget::Hdr), "EDID");
    }

    #[test]
    fn parse_refresh_and_compact_mode_strings_cover_hz_mhz_and_decimals() {
        assert_eq!(parse_refresh_input_to_mhz("170000").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("170000mHz").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("170000 mhz").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("170").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("170Hz").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("170 hz").unwrap(), 170_000);
        assert_eq!(parse_refresh_input_to_mhz("169.908").unwrap(), 169_908);
        assert_eq!(parse_refresh_input_to_mhz("143,998Hz").unwrap(), 143_998);
        assert!(parse_refresh_input_to_mhz("").is_err());
        assert!(parse_refresh_input_to_mhz("0").is_err());
        assert!(parse_refresh_input_to_mhz("0mHz").is_err());
        assert!(parse_refresh_input_to_mhz("abc").is_err());

        // add-mode com 170Hz e forma compacta 1280x1080@170Hz CVT-RB
        assert_eq!(
            parse_display_args(&s(&[
                "add-mode", "DP-1", "1280", "1080", "170Hz", "--timing", "cvt-rb"
            ]))
            .unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1280,
                height: 1080,
                refresh_mhz: 170_000,
                timing: TimingStandard::Reduced,
            })
        );
        assert_eq!(
            parse_display_args(&s(&[
                "add-mode",
                "DP-1",
                "1280x1080@170Hz",
                "--timing",
                "reduced"
            ]))
            .unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1280,
                height: 1080,
                refresh_mhz: 170_000,
                timing: TimingStandard::Reduced,
            })
        );
        assert_eq!(
            parse_display_args(&s(&["add-mode", "DP-1", "1280", "1080", "170"])).unwrap(),
            DisplayCommand::AddMode(CustomModeRequest {
                output_name: String::from("DP-1"),
                width: 1280,
                height: 1080,
                refresh_mhz: 170_000,
                timing: TimingStandard::NativeMatched,
            })
        );
    }

    #[test]
    fn normalize_and_resolve_apply_mode_selectors_and_remove_mode_hash() {
        assert_eq!(
            parse_display_args(&s(&["apply-mode", "DP-1", "#32"])).unwrap(),
            DisplayCommand::ApplyMode {
                output_name: String::from("DP-1"),
                mode_id: String::from("32"),
            }
        );
        assert_eq!(
            parse_display_args(&s(&["apply-mode", "DP-1", "32:1280x1080@169.91*"])).unwrap(),
            DisplayCommand::ApplyMode {
                output_name: String::from("DP-1"),
                mode_id: String::from("32"),
            }
        );
        assert_eq!(
            parse_display_args(&s(&["apply-mode", "DP-1", "1280x1080@170Hz"])).unwrap(),
            DisplayCommand::ApplyMode {
                output_name: String::from("DP-1"),
                mode_id: String::from("1280x1080@170000mHz"),
            }
        );
        assert_eq!(
            parse_display_args(&s(&["remove-mode", "DP-1", "#0"])).unwrap(),
            DisplayCommand::RemoveMode {
                output_name: String::from("DP-1"),
                mode_index: 0,
            }
        );

        let outputs = vec![DisplayOutputInfo {
            id: 1,
            name: String::from("DP-1"),
            enabled: true,
            connected: true,
            current_mode_id: String::from("2"),
            scale_percent: 100,
            hdr_enabled: false,
            sdr_icc_path: String::new(),
            hdr_icc_path: String::new(),
            color_profile_source: String::from("sRGB"),
            hdr_color_profile_source: String::from("EDID"),
            color_space: ColorSpaceKind::Rgb,
            color_range: ColorRangeKind::Full,
            vibrance: 0,
            modes: vec![
                DisplayModeInfo {
                    id: String::from("2"),
                    width: 1920,
                    height: 1080,
                    refresh_mhz: 179_999,
                    is_current: true,
                    is_preferred: false,
                    is_custom: false,
                },
                DisplayModeInfo {
                    id: String::from("32"),
                    width: 1280,
                    height: 1080,
                    refresh_mhz: 169_908,
                    is_current: false,
                    is_preferred: false,
                    is_custom: true,
                },
            ],
        }];

        let spec = parse_mode_spec("1280x1080@170Hz").unwrap();
        assert_eq!(
            resolve_mode_id_from_outputs(&outputs, "DP-1", spec).unwrap(),
            "32"
        );
        let missing = parse_mode_spec("1280x1024@144Hz").unwrap();
        let err = resolve_mode_id_from_outputs(&outputs, "DP-1", missing).unwrap_err();
        assert!(err.to_string().contains("add-mode DP-1 1280 1024 144000"));
    }

    #[test]
    fn parse_display_args_rejects_malformed_outputs_mode_ids_and_tokens() {
        assert!(parse_display_args(&s(&["apply-mode", "-bad", "2"])).is_err());
        assert!(parse_display_args(&s(&["apply-mode", "DP-1", ""])).is_err());
        assert!(parse_display_args(&s(&["apply-mode", "DP-1", "#"])).is_err());
        assert!(parse_display_args(&s(&["apply-mode", "DP-1", "2 3"])).is_err());
        assert!(parse_display_args(&s(&["apply-mode", "DP-1", "1280x1080@abc"])).is_err());
        assert!(parse_display_args(&s(&["confirm", ""])).is_err());
        assert!(parse_display_args(&s(&["confirm", "bad token"])).is_err());
        assert!(parse_display_args(&s(&["set-vibrance", "DP-1", "9999"])).is_err());
        assert!(parse_display_args(&s(&["add-mode", "DP-1", "100", "100", "170Hz"])).is_err());
    }

    #[test]
    fn format_apply_mode_and_pending_outputs_include_confirm_and_revert_commands() {
        let none_text = format_pending_output(&PendingDisplayChange::none());
        assert_eq!(none_text, "Nenhuma mudanca de display pendente.");

        let pending = PendingDisplayChange {
            active: true,
            token: String::from("disp-abc-1"),
            output_name: String::from("DP-1"),
            summary: String::from("saida DP-1: modo 2 -> 32"),
            expires_unix_secs: 1_700_000_015,
        };
        let apply_text = format_apply_mode_output(&pending);
        assert!(apply_text.contains("nvpanel-cli display confirm disp-abc-1"));
        assert!(apply_text.contains("nvpanel-cli display revert"));
        assert!(apply_text.contains("15 segundos"));

        let pending_text = format_pending_output(&pending);
        assert!(pending_text.contains("nvpanel-cli display confirm disp-abc-1"));
        assert!(pending_text.contains("nvpanel-cli display revert"));
    }

    #[test]
    fn should_fallback_edid_to_kde_never_masks_polkit_access_denied() {
        let polkit_denied = zbus::Error::FDO(Box::new(zbus::fdo::Error::AccessDenied(
            String::from("autorizacao Polkit negada"),
        )));
        let polkit_unavailable = zbus::Error::FDO(Box::new(zbus::fdo::Error::AccessDenied(
            String::from(
                "falha ao consultar autoridade Polkit (fail-closed): ServiceUnknown org.freedesktop.PolicyKit1",
            ),
        )));
        let auth_failed = zbus::Error::FDO(Box::new(zbus::fdo::Error::AuthFailed(String::from(
            "auth failed",
        ))));
        assert!(!should_fallback_edid_to_kde(&polkit_denied));
        assert!(!should_fallback_edid_to_kde(&polkit_unavailable));
        assert!(!should_fallback_edid_to_kde(&auth_failed));

        let service_unknown = zbus::Error::FDO(Box::new(zbus::fdo::Error::ServiceUnknown(
            String::from("org.nvpanel.Daemon"),
        )));
        let debugfs_unavail = zbus::Error::FDO(Box::new(zbus::fdo::Error::Failed(String::from(
            "debugfs edid_override indisponivel",
        ))));
        assert!(should_fallback_edid_to_kde(&service_unknown));
        assert!(should_fallback_edid_to_kde(&debugfs_unavail));
    }
}
