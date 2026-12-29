# Relatorio de Alteracoes: Polimento Open Source, CI, Screenshots e README

- **Data:** 2026-12-29 20:46
- **Branch:** `chore/open-source-polish-readme` (criada a partir de `main`, sem commits automaticos e sem `git push`)

## Resumo por Worker e Fase

### Worker A: Higiene da Raiz, `.gitignore`, Metadados e Auditoria de Branches
- Removido o arquivo lixo nao rastreado `docs/alteracoes/recentlyused:⁄locations.desktop`.
- Criado `docs/reports/` e movidos via `git mv`:
  - `DIAGNOSTIC_REPORT.md` -> `docs/reports/DIAGNOSTIC_REPORT.md`
  - `FULL-REVIEW.md` -> `docs/reports/FULL-REVIEW.md`
  - `E2E_JUDGE_CERTIFICATION.md` -> `docs/reports/E2E_JUDGE_CERTIFICATION.md`
- Auditoria de referencias com `rg`: nenhuma referencia em `crates/`, `scripts/`, `packaging/`, `.github/` ou `Cargo.toml` (apenas referencias historicas em docs protegidos e logs antigos em `docs/alteracoes/`, mantidos intactos).
- `.gitignore` validado com `git check-ignore -v`: `docs/assets/*.png` nao e ignorado, enquanto `/*.png` na raiz continua bloqueado (nenhuma alteracao necessaria).
- Analise de MSRV (`Cargo.toml` mantido intacto): `rustc 1.100.1` local; maior `rust_version` declarada nas dependencias Linux e `1.89` (`zbus 6.7.0`, `uuid 1.29.3`), porem 96 crates externas omitem `rust-version` e nenhum `rustc 1.89` esta instalado para validacao empirica; alem disso os manifests membros nao herdam `rust-version.workspace = true`.
- Auditoria de branches locais antigas (somente leitura, nenhuma removida):
  - `e2e-judge/2026-12-20` (`f05162d`): 0 commits exclusivos (`git merge-base --is-ancestor` = sim, 100% contida na `main`).
  - `fix/runtime-vf-ui-2026-12-20` (`83fd7ba`): 0 commits exclusivos (`git merge-base --is-ancestor` = sim, 100% contida na `main`).

### Worker B: Correcao de String Obsoleta em `nvpanel-ui`
- `crates/nvpanel-ui/src/views/vf_curve.rs`: substituida a string antiga que citava `VF_WRITE_VALIDATED=false` / validacao empirica como root na GTX 1060 pela constante `VF_READONLY_NOTICE` (`"Escrita da curva V/F desabilitada pelo daemon em execucao (vf_write_validated = false). Leitura e inspecao NvAPI permanecem disponiveis."`).
- Adicionado teste unitario `views::vf_curve::tests::vf_readonly_notice_is_neutral_and_hardware_agnostic`.
- Varredura `rg` em `crates/nvpanel-ui/`: nenhuma outra string obsoleta de V/F ou cantos `0.0` encontrada.

### Worker C: GitHub Actions CI e `SECURITY.md`
- Criado `.github/workflows/ci.yml` (`push` na `main` e `pull_request` em `ubuntu-latest`), com `concurrency`, 13 pacotes apt verificados (`binutils`, `clang`, `dbus`, `desktop-file-utils`, `libclang-dev`, `liblcms2-dev`, `libx11-dev`, `libx11-xcb-dev`, `lld`, `llvm-dev`, `pkg-config`, `python3`, `ripgrep`), symlink de compatibilidade multiarch `/usr/lib/x86_64-linux-gnu/liblcms2.so.2 -> /usr/lib/liblcms2.so.2` para `e2e_06_icc_lcms2`, `dtolnay/rust-toolchain@stable` (`rustfmt`, `clippy`), `Swatinem/rust-cache@v2` e execucao direta de `./scripts/ci-check.sh`.
- Criado `SECURITY.md` na raiz em ingles documentando versoes suportadas, arquitetura de isolamento em 3 fronteiras, controles de producao (`test-backend` auditado por `nm`/`strings`, trava dupla de ABI NVKMS, watchdog `/var/lib/nvpanel/applying.lock` + `nvpanel.safe=1`, rollback atomico, armazenamento XDG privado sem `/tmp`) e canal privado de reporte via GitHub Security Advisories.

### Worker D: Captura de Screenshots Reais em `docs/assets/`
- Capturadas e inspecionadas visualmente 4 telas reais via `spectacle -b -n -a -o` na sessao KDE Plasma 6 Wayland (`WAYLAND_DISPLAY=wayland-1`, `nvpanel-daemon.service` e `nvpanel-kde.service` ativos, binario `target/debug/nvpanel-ui` com `NVPANEL_START_SCREEN`), todas em `1328 x 937` PNG RGBA, sem sobreposicao ou dados pessoais:
  - `docs/assets/overview.png` (`162,133 bytes`)
  - `docs/assets/vf-curve.png` (`133,573 bytes`)
  - `docs/assets/fan-control.png` (`102,953 bytes`)
  - `docs/assets/display-color.png` (`130,506 bytes`)
- Nenhuma tela pendente de captura manual; zero processos `nvpanel-ui` orfaos restantes.

### Fase 2 e Fase 3: `README.md` e Gate Final
- `README.md` reescrito integralmente em ingles tecnico (header centralizado com logo SVG e badges `flat-square`, Hero `docs/assets/overview.png` com nota sobre UI em `pt-BR`, Key Features, Interface Gallery 2x2, diagrama ASCII de arquitetura e modelo de seguranca, matriz honesta de compatibilidade de hardware/driver, instalacao `./install.sh`, exemplos CLI verificados contra `crates/nvpanel-cli/src/`, Testing & Quality Gate, Emergency Recovery, workspace layout, links e licencas).
- Verificados 14 links/imagens relativos em `README.md` (todos existentes), 0 emojis e 0 travessoes em `README.md`, `SECURITY.md`, `.github/workflows/ci.yml` e `vf_curve.rs`.
- Gate `./scripts/ci-check.sh` aprovado de `[0/6]` a `[6/6]` (exit 0, 0 warnings no Clippy, **385 passed, 0 failed, 3 ignored**).
