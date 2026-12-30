//! E2E 04: Rejeicao silenciosa do KWin 6 (exit code 0 sem aplicar modo ou ICC).
//! Sobe `nvpanel-kde` real contra `FakeKScreenDoctor` no `PATH` e verifica que
//! `ApplyMode` e `ApplyColorCalibration` falham explicitamente.

use nvpanel_core::{ColorCalibration, ColorProfileTarget};
use nvpanel_e2e::{
    connect_bus, spawn_kde_daemon, wait_for_kde_ready, FakeKScreenDoctor, KdeE2eProxy,
    KdeLaunchConfig, PrivateDbus, TempDir,
};
use std::time::Duration;

const SAMPLE_KSCREEN_JSON: &str = r#"{
  "outputs": [
    {
      "id": 1,
      "name": "DP-1",
      "enabled": true,
      "connected": true,
      "currentModeId": "1",
      "preferredModes": ["1"],
      "scale": 1.0,
      "hdr": false,
      "modes": [
        { "id": "1", "size": { "width": 1920, "height": 1080 }, "refreshRate": 60.0 },
        { "id": "2", "size": { "width": 1920, "height": 1080 }, "refreshRate": 144.0 }
      ],
      "customModes": []
    }
  ]
}"#;

const SAMPLE_KSCREEN_TEXT_SRGB: &str = "\
Output: 1 DP-1
    enabled
    connected
    Modes:  1:1920x1080@60*!  2:1920x1080@144
    Color profile source: sRGB
