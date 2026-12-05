# AC EVO — Layout da Shared Memory (referência)

## Fontes
1. **Documento de referência (Kunos/oficial):** *ACE_SharedFileOut_Documentation_v1* (Google Doc, ligado ao tópico
   "Shared Memory API documentation" do fórum oficial da Kunos) — <https://docs.google.com/document/d/1WzqMLkW2o_C0LGcvdMRelAV31ZIifux0CSHD9k6ddz0>.
   Changelog até **2026-04-28** (`car_ids` adicionado; sub-structs com tamanho fixo desde 2026-03-31;
   `display_current_page_index` passou de 9 → 16). Menciona uma "example solution" oficial.
   Conferido: a lista de campos da física bate 1:1 com a fonte 2.
2. `dSyncro/acevo-shared-memory` (MIT), `src/bindings/source/wrapper.hpp` — transcrição em C++ com `#pragma pack(4)`.
3. `mvoof/kerb` (MIT, crate `kerb`) — transcrição em Rust com `#[repr(C)]` **sem** pack ("the game does not use #pragma pack").

**Ainda não validado no jogo** — a Fase 0 (`telemetry-dump`) deve confirmar.

### Empacotamento: divergência entre fontes (resolvida para o que usamos)
O documento oficial **não declara** o empacotamento. dSyncro usa `pack(4)`, kerb usa alinhamento natural.
- **Physics** (800 B) e **Static** (208 B): layout **idêntico** nos dois casos.
- **Graphics:** medido no código (tarefa 002) — as duas variantes têm **os mesmos offsets em todos os campos até
  `use_single_compound`**; só divergem em `car_ids` (natural **3944** vs packed(4) **3940**) e no tamanho total
  (**4904** vs **4900**). Offsets úteis: `status` 4, `steering_percent` 92, `steer_degrees` 156, `tyre_lf` 220,
  `npos` 1244, `car_model` 3086, `assists_state` 3864.
- ⇒ A ambiguidade **não afeta** nenhum campo que o assist usa. O `telemetry-dump layout` decide o caso de
  `car_ids` pelo teste "player id ∈ car_ids". Resultado no jogo: _(pendente — preencher após o teste manual)_.

## Segmentos
| Nome | Struct | Atualização |
|---|---|---|
| `Local\acevo_pmf_physics` | `SPageFilePhysics` | a cada step de física |
| `Local\acevo_pmf_graphics` | `SPageFileGraphicEvo` | a cada frame renderizado |
| `Local\acevo_pmf_static` | `SPageFileStaticEvo` | início da sessão |

**Empacotamento:** ver a divergência acima. Enums são `typedef int` (4 bytes). `bool` = 1 byte. Strings = `char[N]` (N=15 ou 33).
Sub-structs têm `static_assert` de tamanho: TyreState 256, DamageState 128, PitInfo 64, Electronics 128,
Instrumentation 128, SessionState 256, TimingState 256, AssistsState 64.

## SPageFilePhysics (ordem exata)
```
i32 packetId; f32 gas; f32 brake; f32 fuel; i32 gear (0=R,1=N,2+=marchas); i32 rpms;
f32 steerAngle (entrada normalizada −1..1); f32 speedKmh;
f32 velocity[3] (mundo, m/s); f32 accG[3] (G: lat X, long Y, vert Z);
f32 wheelSlip[4]; f32 wheelLoad[4] (N); f32 wheelsPressure[4] (psi); f32 wheelAngularSpeed[4] (rad/s);
f32 tyreWear[4]; f32 tyreDirtyLevel[4]; f32 tyreCoreTemperature[4]; f32 camberRAD[4]; f32 suspensionTravel[4] (m);
f32 drs; f32 tc; f32 heading (rad); f32 pitch; f32 roll; f32 cgHeight; f32 carDamage[5];
i32 numberOfTyresOut; i32 pitLimiterOn; f32 abs; f32 kersCharge; f32 kersInput; i32 autoShifterOn;
f32 rideHeight[2]; f32 turboBoost; f32 ballast; f32 airDensity; f32 airTemp; f32 roadTemp;
f32 localAngularVel[3] (rad/s: [pitch, yaw, roll]); f32 finalFF; f32 performanceMeter;
i32 engineBrake; i32 ersRecoveryLevel; i32 ersPowerLevel; i32 ersHeatCharging; i32 ersIsCharging; f32 kersCurrentKJ;
i32 drsAvailable; i32 drsEnabled; f32 brakeTemp[4]; f32 clutch;
f32 tyreTempI[4]; f32 tyreTempM[4]; f32 tyreTempO[4]; i32 isAIControlled;
f32 tyreContactPoint[4][3] (mundo); f32 tyreContactNormal[4][3]; f32 tyreContactHeading[4][3];
f32 brakeBias; f32 localVelocity[3] (m/s, local);
i32 P2PActivations; i32 P2PStatus; i32 currentMaxRpm;
f32 mz[4] (Nm); f32 fx[4] (N); f32 fy[4] (N); f32 slipRatio[4]; f32 slipAngle[4] (rad);
i32 tcinAction; i32 absInAction; f32 suspensionDamage[4]; f32 tyreTemp[4]; f32 waterTemp; f32 brakeTorque[4];
i32 frontBrakeCompound; i32 rearBrakeCompound; f32 padLife[4]; f32 discLife[4];
i32 ignitionOn; i32 starterEngineOn; i32 isEngineRunning;
f32 kerbVibration; f32 slipVibrations; f32 roadVibrations; f32 absVibrations;
```
Ordem das rodas: FL, FR, RL, RR. Offsets iniciais: packetId 0, gas 4, brake 8, fuel 12, gear 16, rpms 20, steerAngle 24, speedKmh 28.

