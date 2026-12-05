# AGENTS.md — WheelJoy

Instruções para **qualquer agente de código** (Codex, Claude, Gemini, Cursor, etc.) que trabalhe neste repositório.
Leia este arquivo inteiro antes de começar. Em caso de conflito, a especificação da tarefa (`docs/tasks/NNN-*.md`)
prevalece sobre este arquivo, e este prevalece sobre suposições suas.

## 1. O projeto
Middleware externo para Windows que torna jogável com gamepad o **Assetto Corsa EVO** (e, no futuro, outros simuladores),
inspirado no *Advanced Gamepad Assist* (AGA) do AC1.

```
Gamepad físico ──(HidHide esconde do jogo)──> [app] <── telemetria (shared memory, só leitura)
                                                │  algoritmo de direção (wheeljoy-core)
                                                ▼
                                    Dispositivo virtual (vJoy volante | ViGEm X360) ──> jogo
```

Documentos de referência (leia os relevantes à sua tarefa):
- `docs/plano_inicial_ac_evo_gamepad_assist.md` — visão e roadmap original.
- `docs/acevo_shared_memory_layout.md` — layout da shared memory do EVO + mapeamento AGA → EVO.
- `_external/Advanced Gamepad Assist/` — código Lua original do AGA (**somente leitura, referência**).
  **Não versionado** (licença de terceiros): se não existir no seu clone, obtenha em
  <https://github.com/adam10603/AC-Advanced-Gamepad-Assist> e coloque nessa pasta.
  Núcleo: `extension/lua/joypad-assist/Advanced Gamepad Assist/assist.lua` (`calcCorrectedSteering`),
  `AGALib.lua` (`SmoothTowards`), `CarPerformanceData.lua` (aprendizado do slip-alvo).

## 2. Estrutura (alvo)
```
Cargo.toml                 # workspace
crates/
  core/                    # [wheeljoy-core] matemática pura: smoothers, assist de direção, learner. SEM I/O, SEM unsafe, SEM deps de SO
  telemetry/               # [wheeljoy-telemetry] trait TelemetrySource + VehicleState; módulos acevo/ (MMF Win32) e replay/
  input/                   # [wheeljoy-input] leitura de gamepads (SDL3), rumble
  output/                  # [wheeljoy-output] trait VirtualDevice; vjoy/ e vigem/
  app/                     # [wheeljoy, binário wheeljoy.exe] loop 500 Hz, UI egui, perfis TOML
tools/
  telemetry-dump/          # CLI de diagnóstico da shared memory
docs/
  tasks/                   # especificações de tarefas (uma por arquivo) — ver _TEMPLATE.md
  decisions/               # ADRs curtos (NNNN-titulo.md) para decisões de arquitetura
```
Não crie crates/pastas fora disso sem estar previsto na tarefa.

## 3. Comandos
```powershell
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```
**Toda entrega precisa passar nos quatro.** Se algum teste exigir o jogo/driver rodando, marque-o com `#[ignore]`
e descreva como rodá-lo manualmente.

## 4. Convenções de código
- **Rust estável**, edition 2024. `rustfmt` padrão. Sem `#[allow(clippy::...)]` sem comentário justificando.
- **Idioma:** código, identificadores, comentários e mensagens de commit em **inglês**; documentação em `docs/` em **português**.
- **Unidades nos nomes**: `speed_mps`, `slip_angle_deg`, `yaw_rate_rads`, `load_n`, `dt_s`. Nunca um `f32` de ângulo sem sufixo.
  - Structs *raw* da shared memory espelham o jogo (radianos). `VehicleState` normalizado usa **graus** para ângulos
    (para casar com as constantes do AGA). A conversão acontece **só** no adaptador do jogo.
- **Ordem das rodas:** `[FL, FR, RL, RR]` sempre (índices 0..3).
- **Hot loop (500 Hz)**: proibido alocar (`Vec::push`, `String`, `format!`, `Box`), travar mutex disputado,
  fazer I/O de disco ou log síncrono. Use buffers pré-alocados, `arc-swap`/canais lock-free, log via ring buffer.
- **Sem `panic!`/`unwrap()`/`expect()`** em código de runtime (permitido em testes e em `main` de ferramentas CLI).
  Valores numéricos de entrada externa passam por guarda (`NaN`/`inf` → fallback), como o `numberGuard` do AGA.
- **`unsafe`** só em `telemetry` (mapeamento de memória) e `output` (FFI vJoy/ViGEm), sempre com comentário `// SAFETY:`.
- Structs `#[repr(C)]` de shared memory: **asserção de tamanho em tempo de compilação**
  (`const _: () = assert!(size_of::<T>() == N);`) para cada sub-struct com tamanho documentado.
- **Dependências novas**: só se a tarefa permitir ou com justificativa explícita na entrega (licença compatível: MIT/Apache/BSD/Zlib).

## 5. Port do AGA (regras específicas)
- Reimplemente a **matemática**; cite a origem em doc-comment: `/// Port of AGA assist.lua::calcCorrectedSteering`.
- Preserve constantes numéricas do original e comente a origem; não "melhore" fórmulas na mesma tarefa do port.
  Mudanças de comportamento vão em tarefa separada.
- Testes do port devem comparar com **vetores de referência** gerados do Lua original (`crates/core/tests/fixtures/`),
  tolerância documentada (normalmente `1e-5`).
- Onde o EVO não fornece um dado que o AGA usa (ex.: `ndSlip`), **não invente silenciosamente**: deixe a entrada
  explícita na API e documente o substituto em `docs/decisions/`.

## 6. Limites (NÃO faça)
- Não modificar nada em `_external/`.
- Não escrever na memória do jogo, injetar DLL, hookar processos ou contornar anti-cheat. Shared memory é **somente leitura**.
- Não commitar binários, dumps grandes (> 1 MB), drivers ou SDKs de terceiros. Gravações de telemetria vão em `recordings/` (ignorado pelo git).
- Não alterar arquivos fora do escopo listado na tarefa. Se for necessário, pare e reporte.
- Não fazer push/merge em `main`. Não reescrever histórico.

## 7. Fluxo de trabalho com tarefas
1. Cada tarefa tem um arquivo `docs/tasks/NNN-slug.md` (escrito pelo orquestrador). Leia-o por inteiro.
2. Trabalhe no branch `agent/NNN-slug` (ou worktree equivalente).
3. Commits pequenos e atômicos, mensagem no formato `area: resumo` (ex.: `core: port SmoothTowards`; área = pasta da crate).
4. Ao terminar, **preencha a seção "Entrega" da própria tarefa** (o que foi feito, decisões, desvios, como testar,
   pendências) e mude o status para `review`.
5. Se ficar bloqueado (informação ausente, contradição, necessidade de mexer fora do escopo): pare, registre em
   "Entrega → Bloqueios" e mude o status para `blocked`. Não chute.

## 8. Definição de pronto
- [ ] Critérios de aceite da tarefa atendidos.
- [ ] `build`, `test`, `clippy -D warnings`, `fmt --check` passando.
- [ ] Testes novos cobrindo o comportamento (lógica pura = teste unitário obrigatório).
- [ ] Docs atualizadas se a mudança afeta arquitetura, layout de memória ou configuração.
- [ ] Seção "Entrega" preenchida.
