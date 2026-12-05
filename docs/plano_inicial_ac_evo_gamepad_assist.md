# Assetto Corsa EVO — Advanced Gamepad Assist (Middleware)

Documento de planejamento e arquitetura inicial para a criação de um assistente de direção avançado para controles (gamepads) no **Assetto Corsa EVO**, inspirado no *Advanced Gamepad Assist* (AC1).

---

## 1. Visão Geral e Motivação

Diferente do Assetto Corsa original (que conta com o *Gamepad FX* via Custom Shaders Patch em Lua), o **Assetto Corsa EVO** ainda não possui uma API nativa de scripting para interceptação de inputs. O SDK oficial atual foca exclusivamente na criação de conteúdo (carros, física estática, áudio e animações).

Para contornar essa limitação de forma segura (sem injeção de DLL, resistente a atualizações do jogo e compatível com multiplayer), o projeto será desenvolvido como um **middleware externo de alta frequência (250 Hz – 500 Hz)** no Windows.

---

## 2. Arquitetura do Sistema

O fluxo de dados segue um pipeline unidirecional com realimentação (feedback loop) baseada na telemetria física do carro em tempo real:

```text
[Gamepad Físico] ──(HidHide oculta do jogo)──> [Middleware (App)] <──(Leitura)── [AC EVO Shared Memory]
                                                      │                                    ▲
                                            (Motor de Assistência)                         │
                                                      │                                    │
                                                      ▼                                    │
                                         [vJoy / ViGEmBus (Virtual)] ──(Input Limpo)──> [AC EVO]
```

### Componentes Principais
1. **Captura de Input Físico:** Leitura direta do controle via `XInput`, `Raw Input` ou `SDL2`.
2. **Isolamento de Dispositivo (`HidHide`):** Oculta o controle físico do executável do Assetto Corsa EVO para evitar conflitos de leitura dupla.
3. **Leitor de Telemetria (`Shared Memory`):** Mapeia a memória compartilhada do AC EVO para ler dinâmica do veículo em tempo real.
4. **Motor de Assistência (Filtro):** Calcula o ângulo ideal de esterçamento, contraesterço (*self-steer*) e amortecimento (*damping*).
5. **Saída Virtual (`vJoy`):** Emula um **volante DirectInput linear**. *Nota:* Usar vJoy como volante é preferível ao ViGEmBus (Xbox 360 virtual), pois impede que o AC EVO aplique filtros internos de gamepad por cima do seu algoritmo.
6. **Feedback Tátil (Rumble):** Dispara vibração nos motores/gatilhos do controle físico com base na perda de aderência, ABS e TC.

---

## 3. Telemetria e APIs Disponíveis (AC EVO)

O Assetto Corsa EVO expõe três blocos de memória compartilhada (Memory-Mapped Files) no Windows:

| Segmento (MMF) | Frequência | Conteúdo Principal |
| :--- | :--- | :--- |
| `Local\acevo_pmf_physics` | A cada *step* da física | Velocidade, aceleração lateral/longitudinal (G-force), ângulo de direção, rotação das rodas, *slip*, suspensão, ABS/TC ativos. |
| `Local\acevo_pmf_graphics` | A cada frame renderizado | `SPageFileGraphicEvo`: estado detalhado dos pneus (`SMEvoTyreState`), eletrônica (`SMEvoElectronics`), assistências (`SMEvoAssistsState`), danos e tempos. |
| `Local\acevo_pmf_static` | Início da sessão | `SPageFileStaticEvo`: metadados do carro, pista, limites de RPM e configurações estáticas. |

### Referências e Repositórios de Apoio
* **Structs em Rust:** `dSyncro/acevo-shared-memory` (GitHub) — mapeamento direto dos três segmentos `Local\acevo_pmf_*`.
* **Documentação de Campos:** `albertowd/live-telemetry-evo` (GitHub) e o guia *Shared Memory Documentation* na Steam Community (por *Rwaggy505Games*).
* **Algoritmo Base:** `adam10603/AC-Advanced-Gamepad-Assist` (GitHub) — código-fonte aberto da versão de AC1 para referência matemática.

---

## 4. Núcleo do Algoritmo de Direção