## SPageFileGraphicEvo — campos relevantes (ordem exata até `steer_degrees`)
```
i32 packetId; i32 status (0 OFF,1 REPLAY,2 LIVE,3 PAUSE);
u64 focused_car_id_a, focused_car_id_b, player_car_id_a, player_car_id_b;
u16 rpm; bool × 15 (is_rpm_limiter_on, is_change_up_rpm, is_change_down_rpm, tc_active, abs_active,
  esc_active, launch_active, is_ignition_on, is_engine_running, kers_is_charging, is_wrong_way,
  is_drs_available, battery_is_charging, is_max_kj_per_lap_reached, is_max_charge_kj_per_lap_reached);
i16 display_speed_kmh, display_speed_mph, display_speed_ms; f32 pitspeeding_delta; i16 gear_int;
f32 rpm_percent, gas_percent, brake_percent, handbrake_percent, clutch_percent, steering_percent (−1..1);
f32 ffb_strength, car_ffb_mupliplier, water_temperature_percent, water_pressure_bar, fuel_pressure_bar;
i8 water_temperature_c; i8 air_temperature_c; f32 oil_temperature_c, oil_pressure_bar, exhaust_temperature_c;
f32 g_forces_x, g_forces_y, g_forces_z; f32 turbo_boost, turbo_boost_level, turbo_boost_perc;
i32 steer_degrees (rotação do VOLANTE em graus a partir do centro); ...
```
Depois: tempos/combustível, `SMEvoTyreState tyre_lf/rf/lr/rr` (cada um começa com `f32 slip` "combined tyre slip
magnitude" e `bool lock`), dano, pit, instrumentação, `SMEvoElectronics electronics` (+min/max/modifiable:
`tc_level`, `abs_level`, `esc_level`…), voltas/posição, `session_state`, `timing_state`, telemetria de rede/FPS,
`char driver_name[33]`, `char driver_surname[33]`, **`char car_model[33]`**, flags de pit, `car_coordinates[60][3]`,
gaps, combustível, **`SMEvoAssistsState assists_state`** (`auto_steer` f32, `arcade_stability_control` f32 — devem
ficar em 0 com o middleware), `max_fuel`, `max_turbo_boost`, `use_single_compound`, `u64 car_ids[60][2]`.
(Struct completo no documento oficial / `wrapper.hpp`; replicar em Rust e validar o empacotamento como descrito acima.)

## SPageFileStaticEvo
`sm_version[15]`, `ac_evo_version[15]`, `session`, `session_name[33]`, `event_id u8`, `session_id u8`, `starting_grip`,
temperaturas iniciais, 3 bools, `number_of_sessions`, `nation[33]`, `longitude`, `latitude`, `track[33]`,
`track_configuration[33]`, `track_length_m`. **Sem campos de direção/lock nem modelo do carro** (está no graphics).

## Implicações para o assist (mapeamento AGA → EVO)
| AGA (CSP) | EVO | Observação |
|---|---|---|
| `wheels[i].slipAngle` (graus) | `slipAngle[4]` (**rad**) | converter |
| `wheels[i].load` / `loadK` | `wheelLoad[4]` | grounded = carga > limiar |
| `wheels[i].ndSlip` | — | aprender pico via `fy[4]` × `slipAngle[4]` (saturação da força lateral); candidatos: `wheelSlip[4]`, `tyre_xx.slip` |
| `localVelocity`, `localAngularVelocity` | `localVelocity[3]`, `localAngularVel[3]` (yaw = índice 1) | confirmar sinais/eixos |
| ângulo real da roda (`wheels.look`) | `tyreContactHeading[4][3]` vs. `heading` do carro | **promissor**; `steer_degrees` é do volante, não da roda |
| posições das rodas (entre-eixos) | `tyreContactPoint[4][3]` + `heading/pitch/roll` → espaço local | calcular uma vez por carro |
| modelo do carro (perfis) | `car_model[33]` (graphics) | |
| ABS/TC ativos | `absInAction`/`tcinAction` (physics), `abs_active`/`tc_active` (graphics) | p/ rumble pós-MVP |
