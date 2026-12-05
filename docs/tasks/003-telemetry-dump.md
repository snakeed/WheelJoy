# 003 — `tools/telemetry-dump`: painel ao vivo, validação de layout e gravação

| Campo | Valor |
|---|---|
| Status | `todo` |
| Agente | |
| Branch | `agent/003-telemetry-dump` |
| Depende de | 002 |
| Estimativa | M |

## Contexto
Esta é a ferramenta da **Fase 0 (descoberta)**: o usuário vai rodá-la com o AC EVO aberto para responder perguntas
que decidem o algoritmo (ver tabela "Implicações para o assist" em `docs/acevo_shared_memory_layout.md`):
- Qual empacotamento a página de gráficos usa de verdade?
- `wheelSlip[4]` ou `tyre_xx.slip` são normalizados (≈1.0 no limite de aderência)?
- Dá para obter o **ângulo real das rodas dianteiras** a partir de `tyre_contact_heading`?
- Qual a taxa real de atualização das páginas physics e graphics?

As gravações também servirão de base para testes offline do algoritmo (replay) — o formato precisa ser estável.
Use a camada raw da tarefa 002 (`wheeljoy_telemetry::acevo`).

## Objetivo
CLI `telemetry-dump` com 4 subcomandos: `info`, `layout`, `live`, `record`; e um formato de gravação simples
com writer **e reader** dentro de `wheeljoy-telemetry`.

## Escopo
**Pode criar/alterar:**
- `tools/telemetry-dump/**`
- `crates/telemetry/src/recording.rs` (+ `pub mod` em `lib.rs`) e testes
- `Cargo.toml` raiz (somente `[workspace.dependencies]`)

**Não pode alterar:** `crates/telemetry/src/acevo/**` (se achar bug lá, registre em Bloqueios/Pendências), o resto.

**Dependências permitidas:** `clap` (derive), `anyhow` (só na ferramenta), `crossterm` (painel), `ctrlc`.

## Requisitos
1. **`info`** — imprime a página static (`sm_version`, `ac_evo_version`, `session`, `track`, `track_configuration`,
   `track_length_m`) e `status` + `car_model` da página de gráficos **nas duas variantes**.
2. **`layout`** — lê a página de gráficos uma vez nas duas variantes e, para cada uma, avalia heurísticas e dá uma nota:
   `status ∈ 0..=3`; `car_model`, `driver_name`, `tyre_lf.tyre_compound_front` são ASCII imprimível até o NUL;
   `npos ∈ [0,1]`; `gear_int` coerente com `physics.gear` (mesma codificação: 0=R,1=N); `rpm` (u16) ≈ `physics.rpms`.
   Imprime a tabela de resultados e **recomenda** a variante (ou "inconclusivo").
3. **`live`** — painel que atualiza a ~10 Hz (crossterm, sem rolar a tela) com:
   - Taxa medida (Hz) de novos `packet_id` de physics e graphics (amostrando a 1 kHz).
   - `speed_kmh`, `gear`, `gas`, `brake`, `steer_angle` (physics), `steering_percent` e `steer_degrees` (graphics, variante
     escolhida por `--graphics-layout natural|packed4`, padrão `natural`).
   - Por roda `[FL FR RL RR]`: `wheel_load` (N), `slip_angle` (em **graus**, convertido só para exibição),
     `slip_ratio`, `wheel_slip`, `tyre_xx.slip` (graphics), `fy` (N), `mz` (Nm).
   - `local_velocity` (m/s), `local_angular_vel` (rad/s), `heading/pitch/roll` (graus).
   - **Estimativas derivadas** (exibir com o rótulo "est."):
     - *Ângulo das rodas dianteiras*: ângulo assinado, no plano horizontal (assumir Y para cima — sinalizar se os dados
       contradisserem), entre o vetor `tyre_contact_heading` de cada roda dianteira e a média dos vetores das traseiras.
       Mostrar FL, FR e média, em graus.
     - *Entre-eixos*: distância entre o ponto médio de `tyre_contact_point` FL/FR e o de RL/RR (m).
     - *Razão de saturação dianteira*: `|fy_front| / wheel_load_front` média FL/FR (≈ μ efetivo) — ajuda a achar o pico.
   - `Ctrl+C` restaura o terminal.
