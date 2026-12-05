# 002 — `wheeljoy-telemetry`: structs raw do AC EVO + leitura da shared memory

| Campo | Valor |
|---|---|
| Status | `done` |
| Agente | |
| Branch | `agent/002-telemetry-acevo-raw` |
| Depende de | 001 |
| Estimativa | M |

## Contexto
O AC EVO publica telemetria em 3 memory-mapped files do Windows (somente leitura para nós):
`Local\acevo_pmf_physics`, `Local\acevo_pmf_graphics`, `Local\acevo_pmf_static`.
**Leia `docs/acevo_shared_memory_layout.md` inteiro** — ele tem a ordem exata dos campos, as fontes
(documento oficial da Kunos *ACE_SharedFileOut_Documentation_v1*, `dSyncro/acevo-shared-memory` `wrapper.hpp`,
crate `kerb`) e a **divergência de empacotamento** da página de gráficos. A fonte canônica da lista completa de
campos de gráficos e sub-structs é o `wrapper.hpp`:
<https://raw.githubusercontent.com/dSyncro/acevo-shared-memory/master/src/bindings/source/wrapper.hpp> (MIT).

Esta tarefa cria apenas a camada **raw** (espelho binário fiel). Nada de conversão de unidades ou `VehicleState` aqui.

## Objetivo
Structs `#[repr(C)]` fiéis às 3 páginas (gráficos em **duas variantes de empacotamento**), testes de layout,
e um leitor de MMF seguro contra leituras rasgadas, que lida bem com o jogo fechado.

## Escopo
**Pode criar/alterar:**
- `crates/telemetry/**`
- `Cargo.toml` raiz (somente `[workspace.dependencies]`)

**Não pode alterar:** o resto.

**Dependências permitidas:** `windows-sys` (features mínimas: `Win32_Foundation`, `Win32_System_Memory`),
`thiserror`. Outras: justificar na Entrega.

## Requisitos
1. **Módulos:** `acevo::raw` (structs e enums), `acevo::shm` (leitura Windows, `#[cfg(windows)]`), `acevo::text`
   (helper `fn c_str(bytes: &[u8]) -> Cow<str>` que corta no primeiro NUL, lossy UTF-8).
2. **Structs raw** (`#[repr(C)]`, `#[derive(Clone, Copy, Debug)]`, nomes de campos em snake_case do original):
   - `PhysicsPage` (= `SPageFilePhysics`), todos os campos, em ordem.
   - `StaticPage` (= `SPageFileStaticEvo`).
   - Sub-structs `TyreState`, `DamageState`, `PitInfo`, `Electronics`, `Instrumentation`, `SessionState`,
     `TimingState`, `AssistsState` — incluindo os `place_holder`.
   - `GraphicsPageNatural` (`#[repr(C)]`) e `GraphicsPagePacked4` (`#[repr(C, packed(4))]`) com **os mesmos campos**.
     Use um `macro_rules!` que gere as duas a partir de **uma única lista de campos** (evita divergência).
     Exponha um trait/fns comuns para ler os campos de interesse de qualquer variante (cópia por valor — campos de
     struct `packed` não podem ser referenciados).
   - **Todo `bool` do C vira `u8`** e todo `char[N]` vira `[u8; N]`, para que qualquer padrão de bits seja válido.
     Enums (`typedef int`) viram `i32` + consts (`AC_LIVE`, etc.).
3. **Asserções de layout em tempo de compilação** (`const _: () = assert!(...)`, com `core::mem::{size_of, offset_of}`):
   - `size_of::<PhysicsPage>() == 800`; offsets: `steer_angle` 24, `wheel_load` 72, `local_angular_vel` 296,
     `tyre_contact_heading` 516, `local_velocity` 568, `fy` 624, `slip_angle` 656.
   - `size_of::<StaticPage>() == 208`; offset `track` 136.
   - Sub-structs: `TyreState` 256, `DamageState` 128, `PitInfo` 64, `Electronics` 128, `Instrumentation` 128,
     `SessionState` 256, `TimingState` 256, `AssistsState` 64.
   - Para as 2 variantes de gráficos: **não** fixar tamanho total; adicione um teste que imprime
     (`--nocapture`) o tamanho e os offsets de `status`, `steering_percent`, `steer_degrees`, `tyre_lf`,
     `car_model`, `npos`, `assists_state`, `car_ids` de cada variante, e registre os números na Entrega.
