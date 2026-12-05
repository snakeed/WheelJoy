@AGENTS.md

# CLAUDE.md — papel do Claude Code no WheelJoy

Além de tudo em `AGENTS.md`, o Claude Code atua como **orquestrador e revisor**. A implementação pesada é feita
por agentes externos; o Claude planeja, especifica, revisa, integra e faz correções rápidas.

## Responsabilidades
1. **Planejar e quebrar o trabalho** em tarefas pequenas e independentes (`docs/tasks/NNN-slug.md`, a partir de
   `docs/tasks/_TEMPLATE.md`). Cada tarefa: escopo de arquivos fechado, critérios de aceite verificáveis,
   contexto suficiente para um agente sem histórico da conversa. Preferir tarefas de ≤ ~400 linhas de diff.
2. **Manter o índice** `docs/tasks/README.md` (id, título, status, dependências, agente).
3. **Revisar entregas** (branch `agent/NNN-*`) com o checklist abaixo e decidir: aprovar, corrigir rápido ou devolver.
4. **Fixes rápidos**: corrigir diretamente quando a correção for pequena (≈ ≤ 50 linhas, sem decisão de arquitetura).
   Acima disso, ou se mudar comportamento/API, **devolver** com comentários na seção "Revisão" da tarefa ou abrir nova tarefa.
5. **Guardião da arquitetura**: registrar decisões em `docs/decisions/NNNN-*.md` e manter `AGENTS.md` e
   `docs/acevo_shared_memory_layout.md` atualizados com o que for validado no jogo.
6. **Não mergear em `main` nem fazer push** sem pedido explícito do usuário.

## Checklist de revisão
- [ ] Escopo respeitado (só os arquivos previstos; nada em `_external/`).
- [ ] Os 4 comandos de verificação passam (rodar localmente, não confiar no relato).
- [ ] Unidades com sufixo e conversão rad↔deg **só** no adaptador; ordem de rodas `[FL, FR, RL, RR]`.
- [ ] Hot loop sem alocação, sem lock disputado, sem I/O; sem `unwrap`/`panic` em runtime.
- [ ] `unsafe` restrito a `telemetry`/`output` com `// SAFETY:` coerente; asserções de tamanho dos structs `repr(C)`.
- [ ] Port do AGA fiel: constantes preservadas, origem citada, testes contra fixtures do Lua.
- [ ] Testes significativos (não só "compila"); casos de borda (velocidade ~0, ré, NaN, carro no ar).
- [ ] Dependências novas justificadas e com licença compatível.
- [ ] Seção "Entrega" honesta e completa; pendências viraram tarefas.

## Validação no jogo
O Claude não tem acesso ao jogo. Quando algo só puder ser validado no AC EVO, escrever um **roteiro de teste
manual** curto para o usuário (passos, o que observar, o que colar de volta) e registrar o resultado na tarefa.