4. **`record <arquivo> [--duration <s>]`** — grava até Ctrl+C ou duração:
   - Amostra em loop a ~1 kHz (use sleep de alta resolução; no Windows, `timeBeginPeriod(1)` ou waitable timer — documente).
   - Grava a página **physics a cada novo `packet_id`**, a **graphics (bytes crus) a cada novo `packet_id`**, a static
     no início. Sem perder pacotes por causa de I/O: escrever num `BufWriter` grande; reportar ao final
     quantos pacotes de physics foram detectados vs. gravados e quantos `packet_id` foram pulados (gaps).
   - Extensão recomendada `.wjrec`; pasta sugerida `recordings/` (já ignorada pelo git).
5. **Formato de gravação** (`wheeljoy_telemetry::recording`), little-endian:
   - Cabeçalho: magic `b"WJREC\0"`, `u16` versão (=1), `u16` reservado, `u64` timestamp Unix (ms) do início,
     `u32` tamanho da struct physics, `u32` tamanho da região graphics gravada, `u32` tamanho da static.
   - Registros: `u8` tipo (1=physics, 2=graphics, 3=static), `u64` tempo desde o início (ns), `u32` len, `len` bytes.
   - `RecordingWriter` e `RecordingReader` (iterator de registros); reader rejeita magic/versão inválidos com erro claro.
   - Documentar o formato em doc-comment do módulo.
6. Ferramenta trata o jogo fechado com mensagem amigável ("AC EVO não está rodando / não está em sessão") e
   continua tentando a cada 1 s nos modos `live`/`record`.

## Critérios de aceite
- [ ] Teste de round-trip do formato (escreve N registros sintéticos, lê de volta, compara) e de rejeição de magic inválido.
- [ ] Teste unitário da estimativa de ângulo das rodas com vetores sintéticos (0°, +10°, −10°, carro com heading
      arbitrário) — a função deve ficar numa função pura testável.
- [ ] Sem o jogo: todos os subcomandos saem/esperam com mensagem amigável, sem panic.
- [ ] `scripts/check.ps1` passa.
- [ ] Na Entrega, incluir o **roteiro de teste manual** abaixo revisado, se algo mudou.

## Roteiro de teste manual (para o usuário, com o jogo)
1. Abrir uma sessão de treino no AC EVO, carro de rua qualquer, no box.
2. `cargo run -p telemetry-dump -- info` e `-- layout` → copiar as saídas.
3. `-- live`: parado, girar o analógico todo para a esquerda e direita → anotar `steer_angle`, `steering_percent`,
   `steer_degrees` e o "est. ângulo das rodas" em cada extremo.
4. Ainda em `live`, fazer uma curva longa de raio constante aumentando a velocidade até sair de frente → observar
   `wheel_slip`, `tyre_xx.slip`, `slip_angle` e a razão de saturação no momento em que o carro "lava".
5. `-- record recordings/volta1.wjrec` durante 1 volta completa normal; anotar o resumo final (pacotes/gaps).
6. Colar todas as saídas na tarefa (seção Entrega → "Resultados no jogo").

## Notas técnicas / armadilhas
- Campos de struct `packed` só por cópia (`{ g.status }`), nunca por referência.
- Os patch notes do EVO dizem que a shared memory é **desativada enquanto a tela de setup está aberta** — trate isso
  como "jogo não pronto", não como erro fatal.
- Não converter unidades na camada raw; a conversão para graus aqui é **só para exibição**.

---
## Entrega (preenchida pelo agente)
**Resumo:**
**Decisões tomadas:**
**Desvios do escopo/requisitos (e por quê):**
**Como testar:**
**Pendências / sugestões de próximas tarefas:**
**Bloqueios:**
**Resultados no jogo:** (preenchido após o teste manual do usuário)

---
## Revisão (preenchida pelo orquestrador)
**Resultado:**
**Comentários:**
