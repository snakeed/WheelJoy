# NNN — Título curto da tarefa

| Campo | Valor |
|---|---|
| Status | `todo` \| `in-progress` \| `review` \| `blocked` \| `done` |
| Agente | (quem executa) |
| Branch | `agent/NNN-slug` |
| Depende de | (ids) |
| Estimativa | P / M / G |

## Contexto
Por que esta tarefa existe e onde ela se encaixa. Links para docs/arquivos relevantes.
Escreva para um agente **sem acesso ao histórico da conversa**.

## Objetivo
O que deve existir/funcionar ao final, em 1–3 frases.

## Escopo
**Pode criar/alterar:**
- `caminho/arquivo.rs`

**Não pode alterar:**
- tudo fora da lista acima (em especial `_external/`).

## Requisitos
1. ...
2. ...

## Critérios de aceite
- [ ] ... (verificável: teste, comando, saída esperada)
- [ ] `cargo build/test/clippy -D warnings/fmt --check` passando.

## Notas técnicas / armadilhas
- ...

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
**Resultado:** aprovado | aprovado com fixes | devolvido
**Comentários:**
