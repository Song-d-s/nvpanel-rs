# Higiene de Branch, Complemento do .gitignore e Configuracao do CodeRabbit (2026-12-28)

## 1. Higiene de Branch e Conferencia do Relatorio Anterior
- Estado inicial conferido: branch `main` com `.gitignore` modificado e `docs/alteracoes/2026-12-28_2008-limpeza-pre-push-e-gitignore.md` untracked.
- Criada e ativada a branch `chore/repo-hygiene-coderabbit-guard` (`git switch -c chore/repo-hygiene-coderabbit-guard`), preservando todas as alteracoes locais sem `git push`.
- Confirmado que `2026-12-28_2008-limpeza-pre-push-e-gitignore.md` ja estava dentro de `docs/alteracoes/` (nao solto na raiz), dispensando movimentacao.

## 2. Complemento Cirurgico do `.gitignore`
Preservadas todas as regras preexistentes (incluindo `/target/`, `.ref/`, `.github/modernize/`, `packaging/arch/pkg/`, `packaging/arch/src/`, `.tmp-verify/` e as excecoes de `.vscode/`) e acrescentados os padroes faltantes:
- **Rust e profiling**: nota explicita mantendo `Cargo.lock` rastreado (workspace de binarios), `**/target/`, `flamegraph.svg`, `perf.data`, `perf.data.old`, `core`, `core.*`.
- **C / FFI / bindgen**: `compile_commands.json`, `.cache/`, `*.o`, `*.so`, `*.a`, `*.out`.
- **Arch / `makepkg`**: `*.pkg.tar.gz`, `*.src.tar.gz`, `/pkg/`, `/dist/`, `aur/**/pkg/`, `aur/**/src/` (sem afetar `crates/*/src/` nem `tests/src/`).
- **Agentes, editores e ambiente**: `.antigravity/`, `.agents/cache/`, `.agents/tmp/`, `*.agent.log`, `*.code-workspace`, `.zed/`, `.env`, `.env.local`, `.env.*.local`.

### Validacao de Colisoes
- `git ls-files | wc -l`: `190` arquivos rastreados.
- `git ls-files -c -i --exclude-standard`: `0` colisoes.
- `git check-ignore -v Cargo.lock crates/nvpanel-core/src/lib.rs tests/src/lib.rs`: nenhuma correspondencia (todos mantidos rastreados).

## 3. Configuracao do `.coderabbit.yaml`
- Criado `.coderabbit.yaml` na raiz do repositorio com `language: pt-BR`, `high_level_summary: true`, `collapse_walkthrough: false` e `path_filters` excluindo `Cargo.lock`, `headers/**`, `.planning/**`, `.ref/**`, `.tmp-verify/**`, `.github/modernize/**`, `**/target/**`, `**/*.pkg.tar.zst` e `**/*.log`.
- Sintaxe YAML validada com sucesso via `python3` (`yaml.safe_load`).

## 4. Estado Final do Repositorio
- Branch ativa: `chore/repo-hygiene-coderabbit-guard`.
- Working tree (`4` itens, sem commit e sem `git push`):
  - `M .gitignore`
  - `?? .coderabbit.yaml`
  - `?? docs/alteracoes/2026-12-28_2008-limpeza-pre-push-e-gitignore.md`
  - `?? docs/alteracoes/2026-12-28_2015-higiene-branch-gitignore-coderabbit.md`