4. **Leitor** (`acevo::shm`):
   - `struct ShmPage<T> { /* handle + view */ }` com `fn open(name: &str) -> Result<Self, ShmError>` usando
     `OpenFileMappingW(FILE_MAP_READ, ...)` + `MapViewOfFile`; liberar em `Drop` (`UnmapViewOfFile`, `CloseHandle`).
   - Antes de usar, verificar com `VirtualQuery` que a região mapeada tem ≥ `size_of::<T>()` bytes; senão `ShmError::TooSmall`.
   - `fn read(&self) -> T`: cópia com `ptr::read_volatile`/`read_unaligned` para um valor local.
   - **Leitura consistente** para páginas com `packet_id` (physics, graphics): ler `packet_id`, copiar, reler `packet_id`;
     se mudou, tentar de novo (máx. 4 tentativas; depois devolve a última cópia). Documente que é *best effort*.
   - `ShmError` (`thiserror`): `NotRunning` (mapping não existe — `ERROR_FILE_NOT_FOUND`), `TooSmall`, `Os(u32)`.
   - Fachada `AcEvoShm { physics, graphics, statics }` com `fn open() -> Result<Self, ShmError>`.
     Gráficos: guardar os bytes crus e oferecer `graphics_natural()` e `graphics_packed4()`.
   - **Somente leitura.** Nenhuma escrita na memória mapeada.
5. Todo `unsafe` com comentário `// SAFETY:` explicando por que é válido.
6. Compila em não-Windows (só os structs; `shm` atrás de `#[cfg(windows)]`) — útil para CI futura.

## Critérios de aceite
- [x] Asserções de layout compilam (physics 800 B, static 208 B, sub-structs com tamanhos documentados).
- [x] Teste unitário de `c_str` (sem NUL, NUL no meio, bytes inválidos).
- [x] Teste que serializa um `PhysicsPage` sintético para bytes e o relê via `read_unaligned`, conferindo campos.
- [x] Teste `#[ignore]` `reads_live_game` que abre os 3 mapeamentos e imprime `packet_id`, `speed_kmh` e `track`
      (para o usuário rodar com o jogo aberto: `cargo test -p wheeljoy-telemetry -- --ignored --nocapture`).
- [x] Com o jogo fechado, `AcEvoShm::open()` retorna `Err(NotRunning)` (sem panic).
- [x] `scripts/check.ps1` passa.

## Notas técnicas / armadilhas
- `offset_of!` em struct `packed` é permitido; **referência** a campo de struct packed não é (use cópia).
- Nomes de MMF são `Local\...` — em Rust escreva `"Local\\acevo_pmf_physics"` e converta para UTF-16 com NUL final.
- A física tem só campos de 4 bytes ⇒ layout independe de empacotamento. Só a página de gráficos é ambígua.
- Não converta radianos→graus aqui. A camada raw espelha o jogo.

---
## Entrega (preenchida pelo agente)
**Resumo:**
Implementado em `crates/telemetry/src/acevo/`: structs `repr(C)` que espelham a shared memory do AC EVO
(`raw.rs` — `PhysicsPage` 800 B, `StaticPage` 208 B, as 8 sub-structs, e a página de gráficos em DUAS
variantes geradas por um único `macro_rules!`), trait `GraphicsView` com acesso por cópia (nenhuma
referência a campo de struct packed), enums como `i32` + consts (`AC_LIVE` etc.), conversão `c_str`
(`text.rs`, corta no NUL, `from_utf8_lossy`) e leitor MMF somente-leitura (`shm.rs`, `#[cfg(windows)]`:
`OpenFileMappingW(FILE_MAP_READ)` + `MapViewOfFile`, checagem de região via `VirtualQuery`,
`Drop` = `UnmapViewOfFile` + `CloseHandle`, `read_unaligned`, leitura consistente de `packet_id`
(máx. 4 cópias, best-effort), facade `AcEvoShm` com `graphics_natural()` / `graphics_packed4()`
e `ShmError::NotRunning/Os(u32)/TooSmall`). Asserções em tempo de compilação para physics/static/sub-structs.

**Decisões tomadas:**
- **Números do spec para gráficos estavam errados**: o spec indica 4776/4772 (`car_ids` 3816/3812), mas o
  cálculo omitia o campo `car_damage` (128 B). Correto, duplamente confirmado (parse mecânico de
  wrapper.hpp + o próprio jogo reporta `expected = 4900` para `Local\acevo_pmf_graphics`):
  **natural 4904 / packed4 4900**, `car_ids` **3944 / 3940**. Structs NÃO foram ajustadas ao número antigo.
  Como previsto no spec, não há assert de tamanho para gráficos; os valores impressos estão no teste
  `--nocapture`.
