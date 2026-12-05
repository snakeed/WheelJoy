# Índice de tarefas

Mantido pelo orquestrador (Claude Code). Cada tarefa tem um arquivo `NNN-slug.md` criado a partir de `_TEMPLATE.md`.
Itens sem arquivo ainda são **backlog** (não especificados).

| ID | Título | Fase | Status | Depende de | Agente |
|---|---|---|---|---|---|
| [001](001-workspace-scaffolding.md) | Scaffolding do workspace Cargo + verificação local + CI | 0 | done | — | |
| [002](002-telemetry-acevo-raw.md) | `telemetry`: structs raw do EVO (2 variantes de pack nos gráficos) + leitura MMF | 0 | done | 001 | |
| [003](003-telemetry-dump.md) | `tools/telemetry-dump`: info/layout/live/record + formato `.wjrec` | 0 | done | 002 | |
| 004 | `core`: port de `AGALib` (SmoothTowards, clampEased, …) + gerador de fixtures Lua | 2 | backlog | 001 | |
| 005 | `input`: leitura de gamepad via SDL3 (Xbox/DualSense/DS4) | 1 | backlog | 001 | |
| 006 | `output`: `VirtualDevice` + vJoy (FFI) + ViGEm X360 | 1 | backlog | 001 | |
| 007 | `app`: loop 500 Hz com medição de jitter, pipeline 1:1 | 1 | backlog | 005, 006 | |
| 008 | `core`: port de `calcCorrectedSteering` + taxa por velocidade + fade-in + preset "filter" | 2 | backlog | 004 | |
| 009 | `telemetry`: `VehicleState` normalizado + adaptador EVO (ângulo real das rodas via `tyreContactHeading`) | 2 | backlog | 003 | |
| 010 | Learner de slip-alvo sem `ndSlip` (via `fy` × `slipAngle`) + validação com replays | 2 | backlog | 008, 009 | |
| 011 | UI egui + perfis TOML (global/por carro) | 3 | backlog | 007, 008 | |
| [012](012-telemetry-soundness-fixes.md) | Soundness da telemetria (`RawPage` selado, gravação sem padding, detecção de stall) | 0 | done | 002, 003 | Claude Code |

Status: `backlog` → `todo` → `in-progress` → `review` → `done` (ou `blocked`).