O objetivo do filtro é traduzir o curso curto de um analógico em uma direção precisa, evitando subesterço excessivo (*understeer*) e permitindo corrigir sobresterço (*oversteer*) naturalmente.

1. **Curva de Entrada e Zona Morta:**
   * Aplica *deadzone* configurável e curva exponencial (*gamma*) ao eixo $x \in [-1, 1]$ do analógico:
     $$u_{\text{raw}} = \text{sign}(x) \cdot |x|^{\gamma}$$
2. **Limite de Esterçamento por Aderência (Steering Limit):**
   * Limita o ângulo máximo comandado pelo jogador com base na velocidade do carro e no *slip angle* ótimo dos pneus dianteiros, evitando "esterçar demais" e perder grip em curvas rápidas.
3. **Contraesterço Automático (Self-Steer / Caster):**
   * Simula o torque de auto-alinhamento (*caster*) de um volante com Force Feedback, somando uma componente proporcional à taxa de guinada (*yaw rate*) ou ao ângulo de deriva traseiro ($\beta$):
     $$\delta_{\text{assist}} = k_{\text{self}} \cdot \beta - k_{\text{damp}} \cdot \dot{\delta}$$
4. **Amortecimento (Damping):**
   * Suaviza a velocidade de transição do volante ($\dot{\delta}$) para eliminar oscilações ("efeito pêndulo") em retas de alta velocidade.

---

## 5. Sugestão de Stack Tecnológica

| Linguagem | Prós | Bibliotecas Recomendadas |
| :--- | :--- | :--- |
| **Rust** *(Recomendado)* | Alta performance, zero *garbage collection*, segurança de memória para ler structs da Shared Memory e excelente ecossistema. | `acevo-shared-memory`, `vjoy` (ou `vigem-rust`), `gilrs` / `sdl2`, `egui` (para interface de configuração). |
| **C++** | Controle total sobre APIs do Windows (Win32 MMF, XInput, vJoy SDK) e latência mínima. | Win32 API, `vJoyInterface.dll`, `Dear ImGui`. |
| **C# (.NET)** | Desenvolvimento rápido de UI (WPF/WinUI) e boa integração com wrappers de vJoy/ViGEm. | `vJoyInterfaceWrap`, `SharpDX.XInput` / `Vortice.XInput`. |

---

## 6. Roadmap de Desenvolvimento (MVP)

### Fase 1: Prova de Conceito (Pipeline Básico)
- [ ] Configurar ambiente Windows com **vJoy** (1 dispositivo virtual com eixos X, Y, Z, RX, RY) e **HidHide**.
- [ ] Criar leitor simples para `Local\acevo_pmf_physics` e imprimir velocidade e forças G no console.
- [ ] Ler o analógico esquerdo do controle físico e repassar diretamente (1:1) para o eixo X do vJoy, validando o reconhecimento no AC EVO.

### Fase 2: Motor de Física e Assistência
- [ ] Implementar o loop de atualização em tempo fixo (ex.: 250 Hz / 4 ms).
- [ ] Adicionar filtro de *deadzone*, *gamma* e suavização dependente de velocidade.
- [ ] Integrar o cálculo de *self-steer* (contraesterço) e limite de esterçamento baseado nos dados de telemetria.

### Fase 3: Feedback Tátil e Interface (UI)
- [ ] Mapear flags de ABS/TC e *slip* dos pneus para vibração nos motores/gatilhos do controle físico.
- [ ] Criar janela leve (ex.: `egui` ou `ImGui`) para ajustar parâmetros em tempo real e salvar perfis em JSON/TOML.
- [ ] Criar presets iniciais (Corrida / Drift / Carros de Rua).

---

## 7. Configuração Recomendada no AC EVO (Para Testes)
* **Dispositivo de entrada:** Selecionar o dispositivo **vJoy** como volante (Wheel).
* **Assistências internas do jogo:** Desativar controle de estabilidade e filtros internos de gamepad para que não entrem em conflito com o middleware.
* **Linearidade / Gamma no jogo:** Manter em `1.0` (linear) e `0%` de deadzone, deixando todo o processamento sob responsabilidade do mod.