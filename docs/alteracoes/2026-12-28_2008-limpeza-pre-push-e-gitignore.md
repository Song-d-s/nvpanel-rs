# Auditoria de Higiene Pre-Push e Blindagem do .gitignore (2026-12-28)

## Contexto e Medicao Inicial
- Branch atual: `main` em `07aba66`, sincronizada com `origin/main` (`git diff --name-only origin/main...HEAD | wc -l` = `0`).
- `git status --short` inicial: limpo (`0` modificados, `0` untracked).
- Total de arquivos rastreados no repositorio: `190` (todos legitimos: crates do workspace, testes, headers NVIDIA MIT, `system/`, `packaging/arch/`, `scripts/` e documentacao versionada; `0` artefatos removidos com `git rm --cached`).

## 1. Removidos Localmente e Padroes Ignorados
### Removidos localmente (artefatos nao rastreados)
- `packaging/arch/nvpanel-rs-0.1.0-1-x86_64.pkg.tar.zst` (12M, pacote gerado por `makepkg`).
- `packaging/arch/pkg/` (37M, diretorio temporario de build `makepkg`).
- `packaging/arch/src/` (diretorio temporario vazio de `makepkg`).
- `.tmp-verify/` (14M, logs temporarios de validacao, 7 screenshots `01_overview.png`..`07_logs_diagnostics.png`, scripts avulsos e binario solto `vf_probe_bin`).

### Mantidos intencionalmente (ja ignorados pelo Git)
- `target/` (cache de compilacao Cargo, mantido para builds incrementais).
- `.ref/` (referencia local `lact_nvapi.rs`, documentada em `docs/CONTEXTO_PROJETO.md`).
- `.github/modernize/` (hooks locais de extensao do VS Code, ignorados localmente e tambem cobertos no `.gitignore` da raiz).
- Todos os arquivos de codigo-fonte, `headers/`, `system/` e docs versionados permaneceram intactos.

### Blindagem do `.gitignore` na raiz
Adicionados ou consolidados padroes para:
- Build/cache Rust e dumps: `/target/`, `**/*.rs.bk`, `*.profraw`, `*.profdata`, `*.dmp`, `vgcore.*`.
- Empacotamento Arch/`makepkg`: `*.pkg.tar.zst`, `*.pkg.tar.zst.sig`, `*.pkg.tar.xz`, `*.pkg.tar.xz.sig`, `packaging/arch/pkg/`, `packaging/arch/src/` (escopo restrito a `packaging/arch/` para nunca afetar `crates/*/src/` ou `tests/src/`).
- Logs, temporarios e backups: `*.log`, `*.tmp`, `*.bak`, `*.orig`, `*.rej`, `*.swp`, `*.swo`, `*~`.
- Screenshots de teste e pastas temporarias: `.tmp-verify/`, `.tmp*/`, `screenshots/`, `/*.png`, `/*.jpg`, `/*.jpeg`, `/*.webp`.
- Contexto local de agentes/IDE e SO: `.planning/`, `.gemini/`, `.claude/`, `.cursor/`, `.codex/`, `.github/modernize/`, `.vscode/*` (preservando `extensions.json`, `settings.json`, `tasks.json` e `launch.json`), `.DS_Store`, `Thumbs.db`.
- Verificado `git ls-files -c -i --exclude-standard`: `0` colisoes com arquivos rastreados.

## 2. Contagem Exata de Arquivos para o PR
- Commits a frente de `origin/main`: `0` arquivos (`git diff --name-only origin/main...HEAD | wc -l` = `0`).
- Alteracoes no working tree: `2` arquivos (`.gitignore` modificado + `docs/alteracoes/2026-12-28_2008-limpeza-pre-push-e-gitignore.md` novo).
- Total que entraria em um PR neste estado: **`2` arquivos** (muito abaixo da trava de 100 arquivos do CodeRabbit e da meta de 60).

## 3. Status dos Checks do Cargo
- `cargo fmt --check`: OK (exit 0).
- `cargo clippy --workspace --all-targets`: OK (exit 0, 0 warnings).
- `cargo test --workspace`: OK (exit 0, `359 passed; 0 failed; 3 ignored`).
