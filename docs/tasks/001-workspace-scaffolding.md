# 001 — Scaffolding do workspace Cargo + verificação local + CI

| Campo | Valor |
|---|---|
| Status | `todo` |
| Agente | |
| Branch | `agent/001-workspace-scaffolding` |
| Depende de | — |
| Estimativa | P |

## Contexto
WheelJoy é um middleware em Rust (Windows) que lê gamepad + telemetria do Assetto Corsa EVO e envia direção
assistida para um dispositivo virtual. Leia `AGENTS.md` (seções 2–4) antes de começar. Hoje o repositório só tem
documentação; esta tarefa cria o esqueleto do workspace que todas as próximas tarefas vão usar.

## Objetivo
Workspace Cargo compilando, com 3 crates vazias (mas válidas), lints e formatação configurados, um script de
verificação local e CI no GitHub Actions rodando os 4 comandos de `AGENTS.md` §3.

## Escopo
**Pode criar/alterar:**
- `Cargo.toml` (raiz, workspace)
- `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.gitattributes`
- `crates/core/**` (pacote `wheeljoy-core`, lib)
- `crates/telemetry/**` (pacote `wheeljoy-telemetry`, lib)
- `tools/telemetry-dump/**` (pacote `telemetry-dump`, bin)
- `scripts/check.ps1`
- `.github/workflows/ci.yml`
- `.gitignore` (apenas acrescentar linhas, se necessário)

**Não pode alterar:** qualquer outra coisa (em especial `docs/`, `AGENTS.md`, `CLAUDE.md`, `_external/`).

## Requisitos
1. **Workspace** (`Cargo.toml` raiz):
   - `resolver = "3"`, `members = ["crates/*", "tools/*"]`.
   - `[workspace.package]`: `edition = "2024"`, `license = "MIT"`, `repository = "https://github.com/gabrielcorreabsb/WheelJoy"`,
     `rust-version` = versão estável atual que você usar; crates herdam com `.workspace = true`.
   - `[workspace.lints.rust]`: `unsafe_op_in_unsafe_fn = "deny"`, `missing_debug_implementations = "warn"`.
   - `[workspace.lints.clippy]`: `unwrap_used = "warn"`, `expect_used = "warn"`, `panic = "warn"`,
     `undocumented_unsafe_blocks = "warn"`, `float_cmp = "warn"`. Todas as crates: `[lints] workspace = true`.
   - `[workspace.dependencies]` vazio por enquanto (só a seção, para tarefas futuras centralizarem versões).
   - Perfil `release`: `lto = "thin"`, `codegen-units = 1`, `debug = "line-tables-only"`.
2. `clippy.toml`: `allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`, `allow-panic-in-tests = true`.
3. `rust-toolchain.toml`: `channel = "stable"`, `components = ["rustfmt", "clippy"]`.
4. `rustfmt.toml`: `max_width = 110` (nada além disso).
5. `.gitattributes`: `* text=auto eol=lf` e `*.ps1 text eol=crlf`.
6. **Crates:**
   - `wheeljoy-core`: `lib.rs` com `#![forbid(unsafe_code)]`, doc-comment do crate e um teste trivial.
   - `wheeljoy-telemetry`: `lib.rs` com doc-comment do crate (o `unsafe` será permitido aqui na tarefa 002) e teste trivial.
   - `telemetry-dump`: `main.rs` que imprime `telemetry-dump <versão>` e sai com código 0. Pode ter
     `#![allow(clippy::unwrap_used, clippy::expect_used)]` com comentário (ferramenta CLI, AGENTS.md §4).
7. `scripts/check.ps1`: roda em sequência `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace`, `cargo build --workspace`; para no primeiro erro e retorna código ≠ 0; compatível com
   Windows PowerShell 5.1 (sem `&&`, sem `??`).
8. `.github/workflows/ci.yml`: em `push` e `pull_request`; `runs-on: windows-latest`; `dtolnay/rust-toolchain@stable`
   (com rustfmt, clippy); `Swatinem/rust-cache@v2`; executa os 4 comandos.

## Critérios de aceite
- [ ] `powershell -File scripts/check.ps1` termina com código 0 numa máquina Windows limpa.
- [ ] `cargo run -p telemetry-dump` imprime a versão.
- [ ] Introduzir um `unwrap()` em código não-teste de `wheeljoy-core` faz o clippy falhar (verifique e reverta).
- [ ] CI configurado (o arquivo é válido; pode não ter rodado ainda).
- [ ] Nenhuma dependência externa adicionada.

## Notas técnicas / armadilhas
- Edition 2024 exige Rust ≥ 1.85.
- Não crie ainda `input/`, `output/`, `app/` — virão em tarefas próprias.

---
## Entrega (preenchida pelo agente)
**Resumo:**
**Decisões tomadas:**
**Desvios do escopo/requisitos (e por quê):**
**Como testar:**
**Pendências / sugestões de próximas tarefas:**
**Bloqueios:**

---
## Revisão (preenchida pelo orquestrador)
**Resultado:**
**Comentários:**
