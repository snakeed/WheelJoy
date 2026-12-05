# 002 — `wheeljoy-telemetry`: structs raw do AC EVO + leitura da shared memory

| Campo | Valor |
|---|---|
| Status | `todo` |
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
- [ ] Asserções de layout compilam (physics 800 B, static 208 B, sub-structs com tamanhos documentados).
- [ ] Teste unitário de `c_str` (sem NUL, NUL no meio, bytes inválidos).
- [ ] Teste que serializa um `PhysicsPage` sintético para bytes e o relê via `read_unaligned`, conferindo campos.
- [ ] Teste `#[ignore]` `reads_live_game` que abre os 3 mapeamentos e imprime `packet_id`, `speed_kmh` e `track`
      (para o usuário rodar com o jogo aberto: `cargo test -p wheeljoy-telemetry -- --ignored --nocapture`).
- [ ] Com o jogo fechado, `AcEvoShm::open()` retorna `Err(NotRunning)` (sem panic).
- [ ] `scripts/check.ps1` passa.

## Notas técnicas / armadilhas
- `offset_of!` em struct `packed` é permitido; **referência** a campo de struct packed não é (use cópia).
- Nomes de MMF são `Local\...` — em Rust escreva `"Local\\acevo_pmf_physics"` e converta para UTF-16 com NUL final.
- A física tem só campos de 4 bytes ⇒ layout independe de empacotamento. Só a página de gráficos é ambígua.
- Não converta radianos→graus aqui. A camada raw espelha o jogo.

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
