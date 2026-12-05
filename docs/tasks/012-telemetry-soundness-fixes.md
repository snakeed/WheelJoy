# 012 — Correções de soundness e robustez da telemetria (pós-revisão 002/003)

| Campo | Valor |
|---|---|
| Status | `todo` |
| Agente | |
| Branch | `agent/012-telemetry-soundness-fixes` |
| Depende de | 002, 003 |
| Estimativa | P |

## Contexto
A revisão das tarefas 002 e 003 (seções "Revisão" desses arquivos) achou dois problemas de *soundness*
(comportamento indefinido alcançável a partir de código safe) e um bug funcional. Nenhum impede o teste manual,
mas precisam ser corrigidos antes de a camada de telemetria ser usada pelo loop de 500 Hz. Leia `AGENTS.md` §4
(regras de `unsafe`) e o código em `crates/telemetry/src/acevo/shm.rs`, `crates/telemetry/src/recording.rs`
e `tools/telemetry-dump/src/main.rs`.

## Objetivo
Eliminar UB alcançável a partir da API pública e fazer `live`/`record` detectarem corretamente que o jogo parou.

## Escopo
**Pode criar/alterar:**
- `crates/telemetry/src/acevo/shm.rs`, `crates/telemetry/src/acevo/raw.rs` (só para o trait marcador)
- `crates/telemetry/src/recording.rs`
- `tools/telemetry-dump/src/main.rs`

**Não pode alterar:** a ordem/tipos dos campos dos structs raw, o formato `.wjrec` (cabeçalho e registros), o resto.

**Dependências permitidas:** nenhuma nova.

## Requisitos
1. **`ShmPage<T>` só para POD.** Hoje `ShmPage<T: Copy>` é público e safe, e `read()` faz `read_unaligned` da memória
   do jogo para qualquer `T: Copy` — `ShmPage::<bool>` ou `ShmPage::<&'static u8>` é UB a partir de código safe.
   Criar `pub unsafe trait RawPage: Copy + sealed::Sealed {}` (contrato: todo padrão de bits é um valor válido),
   implementado **só** para `u8`, `PhysicsPage`, `StaticPage`, `GraphicsPageNatural`, `GraphicsPagePacked4`.
   Trocar os bounds de `ShmPage` para `T: RawPage`.
2. **Gravação sem ler padding.** `page_bytes<T: Copy>` / `RecordingWriter::write_page<T: Copy>` expõem como `&[u8]`
   os bytes de um valor tipado, incluindo **padding não inicializado** (`StaticPage` e `GraphicsPageNatural` têm
   padding; uma cópia tipada não preserva esses bytes) → UB. Corrigir assim:
   - `ShmPage` e `GraphicsPage` ganham `fn read_bytes_into(&self, out: &mut [u8])`, que copia
     `min(out.len(), região)` bytes **direto do mapeamento** (`copy_nonoverlapping` para `u8`); a página com
     `packet_id` usa o mesmo laço de consistência.
   - `RecordingWriter`: remover `write_page<T>`/`page_bytes`; manter `write_record(type, ns, &[u8])`.
     `write_physics(&PhysicsPage)` pode continuar **só** se for provado sem padding
     (`const _: () = assert!(size_of::<PhysicsPage>() == 200 * 4)`, já que todos os campos têm 4 bytes) — documente.
   - `cmd_record` grava static e graphics a partir de buffers de bytes pré-alocados (sem alocação por amostra).
   - Ajustar os testes do `recording` para construir bytes, não structs com padding.
3. **Detecção de jogo parado.** O probe atual chama `AcEvoShm::open()` a cada 1 s, mas o processo mantém handles
   abertos para os mapeamentos nomeados; o objeto de kernel continua existindo depois que o jogo fecha, então o
   `open` nunca falha. Substituir por detecção de *stall*:
   - `live`: mostrar "sem pacotes novos há X s" quando physics e graphics não mudam de `packet_id` por > 2 s.
   - `record`: encerrar a gravação (mensagem clara) quando nenhum `packet_id` muda por **30 s**; documentar que
     pausas longas também encerram.
   - Remover o probe por `open()` e o comentário que afirma que ele funciona.

## Critérios de aceite
- [ ] `ShmPage::<bool>::open(...)` não compila (adicione um teste `compile_fail` em doc-comment).
- [ ] Nenhuma função safe pública expõe bytes de um valor tipado com padding.
- [ ] Testes do `recording` atualizados e passando; formato `.wjrec` inalterado (mesmo teste de offsets do cabeçalho).
- [ ] Teste unitário da lógica de stall (função pura: instantes do último pacote → estado).
- [ ] `scripts/check.ps1` passa.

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