- `bool` do C → `u8`; `char[N]` → `[u8;N]`; enums → `i32` + consts; typos do jogo preservados
  (`car_ffb_mupliplier`, `tyre_pression`); campos `p2p_activations`/`p2p_status`.
- Trait `HasPacketId` com `PACKET_ID_OFFSET` pinnado a 0 por const-assert (falha em compilar se alguém
  inserir campo antes de `packet_id`); verificado por perturbação temporária (E0080).
- `ShmPage<T: Copy>` — bound POD para tornar `read_unaligned` sound (`ShmPage<String>` não compila).
- Getters de gráficos do facade usam leitura consistente de `packet_id`.
- Asserções de layout também verificadas por perturbação temporária (E0080), restauradas depois.
- Compilação não-Windows verificada: `cargo check -p wheeljoy-telemetry --target x86_64-unknown-linux-gnu`
  exit 0 (raw/text sem crate de Windows).

**Desvios do escopo/requisitos (e por quê):**
- `Cargo.lock` atualizado (mecânico, exigido pelas deps novas) — incluído no commit.
- Adições locais, revisadas: `ShmPage::is_empty` (silencia `len_without_is_empty`; na prática sempre
  `false`), `GraphicsPage::graphics()`, `HasPacketId` para as duas variantes de gráficos (tipa o loop
  compartilhado de leitura consistente).

**Tamanhos/offsets impressos das duas variantes de gráficos** (teste `layout_prints`, `--nocapture`):
```
GraphicsPageNatural: size = 4904
GraphicsPagePacked4: size = 4900
  status               natural =     4  packed4 =     4
  steering_percent     natural =    92  packed4 =    92
  steer_degrees        natural =   156  packed4 =   156
  tyre_lf              natural =   220  packed4 =   220
  npos                 natural =  1244  packed4 =  1244
  car_model            natural =  3086  packed4 =  3086
  assists_state        natural =  3864  packed4 =  3864
  car_ids              natural =  3944  packed4 =  3940
```

**Como testar:**
- `powershell -File scripts/check.ps1` → exit 0 (fmt → clippy -D warnings → test → build).
- `cargo test -p wheeljoy-telemetry -- --nocapture` → 10 passed, 1 ignored.
- Com o jogo aberto (manual): `cargo test -p wheeljoy-telemetry -- --ignored --nocapture` → `reads_live_game`
  imprime `packet_id`, `speed_kmh`, `track` e `status` dos 3 mapeamentos.
- Com o jogo fechado: teste `not_running_yields_error` valida `Err(NotRunning)` sem panic.

**Pendências / sugestões de próximas tarefas:**
- Decisão consciente de `Send`/`Sync` para `ShmPage` quando o loop 500 Hz rodar em thread própria.
- Unificar os loops de leitura consistente (`read_consistent` / `consistent_copy`) numa só função.
- `is_empty()` é API morta (só satisfaz lint) — remover se o lint for abrandado.
- Validadores ao vivo (status ∈ 0..=3, `car_model` ASCII, `npos` ∈ [0,1]) pertencem à camada normalizada,
  não à raw.

**Bloqueios:**
Nenhum. Observação de processo: na criação do branch, `main` ainda não continha a 001 (merge pendente no
remoto); por decisão do usuário o branch foi criado a partir de `agent/001-workspace-scaffolding`.

---
## Revisão (preenchida pelo orquestrador)
**Resultado:** aprovado com fixes (revisão 2026-12-05)
**Comentários:**
- Ordem e tipos dos campos conferidos contra o `wrapper.hpp`/documento oficial; asserções de layout corretas.
- **Achado importante:** as duas variantes de gráficos só divergem em `car_ids` (offset 3944 natural vs 3940
  packed(4)) e no tamanho total (4904 vs 4900). Todos os campos que usamos têm o mesmo offset nas duas.
  Registrado em `docs/acevo_shared_memory_layout.md`.
- Fixes do orquestrador: `GraphicsView::player_car_id()` (para o teste de layout da 003); o teste
  `open_fails_cleanly_when_the_game_is_closed` agora se pula com o jogo aberto em vez de falhar.
- **Pendente → tarefa 012:** `ShmPage<T: Copy>` é API pública *safe* que aceita qualquer `Copy` (ex.: `bool`,
  `&'static T`) e faz `read_unaligned` da memória do jogo → UB alcançável a partir de código safe. Restringir a um
  `unsafe trait` selado implementado só pelas páginas raw e `u8`.
