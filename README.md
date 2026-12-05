# WheelJoy

**Gamepad steering assist for sim racing.**

WheelJoy is an external Windows middleware that makes sim racing games feel great on a gamepad.
It reads your controller, reads the car's live telemetry, runs a physics-aware steering assist
(steering limit based on tyre slip, self-steer / countersteer, damping) and feeds the result to the
game through a virtual device.

First target: **Assetto Corsa EVO**. The core is game-agnostic so other titles can follow.

> Status: early planning / pre-alpha. Nothing to download yet.

## How it works
```
Physical gamepad ──(hidden from the game by HidHide)──> WheelJoy <── telemetry (shared memory, read-only)
                                                           │  steering assist
                                                           ▼
                                        virtual device (vJoy wheel | ViGEm Xbox 360) ──> game
```
- No DLL injection, no writing to game memory: telemetry is read-only via the game's official shared memory.
- Built in Rust.

## Credits
- The steering algorithm is inspired by **Advanced Gamepad Assist** for Assetto Corsa by adam10603
  (<https://github.com/adam10603/AC-Advanced-Gamepad-Assist>).
- AC EVO shared memory layout: Kunos' *ACE_SharedFileOut* documentation, plus the community projects
  `dSyncro/acevo-shared-memory` and `mvoof/kerb`.

WheelJoy is an independent project. It is not affiliated with Kunos Simulazioni, 505 Games or the vJoy,
ViGEm or HidHide projects.

## Docs
- [`docs/plano_inicial_ac_evo_gamepad_assist.md`](docs/plano_inicial_ac_evo_gamepad_assist.md): initial plan (PT-BR)
- [`docs/acevo_shared_memory_layout.md`](docs/acevo_shared_memory_layout.md): AC EVO telemetry layout (PT-BR)
- [`AGENTS.md`](AGENTS.md): contributor / coding-agent guidelines (PT-BR)

## License
[MIT](LICENSE)