";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kwin_silent_rejection_fails_apply_mode_and_color_calibration() {
    let workdir = TempDir::new("e2e04").unwrap();
    let session_bus = PrivateDbus::start_session_bus("e2e04").unwrap();

    let fake_kscreen = FakeKScreenDoctor::create(
        workdir.path(),
        SAMPLE_KSCREEN_JSON,
        SAMPLE_KSCREEN_TEXT_SRGB,
    )
    .unwrap();

    let mut kde = spawn_kde_daemon(&KdeLaunchConfig {
        session_bus_address: session_bus.address().to_owned(),
        path_env: fake_kscreen.path_env(),
        xdg_config_home: workdir.path().join("xdg-config"),
        xdg_data_home: workdir.path().join("xdg-data"),
        stderr_log_path: Some(workdir.path().join("kde.stderr.log")),
    })
    .unwrap();

    let client = connect_bus(session_bus.address()).await.unwrap();
    if let Err(err) = wait_for_kde_ready(&client, Duration::from_secs(10)).await {
        let stderr = kde.read_stderr();
        kde.kill_and_wait();
        panic!("nvpanel-kde nao ficou pronto: {err}\nstderr:\n{stderr}");
    }
    let proxy = KdeE2eProxy::new(&client).await.unwrap();

    // Caso 1: `kscreen-doctor` retorna exit 0, mas `currentModeId` permanece "1".
    fake_kscreen.clear_calls().unwrap();
    let mode_err = proxy
        .apply_mode("DP-1", "2")
        .await
        .expect_err("ApplyMode deve falhar quando KWin mantem currentModeId antigo");
    let mode_msg = mode_err.to_string();
    assert!(
        mode_msg.contains('1') && mode_msg.contains('2'),
        "mensagem de erro de ApplyMode nao reportou divergencia de modo: {mode_msg}"
    );

    let pending = proxy.get_pending_change().await.unwrap();
    assert!(
        !pending.active,
        "ApplyMode rejeitado silenciosamente nao deve deixar mudanca pendente ativa"
    );
    let outputs = proxy.list_outputs().await.unwrap();
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].current_mode_id, "1");
    let mode_calls = fake_kscreen.calls();
    assert!(mode_calls.iter().any(|c| c.contains("output.DP-1.mode.2")));

    // Caso 2: `kscreen-doctor` retorna exit 0, mas `-o` mantem `Color profile source: sRGB`.
    fake_kscreen.clear_calls().unwrap();
    let cal = ColorCalibration {
        brightness_milli: 20,
        contrast_milli: 1050,
        gamma_r_milli: 1100,
        gamma_g_milli: 1000,
        gamma_b_milli: 950,
    };
    let color_err = proxy
        .apply_color_calibration("DP-1", ColorProfileTarget::Sdr, &cal)
        .await
        .expect_err(
            "ApplyColorCalibration deve falhar quando KWin mantem Color profile source: sRGB",
        );
    let color_msg = color_err.to_string();
    assert!(
        color_msg.contains("sRGB") || color_msg.contains("ICC"),
        "mensagem de erro de calibracao inesperada: {color_msg}"
    );
    let color_calls = fake_kscreen.calls();
    assert!(
        color_calls
            .iter()
            .any(|c| c.contains("output.DP-1.iccprofile.") && c.contains("colorProfileSource.ICC")),
        "esperava chamada com iccprofile e colorProfileSource.ICC, obteve: {color_calls:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_display_add_mode_apply_mode_string_rejection_and_revert_e2e() {
    use nvpanel_e2e::resolve_debug_bin;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let workdir = TempDir::new("e2e04-cli").unwrap();
    let session_bus = PrivateDbus::start_session_bus("e2e04-cli").unwrap();

    let bin_dir = workdir.path().join("fake-kscreen-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let calls_log = workdir.path().join("kscreen_calls.log");
    let state_file = workdir.path().join("current_mode.txt");
    fs::write(&calls_log, "").unwrap();
    fs::write(&state_file, "1").unwrap();

    // Fake stateful kscreen-doctor:
    // - modo 1 e 2 sao aceitos e atualizam currentModeId
    // - modo 32 (1280x1080@169.908 custom) e rejeitado silenciosamente (exit 0, mantem modo anterior)
    let script_path = bin_dir.join("kscreen-doctor");
    let script = format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$*\" >> '{calls}'\n\
         cur=\"$(cat '{state}')\"\n\
         case \"$1\" in\n\
           --json)\n\
             cat <<EOF\n\
{{\n\
  \"outputs\": [\n\
    {{\n\
      \"id\": 1,\n\
      \"name\": \"DP-1\",\n\
      \"enabled\": true,\n\
      \"connected\": true,\n\
      \"currentModeId\": \"$cur\",\n\
      \"preferredModes\": [\"1\"],\n\
      \"scale\": 1.0,\n\
      \"hdr\": false,\n\
      \"modes\": [\n\
        {{ \"id\": \"1\", \"size\": {{ \"width\": 1920, \"height\": 1080 }}, \"refreshRate\": 180.0 }},\n\
        {{ \"id\": \"2\", \"size\": {{ \"width\": 1920, \"height\": 1080 }}, \"refreshRate\": 144.0 }},\n\
        {{ \"id\": \"32\", \"size\": {{ \"width\": 1280, \"height\": 1080 }}, \"refreshRate\": 169.908, \"custom\": true }}\n\
      ],\n\
      \"customModes\": [\"32\"]\n\
    }}\n\
  ]\n\
}}\n\
EOF\n\
             exit 0\n\
             ;;\n\
           -o)\n\
             printf 'Output: 1 DP-1\\n    enabled\\n    connected\\n    Color profile source: sRGB\\n    Custom modes:\\n        0: 1280x1080@169.91\\n'\n\
             exit 0\n\
             ;;\n\
           output.DP-1.mode.1)\n\
             printf '1' > '{state}'\n\
             exit 0\n\
             ;;\n\
           output.DP-1.mode.2)\n\
             printf '2' > '{state}'\n\
             exit 0\n\
             ;;\n\
           output.DP-1.mode.32)\n\
             printf 'applying config failed! The driver rejected the output configuration\\n' >&2\n\
             exit 0\n\
             ;;\n\
           *)\n\
             exit 0\n\
             ;;\n\
         esac\n",
        calls = calls_log.display(),
        state = state_file.display()
    );
    fs::write(&script_path, script).unwrap();
    let mut perms = fs::metadata(&script_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script_path, perms).unwrap();

    let existing_path = std::env::var("PATH").unwrap_or_default();
    let path_env = format!("{}:{existing_path}", bin_dir.display());

    let mut kde = spawn_kde_daemon(&KdeLaunchConfig {
        session_bus_address: session_bus.address().to_owned(),
        path_env,
        xdg_config_home: workdir.path().join("xdg-config"),
        xdg_data_home: workdir.path().join("xdg-data"),
        stderr_log_path: Some(workdir.path().join("kde.stderr.log")),
    })
    .unwrap();

    let client = connect_bus(session_bus.address()).await.unwrap();
    if let Err(err) = wait_for_kde_ready(&client, Duration::from_secs(10)).await {
        let stderr = kde.read_stderr();
        kde.kill_and_wait();
        panic!("nvpanel-kde nao ficou pronto: {err}\nstderr:\n{stderr}");
    }

    let cli_bin = resolve_debug_bin("nvpanel-cli").unwrap();
    let run_cli = |args: &[&str]| {
        Command::new(&cli_bin)
            .args(args)
            .env("DBUS_SESSION_BUS_ADDRESS", session_bus.address())
            // Isola tambem o System D-Bus para evitar vazamento ao nvpanel-daemon do host.
            .env("DBUS_SYSTEM_BUS_ADDRESS", session_bus.address())
            .output()
            .expect("falha ao executar nvpanel-cli")
    };

    // 1. add-mode aceitando formato compacto 1280x1080@170Hz CVT-RB
    let add_out = run_cli(&[
        "display",
        "add-mode",
        "DP-1",
        "1280x1080@170Hz",
        "--timing",
        "reduced",
    ]);
    assert!(
        add_out.status.success(),
        "add-mode compacto falhou: {}",
        String::from_utf8_lossy(&add_out.stderr)
    );
    let logged = fs::read_to_string(&calls_log).unwrap();
    assert!(
        logged.contains("output.DP-1.addCustomMode.1280.1080.170000.reduced"),
        "kscreen-doctor nao recebeu addCustomMode esperado:\n{logged}"
    );

    // 2. apply-mode via string 1280x1080@170Hz resolve para modo 32 e falha na rejeicao do KWin/DRM
    let rej_out = run_cli(&["display", "apply-mode", "DP-1", "1280x1080@170Hz"]);
    assert!(
        !rej_out.status.success(),
        "apply-mode para modo 32 rejeitado deveria falhar"
    );
    let rej_err = String::from_utf8_lossy(&rej_out.stderr);
    assert!(
        rej_err.contains("32") && rej_err.contains("gamescope -w 1280 -h 1080"),
        "stderr deveria explicar rejeicao do modo 32 com sugestao gamescope:\n{rej_err}"
    );
    let pending_after_rej = run_cli(&["display", "pending"]);
    assert!(pending_after_rej.status.success());
    assert!(String::from_utf8_lossy(&pending_after_rej.stdout)
        .contains("Nenhuma mudanca de display pendente."));

    // 3. apply-mode com prefixo "#2" aplica, arma rollback 15s, aparece em pending e reverte para "1"
    let ok_out = run_cli(&["display", "apply-mode", "DP-1", "#2"]);
    assert!(
        ok_out.status.success(),
        "apply-mode #2 falhou: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    let ok_stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(ok_stdout.contains("Token de confirmacao:"));
    assert!(ok_stdout.contains("nvpanel-cli display confirm "));
    assert!(ok_stdout.contains("nvpanel-cli display revert"));
    assert_eq!(fs::read_to_string(&state_file).unwrap(), "2");

    let pending_active = run_cli(&["display", "pending"]);
    assert!(pending_active.status.success());
    let pending_stdout = String::from_utf8_lossy(&pending_active.stdout);
    assert!(pending_stdout.contains("Mudanca de display pendente:"));
    assert!(pending_stdout.contains("nvpanel-cli display revert"));

    let rev_out = run_cli(&["display", "revert"]);
    assert!(
        rev_out.status.success(),
        "revert falhou: {}",
        String::from_utf8_lossy(&rev_out.stderr)
    );
    assert_eq!(fs::read_to_string(&state_file).unwrap(), "1");
}
