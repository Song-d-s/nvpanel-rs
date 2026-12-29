# CI: Workflow Gemini Code Review no PR #3

Data: 2026-12-28
Branch: `fix/audit-p1-security-ui-canvas` (PR #3)

## Resumo das Alteracoes

- **`.github/workflows/gemini-code-review.yml`**:
  - Adicionado workflow `"Gemini Code Review"` acionado em `pull_request` (`opened`, `synchronize`, `ready_for_review`) usando `petarzarkov/gemini-code-review-action@v1.1.3`.
  - Configurado com `model: gemini-2.5-flash`, `timeout-minutes: 10`, `language: Brazilian Portuguese`, `enable_conversation_context: true`, `skip_draft_prs: true` e exclusoes para workspace Rust (`Cargo.lock`, `target/**`, `*.md`, assets, headers vendorizados e arquivos gerados).
  - Aplicadas permissoes minimas (`contents: read`, `pull-requests: write`), `concurrency` por numero do PR com `cancel-in-progress: true` e bloqueio de forks e drafts no `if:` do job.
