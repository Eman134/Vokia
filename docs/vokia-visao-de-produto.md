# Vokia · Produto

> O nome é **Vokia**, e a marca é uma **chama**. O projeto começou como **devflow** (e passou por flowcode); código, pastas e branches usam `vokia`.
> Este documento descreve o produto **como ele está hoje** (versão **0.50.0** e o que já está na `develop`, 27/12/2026): o que cada parte faz, como funciona por dentro e as regras que ela segue. O que ainda é evolução planejada fica em [roadmap.md](roadmap.md) e na seção 13. Atualizado em 27/12/2026.

---

## 1. Em uma frase

Um app desktop de código disponível (*source-available*, sem licença open source) onde você monta **times de agentes de IA**, organiza o trabalho deles em **camadas** (quem planeja, quem implementa, quem revisa) e acompanha tudo em **vários projetos ao mesmo tempo**. Os agentes rodam pelas CLIs oficiais (Claude Code, Codex, OpenCode, Antigravity/Gemini e CLIs customizadas), no seu computador e com o seu login.

## 2. O problema

- Quem usa agentes de código abre vários terminais, um por tarefa, e perde o fio: quem está fazendo o quê, o que está parado esperando uma resposta, o que já foi revisado.
- Os agentes não conversam entre si de forma organizada. Revisão, testes e pesquisa dependem de você copiar e colar entre sessões.
- Planos, decisões e memória do projeto ficam espalhados em arquivos soltos e conversas que somem.
- Cada assinatura (Claude, ChatGPT, Gemini…) tem sua janela de uso, e estourar uma no meio da tarefa para o trabalho.

## 3. A proposta

1. **Uma tela por pergunta.** "O que precisa de mim?" é a Inbox. "O que está acontecendo?" é o Mapa e o painel Acontecendo agora. "O que falta e o que anda?" é Tasks. "O que eles estão dizendo e rodando?" são as Conversas. Pedir algo é sempre pela barra de ação.
2. **Uma barra de ação em todas as telas**, fixa no centro inferior, que mostra o estado geral, recebe pedidos, guia fluxos em etapas e abre para você decidir sem sair de onde está.
3. **Orquestração visual.** Você desenha o fluxo do time com camadas, setas e gateways, e a orquestração executa o plano de cada card por etapas.
4. **Tudo fica registrado.** Cards, planos, critérios, conversas, memória e uso ficam no banco local; planos e artefatos podem ser exportados em Markdown.
5. **Você no controle.** Comandos sensíveis, planos e decisões param e esperam a sua aprovação, conforme o modo de execução do projeto.

## 4. Princípios

- **Simples primeiro.** Uma solução clara, sem caminhos alternativos escondidos.
- **Falhar cedo.** Pré-condições não atendidas viram erro visível, nunca um comportamento silencioso (ex.: banco somente leitura, CLI ausente, modelo inválido).
- **Nada de credenciais.** O app nunca lê nem repassa logins. O usuário entra nas CLIs oficiais; variáveis opcionais de provedor ficam num cofre local e são redigidas nos logs.
- **Evidência antes de "pronto".** Um card só conclui com os critérios de aceite marcados e a revisão aprovada.
- **Estado legível sem cor.** Todo estado (trabalhando, esperando, concluído, falha, pausado) tem forma própria, não só cor.
- **Sempre há "Outro…".** Toda pergunta ou múltipla escolha que chega para você aceita resposta digitada.
- **Tudo exposto a agentes.** Toda funcionalidade com comando no backend é acionável por MCP e pelo `vokia-cli`, salvo o que depende de janela nativa (seção 6.4).

## 4.1 Nome e marca

- **Nome:** Vokia.
- **Logo:** uma chama de traço cheio cuja base forma a letra **V**, sozinha ou ao lado de "Vokia" (`VokiaLogo.vue`, `VokiaSignature.vue`).
- **Ícone do app:** a chama clara sobre um quadrado arredondado escuro; o gradiente laranja (#f08a3c → #e0524a) só no ícone e no splash. Há um ícone separado para o modo de desenvolvimento.
- **Mascote:** a mesma chama com rosto, braços e pernas (`VokiaMascot.vue`). Aparece no onboarding, no splash, em estados vazios, nos balões gerais e no balão de limite de plano. Não substitui os retratos dos agentes.

| Estado | Como a chama aparece |
|---|---|
| Trabalhando | Chama alta e acesa, olhos abertos |
| Precisa de você | Chama piscando, acenando |
| Tudo em dia | Chama pequena, sorrindo |
| Erro | Chama curvada, com um fio de fumaça |
| Pausado | Brasa, olhos fechados |
| Atualização pronta | Chama segurando o notebook |

---

## 5. Conceitos e modelo de dados

| Conceito | O que é | Onde fica |
|---|---|---|
| **Projeto** | Uma pasta local ou um repositório do GitHub clonado, com cor, ícone, times, permissões e histórico próprios. Pode ser fixado. | `projects` |
| **Card (task)** | Unidade de trabalho do quadro Tasks: título, tipo, descrição, coluna, prioridade, esforço, etiquetas, responsável, critérios, plano e refs de git. Tem um identificador público curto (`T1…Tn`) e um id derivado do título. | `backlog_items` |
| **Card pai e filhos** | Cards criados a partir de um card ficam empilhados no pai e fora das colunas principais. | `backlog_items.parent` |
| **Plano do item** | O roteiro de execução de um card, em etapas com agente responsável, dependências (`pos`) e critérios. Estados: vazio, triagem, gerando, proposto, vinculado. | `item_plans`, `orch_task_stages` |
| **Critério de aceite** | Item do checklist do card ou do plano; os agentes marcam ao cumprir. | `artifact_criteria` |
| **Milestone** | Agrupamento de cards com início, fim, progresso e encerramento (chamava-se Sprint antes da 0.50; os comandos e a tabela mantêm o nome antigo). | `sprints` |
| **Esforço** | Classificação Fibonacci (1, 2, 3, 5, 8, 13), preenchida na triagem ou à mão. | `backlog_items.effort` |
| **Agente** | Uma identidade com nome, retrato, papel, instruções, provedor, modelo, nível e esforço de raciocínio, skills e diretórios extras. | registro em `agents.rs` + `settings` |
| **Instância (réplica)** | Cópia de um agente (`ember-2`, `axiom-2`) criada para trabalhar em paralelo, com reaproveitamento por afinidade. | `orchestration/instances.rs` |
| **Papel** | Instruções reutilizáveis de um tipo de agente (Tech Lead, Frontend…). | `roles.rs` |
| **Time** | Grupo de agentes com líder, camadas e fluxo próprios. | `orch_teams` |
| **Camada** | Etapa do fluxo ocupada por agentes: Liderança (planeja e delega), Implementação (escreve o código) e Revisão (testa e aprova), além das que você criar. | `orch_layers`, `orch_placements` |
| **Fluxo** | O desenho do time: setas entre agentes/camadas e gateways (decisão, paralelo, junção), com regras por seta. | `orch_flow_edges`, `orch_flow_gateways`, `orch_rules` |
| **Execução (run)** | Uma rodada de orquestração ligada a um pedido ou card, retomável se for interrompida. | `orch_runs`, `orch_handoffs`, `flow_queue` |
| **Canal e thread** | Canais do projeto (`#geral`, `#triagem`, `#logs` e os que você criar) threads por card, com subthreads por agente, e **threads livres**, sem card, com o agente ou o modelo que você escolher. | `channels`, `messages` |
| **Decisão** | Algo que espera você: permissão de comando, pergunta, escolha, revisão de plano, memória sugerida. | `permission_approvals`, decisões em memória |
| **Fila** | Pedidos esperando um agente ocupado; persistida e editável. | `queued_requests` |
| **Artefato** | Plano, documento, especificação, checklist, arquitetura, decisão, protótipo, arquivo ou link, com grupos, versões e, quando for plano, etapas e critérios. | `artifacts`, `artifact_documents` |
| **Protótipo** | Artefato com telas (frames) em HTML/CSS/JS, componentes, assets, tokens de design e comentários, editado num canvas. | corpo do artefato |
| **Checkpoint** | Estado do código guardado antes do turno de um agente, para comparar ou voltar atrás. | refs Git ocultas (`refs/vokia/<card>/<turno>`) |
| **Conector** | Servidor MCP externo que você liga aos agentes. | conexões MCP |
| **Memória** | Fatos e decisões do projeto em grafo bi-temporal, organizados em ala (wing), sala (room) e gaveta. | `project_memories`, `memory_edges` |
| **Sugestão de aprendizado** | Memória ou `SKILL.md` proposta pela revisão em segundo plano, esperando sua aprovação. | `learning_suggestions` |
| **Uso** | Tokens, cache, raciocínio e custo equivalente por mensagem, agente, provedor e card. | `usage_records` |
| **Etapas de trabalho** | Resumo compacto de comandos, arquivos e ferramentas de cada turno. | `turn_work_steps` |
| **Evento de orquestração** | Registro append-only de eventos (memória salva/reforçada, handoff montado). | `orchestration_events` |

### 5.1 Elenco padrão

- **Ember** (orquestrador geral, embutido): recebe todo pedido e roteia para o líder do time ou para o agente certo. Nunca executa trabalho técnico.
- **Time inicial:** Axiom (Tech Lead, líder), Vexa (Frontend), Kairo (Backend), Sentry (QA) e Oracle (Pesquisa), nas camadas Liderança, Implementação e Revisão.
- Nomes antigos (Iara, Davi…) são migrados automaticamente para os novos ids. Os nomes `todos`, `time`, `user` e `voce` são reservados.

```
Workspace
 └─ Projeto ─┬─ Cards ─┬─ Plano (etapas → agente, deps, critérios)
             │         ├─ Filhos, etiquetas, milestone, esforço
             │         └─ Thread (subthreads por agente)
             ├─ Times ── Camadas ── Agentes (+ instâncias)
             ├─ Fluxo (setas, gateways, regras)
             ├─ Canais e filas
             ├─ Artefatos
             └─ Memória (grafo bi-temporal)
```

---

## 6. Como funciona por baixo

### 6.1 Stack

- **Tauri 2** (Rust no backend, comandos e eventos), **Vue 3** com `<script setup>`, TypeScript estrito, Vite, Pinia e **Tailwind 4**.
- `src-tauri/src/main.rs` só declara módulos; o builder fica em `app/mod.rs` e o setup em `app/bootstrap.rs`.
- Frontend organizado por domínio em `desktop/src/features/*` (agents, artifacts, backlog, team, orchestration, memory, usage, providers…), com componentes base em `desktop/src/ui/` e tokens em `src/styles/tokens.css`.
- **Eventos do backend no front:** um único listener chama `dispatchVokiaEvent` (`features/team/eventRegistry.ts`) e cada store registra os tipos que trata com `onEvent(type, handler)` em um `registerXEvents()`, ligado em `features/team/eventHandlers.ts`. Tipo sem handler vira aviso no console de desenvolvimento; um store novo se registra sem alterar `useFeed.ts`.
- **i18n completo** (pt-BR e en-US, com paridade de chaves) no frontend e nas mensagens do backend. O idioma se escolhe em Configurações.

### 6.2 Provedores e execução dos agentes

Cada agente roda pela **CLI oficial** do provedor, em modo headless, por um adaptador em `orchestrator/adapters/`:

| Provedor | Como roda |
|---|---|
| **Claude Code** | `claude` com saída em stream-json, `--append-system-prompt` (papel e instruções), `--mcp-config` + `--strict-mcp-config` (servidor da Vokia), `--permission-mode`, `--tools`, `--model`, `--add-dir`, `--max-turns` e sessões retomáveis. Só por assinatura. |
| **Codex** | `codex app-server` persistente (JSON-RPC), com pool de sessões ociosas, cache das ferramentas MCP, retomada, correção de rumo e leitura de cota nativa. |
| **OpenCode** | Cliente **ACP** em Rust (`opencode acp`), com sessão por card. |
| **Antigravity / Gemini** | Cliente ACP (`antigravity acp`, alias `gemini`), com relay MCP HTTP local. |
| **CLI customizada** | Adaptador genérico; ferramentas da Vokia via `vokia-cli`. |

Regras:

- **Sem provedor padrão obrigatório.** Configurações › Provedores cadastra, testa, descobre modelos instalados e liga/desliga cada provedor. O diagnóstico tem quatro estados (não instalado, falta entrar, conectado, erro) e o login é o nativo da própria CLI, assistido pelo app (inclusive com código colado). Erros de assinatura ou autenticação desativam o provedor automaticamente.
- **Níveis de modelo:** cada provedor mapeia Básico, Intermediário e Avançado para modelos concretos. Um agente escolhe nível ou modelo explícito (o explícito vence) e o esforço de raciocínio.
- **Fallback:** uma cadeia global de provedores, com cooldown (padrão 120 s), prioridade, modelo específico e desvios temporários por agente. Ao trocar de provedor ou rotacionar sessão, o agente recebe um **pacote de passagem** de até 32 KB (mensagens recentes, antigas compactadas e etapas de trabalho), e a troca aparece na conversa.
- **Modelo inválido:** abre uma decisão com a lista dinâmica de modelos e um atalho para Agentes.
- **Transporte MCP:** usa o MCP nativo da CLI quando suportado; senão, o `vokia-cli`. O instalador inclui o `vokia-cli.exe`.
- **Sessões:** pré-aquecimento do Ember e dos líderes ao selecionar um projeto; sessões ociosas, de agentes editados ou removidos são encerradas periodicamente. No Windows, processos sobem sem janela (`CREATE_NO_WINDOW`) e a árvore de processos filhos é encerrada com segurança.
- **Pensamento ao vivo:** o raciocínio de cada provedor chega em streaming e aparece resumido na conversa, com duração.

### 6.3 Servidor MCP da plataforma

Os agentes falam com a Vokia por um servidor MCP local (`src-tauri/src/mcp/`). O `tools/list` é **enxuto de propósito** (os agentes pagam esses tokens a cada turno), com teto de bytes verificado em teste (11,5 KB para coordenadores, 10,2 KB para trabalhadores).

| Grupo | Ferramentas |
|---|---|
| Cards | `create_card`, `read_card`, `update_card`, `move_card`, `list_backlog`, `backlog_add_label`/`remove_label`, `backlog_set_responsible`, `submit_for_review` |
| Plano | `save_item_plan`, `artifact_set_criterion`, `propose_request` |
| Coordenação | `delegate`, `request_decision`, `post_channel_message`, `get_variables`/`set_variable` |
| Memória | `memory_graph_query`, `memory_graph_save` |
| Só coordenadores | `get_orchestration`, `list_agents`, `list_movements`, `backlog_archive_item`/`restore_item`/`delete_item`, `app_commands_list`, `app_command_call` |

- **Escopo:** trabalhadores não veem as ferramentas de coordenação.
- **Decisão por marcador:** se o agente pergunta com a linha `#decisao tipo|título|contexto|opção A;opção B` em vez de chamar `request_decision`, com ou sem MCP, a linha vira a mesma decisão do painel, ligada ao card, e sai da conversa. Vale a mesma regra do `request_decision`; marcador malformado é recusado, o agente refaz a resposta com o motivo e a recusa fica na atividade do card.
- **Card da troca:** um pedido ligado a um card (inclusive a resposta a uma decisão) continua esse card: o prompt manda registrar a mudança com `update_card` e `save_item_plan`, e o agente só cria outro card se o pedido pedir outro item. Títulos que só diferem em caixa, acento, espaços ou pontuação final são o mesmo card; criar um equivalente ao card da própria troca é recusado com o id a usar.
- **Catálogo completo sob demanda:** os demais comandos (~290 no total) do app saem por `app_commands_list` / `app_command_call` (e `commands/list`, `commands/call`), com descoberta por `command_search`. Histórico antigo sai por `history_search` e `history_read`, sem gastar LLM para resumir.
- **Watchdog de delegações:** `ping_seconds` configurável (5 a 300 s, padrão 20 s). Uma etapa parada há 180 s recebe um ping silencioso de retomada.

### 6.4 Comandos, dispatcher e `vokia-cli`

- Toda lógica de comando fica em `commands/*.rs`, numa função `<nome>_exec(app, args)`; o `#[tauri::command]` só delega.
- `commands/dispatcher` é o catálogo único: cada comando é de leitura, de escrita, de escrita com confirmação sua (ações destrutivas no projeto) ou `ui_only` (diálogos nativos e ajustes que só o usuário faz).
- Domínios expostos: agents, analytics, artifacts, attachments, backlog (cards, milestones, issues, refs de git, prioridade, esforço, arquivar/restaurar), channels, learning (memória e sugestões), orchestration (times, camadas, fluxo, métricas de fila), permissions, projects, providers (cadastro, login, variáveis, descoberta de modelos), roles, search, settings, team (pedidos, decisões, permissões, filas, pausas, execuções interrompidas) e usage.
- **`vokia-cli`**: `vokia-cli commands` lista, `vokia-cli cmd <nome>` executa; subcomandos dedicados para os fluxos mais usados (`submit-for-review`, `memory-graph-query`, `memory-graph-save`…). Comandos `ui_only` respondem com erro explícito.

### 6.5 Orquestração

O núcleo fica em `orchestrator/` (turnos, sessões, fluxo, continuação) e `orchestration/` (modelo de times, camadas, instâncias, políticas).

- **Roteamento:** todo pedido entra pelo Ember, que roteia para o líder do time ou para o agente citado. Há um fast-path determinístico em Rust para pedidos óbvios e um roteador local (Vokia Decision, 6.9) que aprende com os acertos. Menções `@Agente` mandam direto; `#task` cita um card e os agentes o leem pelo backend.
- **Conversa × demanda:** saudações e dúvidas simples não viram tarefa nem cartão de "Tarefa concluída".
- **Triagem:** um card novo nasce em **triagem**. Com a triagem automática ligada, o Ember delega ao líder, que chama `get_orchestration`, consulta a memória, inspeciona o código, salva o contexto com `memory_graph_save`, pergunta só o que for ambíguo (`request_decision`) e grava o plano com `save_item_plan`, cobrindo **todos os agentes configurados** no fluxo. Com a triagem manual, o card espera você mandar triar.
- **Plano:** etapas com agente, dependências (`pos`) e critérios. O plano proposto passa pelo seu aval ("Revisar plano"); aprovar **só vincula** e move o card para Ready, sem começar a execução. Iniciar um card com plano proposto o aprova automaticamente.
- **Execução por etapas:** a orquestração libera as etapas conforme as dependências e o fluxo do time, em paralelo quando o fluxo permite, sem teto artificial de delegações por turno (pedidos repetidos são deduplicados). A cadeia de delegação roda no líder.
- **Instâncias:** quando um agente já está ocupado, a orquestração escala uma instância nova do mesmo agente para outro card do mesmo time, reaproveitando a instância que já conhece o card (afinidade).
- **Revisão:** ao concluir, o agente chama `submit_for_review`; o card vai para In review e o revisor aprova ou devolve com os pontos levantados, visíveis no card. O líder pode julgar o fluxo inteiro (`set_judge_full_flow`) e há validação final configurável.
- **Advisor:** agente embutido fora do mapa, em modelo Básico, configurável por projeto (desligado, perguntar ou automático). Na aprovação do plano recomenda nível e esforço por etapa: automático grava o ajuste respeitando o teto do Econômico; perguntar abre uma decisão e, aceita, o ajuste vale como escolha sua, que nunca é sobrescrita. Revisa a entrega antes da validação automática fechar o card e, se pedir ajuste, o card volta ao agente (a devolução também reavalia o modelo). Em cards de esforço médio ou maior posta um resumo na passagem de etapa. Os agentes o consultam por `ask_advisor`, com limite de consultas por card; o parecer é recomendação.
- **Correção de rumo:** um pedido com `steer` entra no turno ativo sem esperar o fim. Sem `steer`, vai para a fila do agente; ao liberar o turno, a fila é entregue num único prompt ordenado.
- **Anti-abandono (continuação automática):** se o agente para com etapas abertas, anuncia uma ação sem executá-la ou cai por compactação, a Vokia o retoma. Limites: até 5 continuações por padrão (máximo configurável 50), 2 empurrões de próximo passo, 3 de checagem de fim e 1 de recuperação. Só vale nas colunas In progress e In review, nunca com plano esperando aprovação, e qualquer intervenção sua cancela a continuação.
- **Proteção contra loop:** 3 repetições do mesmo passo, 3 recusas ou 3 rodadas sem avanço param o fluxo e chamam você.
- **Retomada:** execuções interrompidas (app fechado, queda) aparecem em "Acontecendo agora" com Retomar ou Descartar; o progresso é reconstruído pela cadeia de delegação, sem duplicar mensagens.
- **Grounding:** os prompts proíbem inventar caminhos, símbolos, ids ou saídas não observadas; bloqueado, o agente diz exatamente o que falta e para.
- **Instruções do projeto:** o `CLAUDE.md` e o `AGENTS.md` da raiz entram no contexto do agente; em subpastas, o agente lê o arquivo mais próximo.

### 6.6 Isolamento por card (worktree)

- Cada card que executa ganha um **git worktree** na pasta `worktrees` do projeto e uma branch `vokia/<id>`. A política de worktree é por projeto.
- **Preparo:** comando de setup e de encerramento (teardown) por projeto, com as variáveis `VOKIA_WORKTREE_PATH`, `VOKIA_PROJECT_ROOT`, `VOKIA_CARD_ID` e `VOKIA_PORT` (porta própria por card). Se o setup falha, o worktree é revertido; falhas aparecem na atividade do card.
- **Onde o card roda:** seguir a política do mapa, sempre em worktree próprio ou sempre na pasta do projeto. Dá para mudar no modal do card, e o projeto define o padrão e a branch de origem.
- **De onde o worktree nasce:** de uma branch, commit, PR ou de outro worktree (levando alterações não commitadas), com branch nova ou existente. O arquivo `.worktreeinclude` lista ignorados pelo Git (ex.: `.env`) que são copiados para cada worktree novo.
- **Checkpoints:** antes do turno de um agente, o estado do código fica guardado sem mexer no `HEAD`. "Voltar para antes deste turno" mostra quantos arquivos mudam, guarda uma cópia e pede confirmação.
- **Verificação do projeto:** os comandos configurados (build, tipos, testes, lint) rodam no worktree do card antes da revisão.
- **Pull request:** um card aceito pode virar PR no GitHub (`gh`), com acompanhamento de CI, conflitos e comentários.
- **Limpeza:** o worktree é removido ao concluir o card (o teardown roda antes) e worktrees mortos são varridos.
- O projeto precisa estar numa branch com pelo menos um commit. Num repositório ainda sem commits, o card roda na pasta do projeto, sem worktree, e a atividade do card diz por quê. Sem branch base, a criação falha com o motivo. Conflito de nome de worktree aparece em balão com a ação **Corrigir**.

### 6.7 Permissões e modos de execução

| Modo | Comportamento |
|---|---|
| **Planejamento** | Os agentes só leem e apresentam o plano; nada é alterado. |
| **Manual** | Cada pedido de permissão espera a sua decisão. |
| **Auto** (padrão) | Lê em qualquer pasta (menos credenciais, como `.ssh` e `.env` de fora do projeto) e edita, testa, compila e encadeia comandos no projeto sem perguntar. Só pergunta o que pede atenção: apagar ou descartar trabalho sem volta, enviar ao remoto ou publicar, instalar pacotes novos, baixar da internet por comando, administrar o sistema e alterar algo fora da pasta do projeto (regras em `permissions/command_risk.rs` e `tool_risk.rs`). |
| **Bypass total** | Aprova tudo sozinho. Exige confirmação e mostra aviso. |

- O modo de execução é o único controle de permissão: não existe nível de acesso separado no projeto. O modo padrão do projeto é escolhido na criação (Auto) e fica salvo; cada canal, card ou thread pode ter o seu até o app fechar.
- Todo agente técnico tem terminal. O modo também define o acesso da CLI: Planejamento só lê, Manual e Auto passam pela aprovação e só o Bypass desliga os pedidos.
- Decisões de permissão aceitam Permitir, Negar com motivo e **Sempre neste projeto**, inclusive por comando raiz (`git *`), recusando operadores compostos. As regras ficam num modal compacto com o último uso e podem ser removidas.
- Fora do worktree e da pasta do projeto, o acesso pede aprovação.

### 6.8 Limites de uso dos planos

- **Motor unificado de cotas** (`usage/`): janelas de 5 h, diária, semanal e mensal por provedor, com leitores reais para Claude, Codex, OpenCode Go e Gemini. As leituras passam por um portão com cache de 4 min, para não tomar 429.
- **Ritmo:** prevê quando a janela acaba no ritmo atual.
- **Limiares:** aviso em **75%** e pausa em **90%** (ajustáveis). A **pausa automática** é opcional e vem desligada; ligada, pausa os agentes de verdade e retoma quando a janela renova (com 30 s de folga; sem horário de renovação, rechecagem a cada 15 min).
- **Failover:** ao bater no limite, a cadeia de fallback assume e devolve ao provedor principal quando ele volta.
- **Erros das CLIs:** valem para qualquer provedor (Claude, Codex, OpenCode, Antigravity). A conversa e o balão mostram só um resumo curto na primeira linha ("A sessão da CLI <provedor> foi encerrada.", "Limite esgotado"); stack trace e JSON ficam recolhidos em "Ver detalhe técnico". Limite informado só no texto de saída abre o fluxo de limite e, quando o texto traz "resets 3pm" ou "resets Dec 9 at 2pm", o aviso mostra quando o limite volta (só hora: janela de 5 h; com data: semanal; lido no fuso local), e texto de login inválido desativa o provedor, sem despejar a saída bruta.

### 6.9 Vokia Decision

Motor local (`src-tauri/src/decision/`) que dá nota à qualidade de prompts, planos e delegações (de 0 a 4, com problemas e sugestões) e roteia mensagens entre candidatos. Aprende com o resultado de cada decisão, pode ser calibrado pelo grafo de memória e exportado/importado. Aparece como o anel "Vokia Decision" na barra e na conversa, preenchido de 1/4 a 4/4.

### 6.10 Memória e grafo de contexto

- **Grafo bi-temporal:** cada fato tem `valid_from`, `valid_until` e `superseded_by`. Um fato substituído sai do contexto ativo sem perder o histórico.
- **Palácio de memória:** fatos classificados em ala (backend, frontend, orquestração, ui, infra), sala (módulo) e gaveta.
- **Arestas** card ↔ arquivo ↔ memória com peso; salvar o mesmo fato de novo **reforça** a aresta em vez de duplicar.
- **Contrato fail-closed:** `memory_graph_save` com arquivos que não existem no projeto é recusado.
- **Filtro de transitório:** a revisão descarta ruído passageiro (erro de build já resolvido, estados efêmeros).
- **Contexto compacto:** o agente recebe um bloco curto de memória e consulta o resto sob demanda.
- **Varredura do repositório:** o "Mapear grafo" lê a estrutura do projeto (com cache) e acompanha o progresso ao vivo no `#geral`.
- **Revisão em segundo plano:** num modelo Básico, extrai memórias duráveis e sugestões de `SKILL.md` a cada N turnos (configurável), em modo perguntar ou automático. As sugestões chegam em popup e em Memória › Sugestões.

### 6.11 Persistência

- **SQLite local** na pasta de dados do app, com o schema criado na primeira abertura: projetos, cards, planos, etapas, milestones, conversas, filas, decisões, permissões, orquestração, memória, uso e eventos.
- **Busca:** índices **FTS5** para projetos, cards, planos, artefatos, memórias e mensagens.
- **Uso desacoplado:** `usage_records` guarda tokens (entrada, saída, cache, raciocínio) e custo equivalente, independente das conversas, para consultas de 7/14/30/90 dias.
- Banco somente leitura ou inacessível vira aviso explícito na abertura e em cada tela que depende dele.
- Anexos e arquivos gerados são salvos pelo app; planos e documentos exportam em `.md` (com bloco `vokia-plano` reimportável).

### 6.12 Notificações

- **Nativas do sistema:** com a janela fora de foco, uma decisão nova gera notificação do sistema operacional, com deduplicação. Ligam e desligam em Configurações.
- **Bandeja:** ícone com "Abrir Vokia" e "Sair".

### 6.13 Distribuição e atualização

O app é **todo local**: roda, guarda dados e executa os agentes só na máquina. A única chamada externa do próprio app é a checagem de atualização ao abrir, feita pelo lado nativo e sem enviar dados do usuário.

- **Plataforma atual:** Windows x64, com instalador NSIS (`.exe`) que instala por usuário, sem administrador, em modo passivo com barra de progresso. macOS e Linux ainda não são publicados. Quando macOS entrar, o app só avisará sobre a versão nova sem assinatura Apple.
- **Gatilho:** o app só enxerga uma **release publicada** no GitHub, nunca rascunho nem pré-release, cujo tag seja `vX.Y.Z` e cuja versão seja maior que a instalada, por versão semântica. Commits e pushes não disparam nada por si só.
- **Ao abrir:** em build de produção, o app consulta o `latest.json` anexado à release mais recente do repositório público `Eman134/Vokia`. Se houver versão nova, abre um modal com versão, data e notas. "Atualizar agora" baixa com progresso, verifica a assinatura, instala e reabre o app. "Depois" fecha o pedido só nesta abertura. A checagem não roda no modo de desenvolvimento.
- **Notas de versão:** o texto exibido é a mensagem do tag anotado `vX.Y.Z`, que a Action usa como corpo da release e do `latest.json`. Editar as notas no rascunho depois do build **não** altera o `latest.json`. As notas aparecem em Markdown.
- **Como publicar uma versão:**
  1. Suba a versão em `desktop/package.json` (fonte única), `desktop/package-lock.json` e `desktop/src-tauri/Cargo.toml`, e sincronize o `Cargo.lock`.
  2. Faça commit na branch principal.
  3. Crie o tag anotado `vX.Y.Z` com as notas como mensagem e envie commit e tag. Se o número do tag não bater com o `package.json`, a Action falha antes de publicar.
  4. Acompanhe a Action de release. Ela compila no Windows (com sccache), assina o instalador e cria a release **como rascunho**, com o instalador NSIS, a assinatura e o `latest.json`.
  5. Publique o rascunho e marque como `latest`. Um rascunho esquecido significa que ninguém recebe a atualização.
- **Chaves de assinatura:** o par de chaves do Tauri fica fora do repositório, na pasta `.tauri` do usuário, com senha. A chave privada e a senha ficam **somente** no gerenciador de senhas de quem publica e nos secrets `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. A chave pública fica em `tauri.conf.json`. Perder a chave privada prende as instalações existentes na versão atual.
- **Falhas:** erro de rede, 404, JSON inválido ou assinatura inválida viram aviso discreto e dispensável; o app segue na versão instalada. A checagem tem limite de 10 s e roda depois que a tela principal carrega.
- **Windows sem assinatura de código:** o SmartScreen pode alertar na primeira instalação; as atualizações seguintes são feitas pelo app.
- **App na bandeja:** só checa atualização ao abrir.
- **Configurações › Atualizações:** versão instalada e "Verificar agora".
- **Modo desenvolvimento:** `git pull`, `npm install` e `npm run tauri:dev` dentro de `desktop/`.


### 6.14 Custo e contexto

- **Modo econômico:** dois níveis, Normal e Econômico, valem para o app inteiro e ficam ao lado do modo de execução na barra e em Configurações. O que o Econômico limita é configurável e não depende de papel: teto de nível e de esforço do modelo (com exceção ou isenção por agente do time real), ramos em paralelo, instâncias por agente, pausa entre turnos, tamanho do contexto de memória e política de worktree (seguir o mapa, só com trabalho em paralelo, ou nunca, trabalhando na pasta do projeto). O teto só desce: o agente que já está em modelo ou esforço mais baixo que o teto fica como está. Quando um provedor passa de 75% do limite, o app abre uma decisão no chat (ativar agora, ativação automática ou ignorar por agora); a ativação automática volta ao Normal quando o limite renova.
- **Roteamento por tarefa:** cada etapa de um card é classificada (pesquisa, simples, padrão, complexa) por esforço e arquivos tocados, e a tabela em Configurações define modelo e esforço de cada classe. Cada duas devoluções do card sobem um nível, e um histórico ruim da classe também. A escolha manual do usuário na etapa vence a tabela e o teto do econômico; modelos grátis do provedor entram primeiro em pesquisa e etapas simples.
- **Auto compact:** a sessão do agente recomeça com um pacote de passagem quando a última chamada passa da porcentagem configurada da janela de contexto (50 a 90%, padrão 70%, ou desligado); provedores sem janela conhecida usam a contagem de mensagens. Saída longa de terminal em bloco de código é resumida (início, linhas de erro e fim) ao passar entre agentes. No grafo de contexto da mensagem, da task e geral, só os nós longe do foco são agrupados em nós de grupo acima de 24 nós; nada é apagado e a interface mostra tudo de volta. A compactação é determinística, sem chamada a modelo.
- **Delegação:** o líder não consome turnos enquanto espera; a junção dos ramos acorda o líder por evento, inclusive quando uma delegação desiste.

### 6.15 Voz

- **Chamada de voz** com agentes a partir da barra, em qualquer tela: o pedido vai para a thread, o protótipo ou o canal aberto. Tem mudo e filtro de ruído, e termina com um cartão de resumo do que foi pedido e do resultado.
- **Ditado ao vivo** no campo de pedido, com prévia enquanto você fala e tempo de envio ajustável (Direto, Equilibrado, Cuidadoso).
- **Transcrição com motor à escolha:** Whisper local (modelos baixados pelo app), Hex, APIs compatíveis com a OpenAI, Deepgram ou uma CLI customizada. Também transcreve arquivos de áudio.

### 6.16 Conectores, web e issues

- **Conectores (MCP):** catálogo com preenchimento rápido, importação de `.mcp.json`, teste e ativação por projeto e por agente. Um agente pode configurar um conector a seu pedido, com um cartão na conversa.
- **Pesquisa web** para provedores sem busca nativa, por um provedor auxiliar ou conector.
- **Leitura de páginas e documentos** (HTML, PDF, Office) em Markdown pelo próprio app, com Firecrawl opcional mediante consentimento, e leitura de posts do X/Twitter pelo link.
- **Issues do GitHub e do Linear:** escolha quais viram cards, cada uma com o seu link; issue já importada é pulada. Opcionalmente, concluir o card fecha a issue. A chave do Linear fica criptografada no computador.
- **Busca de código por símbolo** (Rust, TypeScript/JavaScript/Vue, Python e Go), num índice local.

---

## 7. Navegação

### 7.1 Sidebar, páginas e painel lateral

- **Sidebar única (esquerda):** seletor de projeto (um ou todos), Nova thread, busca, Inbox, canais e threads com indicador de não lidos (guardado no banco), filtro, canais arquivados, terminais, configurações e **Uso dos planos** por provedor (janela de 5 h e semana, renovação e ritmo).
- **Páginas do projeto (direita):** Tasks, Agentes, Artefatos, Diff & review, arquivos e as demais, numa ilha que pode ser fixada ou encaixada sob o painel de arquivos.
- **Painel lateral** (`Ctrl+Shift+B`): abre arquivos, artefatos, protótipos, Diff & review e terminais em abas ao lado da conversa ou da página de Terminais. Cards, arquivos e artefatos citados numa mensagem abrem ali.
- **Barra superior:** onde você está (projeto e página) e **Manter acordado**, que impede a suspensão do computador por um tempo, enquanto houver agente trabalhando ou sempre.

### 7.2 Barra de ação (inferior)

Fixa no centro inferior de **todas as telas**, inclusive no onboarding e no novo projeto, e não rola com a página.

- **Compacta:** anel de estado, status curto e o anel de decisões (✓ quando não há pendências).
- **Expandida** (hover ou foco): status e detalhe, seletor de modo de execução, seletor rápido de provedor/modelo, campo de pedido com anexo e botão de decisões. Nunca quebra linha.
- **Estados, por prioridade:** Pausado > Erro > Precisa de você > Trabalhando > Repouso ("Tudo em dia · nada rodando"). Agentes esperando uma delegação aparecem como "Aguardando <Agente>".
- **Em paralelo:** rostos empilhados; o clique abre Acontecendo agora com o resumo de cada um. Ferramentas em execução aparecem com o mesmo ícone e rótulo legível das conversas.
- **Campo de pedido:**
  - `@` menciona um agente (filtra sem acento e sem caixa; digitar o nome sem `@` também mostra o retrato);
  - `#` cita um card (`#task`);
  - `/` abre comandos: `/triar`, `/iniciar`, `/pausar`, `/lembrar`, `/btw` e envio forçado;
  - imagens coladas entram na posição do cursor, com miniatura e remoção; rascunhos ficam salvos por conversa;
  - a partir de 90 caracteres ou de uma quebra de linha o campo vira um textarea (modo super estendido) e volta ao input ao apagar; o foco, o cursor e a seleção passam de um para o outro, sem clicar de novo.
- **/btw:** uma pergunta rápida a um agente sem interromper o trabalho, numa janela flutuante.
- **Fluxos em etapas:** no onboarding e no novo projeto, a barra troca as ações por chips numerados com a etapa atual.
- **Barra de sub-ações:** telas com ferramentas próprias, como o protótipo, mostram os botões delas logo acima da barra.
- **Comandos do provedor:** os comandos `/` da CLI escolhida também funcionam nas threads.
- **Execução rápida** (`Ctrl/⌘+Shift+K`): dispara uma tarefa pontual, com worktree temporário opcional, sem triagem nem plano.
- **Ações da página** com atalho Alt+n, também acessíveis pela busca global.
- **Painel (decisões e Acontecendo agora):**
  - **Decisões:** permissões, perguntas com respostas prontas e campo livre, escolhas, revisão de plano, memória sugerida. Dá para ignorar/descartar. Decisões de um clique (permissão e pergunta com até duas opções curtas) aparecem em linha na própria barra e na conversa.
  - **Acontecendo agora:** só os agentes trabalhando, com tarefa, etapas do plano vivo, últimas ações e fila; execuções interrompidas com Retomar/Descartar; agentes pausados.

### 7.3 Balões e momentos

- Balões empilhados acima da barra, um conjunto fixo, sem rolagem, com "fechar todos". Alertas temporários de 5 s (plano iniciado, task delegada, decisão pendente) e erros com origem visível.
- **Limite de plano:** balão com o mascote em 75% (aviso) e 90% (pausa) e ao renovar.
- **Provedor ausente ou sem login:** cartão no canto superior direito para cada provedor usado por algum agente que não está instalado ou logado, com o nome dele, o comando de instalação ou de login e "Ver detalhes" recolhido. "Verificar de novo" refaz o diagnóstico sem reiniciar o app; "Dispensar" fecha até a próxima verificação.
- **Momentos do time** (fato novo, decisão, conflito, conclusão…): preferências por tipo salvas e silenciamento adaptativo quando você ignora vários seguidos.
- **Festa:** balões e confetes ao concluir um card (ligada por padrão). Na página Tasks a celebração fica no quadro, sem o popup da barra.

### 7.4 Busca global

`Ctrl/⌘+K` abre uma paleta sobre o índice FTS5: projetos, cards, agentes, planos, artefatos, memórias, mensagens e ações das páginas.

---

## 8. Telas

### 8.1 Projetos

- Cartões responsivos com ícone, cor, caminho, estado e progresso, com busca e ordenação; projetos fixados primeiro.
- Sem projetos, uma seta indica "+ Novo projeto" e um guia visual de primeiros passos (6 etapas, setas estilo Excalidraw).
- Editar projeto: nome, cor, ícone, descrição e regras de permissão.

### 8.2 Novo projeto

Três etapas na barra:

1. **Origem:** pasta local ou repositório do GitHub (via `gh`, que nunca guarda o token), com inspeção da pasta/repositório, nome, ícone, cor e descrição.
2. **Time:** escolha do time e do modo de execução padrão.
3. **Primeiro pedido:** o pedido para o líder e, opcionalmente, o "Mapear grafo" do repositório.

### 8.3 Onboarding e tour guiado

- Primeira abertura: boas-vindas com o mascote, perfil (nome e foto obrigatórios), **provedores** (diagnóstico, login assistido e modelos por nível) e um resumo de como o app se organiza (thread, projeto e páginas). Dali o usuário começa o tour ou vai direto criar o projeto.
- **Tour guiado** nas telas reais: contorna o elemento de cada etapa (campo da thread, sidebar, páginas do projeto, panel, Inbox) sem bloquear o clique, e avança sozinho quando o usuário abre a próxima tela. Sem projeto, vai até a criação do primeiro; depois continua na conversa dele. As etapas em que dá para experimentar um pedido (tela inicial, primeiro pedido, Tasks e Agentes) trazem o texto pronto e o botão **Enviar pedido**: na tela inicial ele abre uma thread nova, nas demais vai para o #geral sem sair da página. Fora do tour, cada página mostra uma dica na primeira visita. Pular fica salvo. "Rever o onboarding" em Configurações › Geral.

### 8.4 Tasks (quadro do backlog)

Quadro kanban do projeto, com as colunas **Backlog** (A fazer), **Ready** (Pronto), **In progress** (Em andamento), **In review** (Em revisão) e **Done** (Concluído). A interface usa um idioma só nos rótulos.

- **Cada coluna rola sozinha**, com cabeçalho fixo e "Novo pedido" sempre à vista. Reordenação por arraste dentro da coluna, com prioridade, e ordenação por coluna.
- **Done** compacto, agrupado por data de conclusão e recolhível.
- **Busca e filtros** por texto, milestone, tempo desde a última atividade, interação (perguntas abertas, muita conversa) e ordenação por coluna.
- **Seleção em lote** com triagem em fila.
- **Milestones:** criar, editar, encerrar, atribuir cards e acompanhar o progresso.
- **Criar a partir de issue ou PR** do GitHub, ou importar issues do GitHub e do Linear (6.16). Duplicar um card copia descrição, critérios e plano, não a execução.
- **Arquivados:** modal com os cards arquivados e restauração rápida.
- **Card:** identificador público, até 3 etiquetas, título truncado, retrato do responsável no canto, estado em forma (não só cor), esforço, tempo de pensamento e consumo, progresso pelas etapas do plano ou pelos critérios. Cards filhos empilhados no pai. Ações nos três pontinhos: copiar identificador, arquivar, remover (com confirmação).
- **Movimento:** você move livremente entre as colunas; agentes não podem mover para Ready nem para Done. Ready com plano proposto mostra **Revisar plano**. Concluir o card limpa o worktree.
- **Pedir alterações** num card em In review: triar só a nova etapa, somar ao plano e voltar para In progress.

### 8.5 Modal do card

- Cabeçalho com seletor de coluna e menu `⋯` (arquivar, remover).
- Descrição, etiquetas editáveis, responsável (reatribuível), prioridade, esforço, milestone e onde o card roda (6.6).
- **Execução** pelo flow do time, de ponta a ponta por um agente só, ou automática.
- **Plano:** desdobramento por etapa em acordeão (uma aberta por vez, código como código), com agente, estado e roteiro de cada micro-tarefa; ajustar, aprovar, descartar ou importar um plano.
- **Ponto de revisão por etapa:** uma etapa marcada espera você aprovar ou pedir ajuste antes de liberar as seguintes.
- **Critérios de aceite** como checklist, marcados pelos agentes.
- **Perguntas da triagem** com respostas prontas e campo livre.
- **Atividade** com texto humano e datas relativas (data completa no hover).
- **Ligado a:** plano, thread, branch, commits e PR (refs de git ligadas à mão ou pelos agentes).
- **Tempo e custo** por agente e por etapa, e o comparativo de tempo humano estimado × IA real.
- **Resultado da revisão** com os pontos levantados e Aprovar / Devolver; caixa **/btw** rápida.

### 8.6 Conversas

- **Escopo:** toda mensagem pertence ao canal ou à thread em que foi enviada; não há chat direto com agente. Canais têm instruções próprias, podem nascer por time e ser arquivados.
- **Divisor de datas:** as conversas mostram "Hoje", "Ontem" ou a data por extenso onde o dia muda.
- **Threads livres:** conversa rápida sem card, com um agente ou um provedor/modelo escolhido na hora, esforço ajustável, worktree opcional, `/btw`, título automático e retomada se a execução cair. Pode virar um card ou um canal do projeto, levando o histórico.
- **Na sidebar:** canais (`#geral`, `#triagem`, `#logs` e os criados), threads com estado (viva, precisa de você, concluída) e a árvore de subthreads.
- **Centro:** mensagens estilo Discord (as suas à direita), com largura de leitura limitada, Markdown, tabelas, links de arquivo como cartões, anexos com miniatura e visualizador de imagem. Cada mensagem de agente mostra modelo, tokens e custo, e tem "Virar pedido" e citação.
  - **Atividade do turno:** pensamento resumido, ferramentas em uso com rótulos humanos em PT-BR (segredos redigidos), compactação de três ou mais ferramentas seguidas, permissões automáticas recolhidas num bloco próprio e etapas de trabalho num modal.
  - **Plano vivo do turno** (`TurnPlan`): o checklist interno do agente num cartão único, também no painel Acontecendo agora.
  - **Mini árvore de subprocessos:** processos filhos e subagentes em execução, com o mesmo indicador de estado.
  - **Delegações** numa linha no eixo das mensagens, recolhidas quando longas, com custo e tokens.
  - **Decisões e permissões em linha**, com as mesmas ações do painel.
  - **Voltar para antes deste turno** e o cartão de execução com cada mudança da tarefa.
  - **Aba Terminal** nas conversas com agente: comandos com ok/falhou, duração e saída.
- **Painel fixo da thread:** progresso da task (etapas e critérios), subthreads e filtro por agente.
- **Fila do agente:** pedidos com quem pediu, editar, subir ou tirar; a fila vira aba em tela estreita.
- **#triagem:** estados ao vivo da triagem, resumo dos planos, pré-aprovação, caixa de ajustes e conversa direta com quem triou.
- **Limpar conversa** com escopo e confirmação; **Retomar / verificar** só em threads paradas.

### 8.7 Mapa do time e orquestração

- **Mapa:** uma linha por time, uma coluna por camada, com os agentes reais, estado e tarefa, e o painel de atividade do agente.
- **Orquestração (fluxo visual):** blocos de agentes ligados por setas e **gateways** (decisão, paralelo, junção), com arraste, posicionamento automático sem sobreposição e validação do fluxo (ramos com erro, junção até o fim). Cada seta e gateway abre um painel flutuante perto do cursor para configurar a regra e o alinhamento. Comunicação entre agentes com Alt+arraste.
- **Times:** criar, editar, remover (os cards são reatribuídos), definir líder e camadas; "Descartar alterações" no rascunho do fluxo.
- **Configurações da orquestração:** triagem automática, validação final, julgamento do fluxo inteiro pelo líder, paralelismo e limites de turno.

### 8.8 Agentes, papéis e portabilidade

- **Por projeto:** agentes, papéis e flows pertencem ao projeto. Dá para copiar de outro projeto e exportar ou importar tudo num pacote.

- **Agentes:** criar pela interface, editar, duplicar como instância, excluir. Nomes únicos; `Ember` é reservado.
- **Ficha do agente** em seções: **Identidade** (nome, retrato, papel), **Cérebro** ("Seguir o provedor principal" no topo da ficha, ou provedor próprio; nível em um clique, que vale também sobre o principal; modelo, esforço de raciocínio, desvio temporário; comando de invocação opcional, vazio usa o do provedor), **Sabe** (skills, diretórios extras com `--add-dir`), **Faz** (ferramentas e permissões), **Regras** (instruções, com editor ampliado) e **Me notificar**. Exportar perfil.
- **Retratos:** biblioteca de identidades em famílias (gotas, cristais, formas base…), com emoções e animações conforme o estado.
- **Papéis:** lista responsiva, criar, editar e excluir (um papel em uso não pode ser apagado).
- **AgentPicker:** seletor pesquisável com retrato, papel, provedor ativo e tamanho da fila, usado na barra, em Tasks, Estatísticas e Conversas.

### 8.9 Artefatos

- Tipos: **Plano**, **Documento**, **Especificação**, **Checklist**, **Arquitetura**, **Decisão**, **Protótipo** (8.14), **Arquivo** e **Link**.
- **Arraste links e arquivos** para criar artefatos: o link guarda o conteúdo da página em Markdown e pode ser relido.
- **Triagem por agente** do conteúdo de terceiros numa sessão isolada, sem ferramentas; a resposta fica em aba própria, sem alterar o original.
- **Grupos e versões:** organizar em grupos, duplicar, ver o histórico e restaurar.
- Grade de folhas ou **lista**, agrupada por estado (Precisa de você, Em execução, Prontos, Concluídos recolhido) e recência, com busca por título, id e resumo e filtro de estado. Abas de tipo no plural.
- O selo do plano segue a coluna do card ligado, e o plano leva ao card no quadro.
- Planos com etapas, critérios e progresso; editar, baixar `.md`, importar e triar um plano. Excluir um plano remove as etapas em cascata.
- Arquivos gerados pelos agentes viram artefatos por padrão, com links clicáveis na conversa.

### 8.10 Memória e grafo

- Lista de fatos com autor, origem, ala e sala; aprovar, editar ou esquecer.
- **Grafo de contexto** interativo (pan, zoom, arrastar nós, anti-colisão), com nós de cards, arquivos, módulos e memórias, arestas "substituído por" e risco de conflito, e a categoria Arquivo.
- **Otimizações sugeridas** pelo grafo e **Sugestões** da revisão em segundo plano (memórias e skills), com aplicar ou dispensar.
- O mesmo canvas é usado no modal de contexto aberto a partir do card.

### 8.11 Estatísticas

- Período de 7, 14, 30 ou 90 dias, filtro visual por agente (retratos, com instâncias agrupadas ao agente principal).
- Tokens por dia, por provedor e por agente (pizza), custo equivalente, tarefas concluídas, esforço e comparativo humano × IA, com tooltips nos pontos dos gráficos.
- Uso dos planos por provedor, com ritmo e histórico.

### 8.12 Configurações

Abre em janela modal, com busca e navegação à esquerda:

| Sub-página | O que tem |
|---|---|
| **Geral** | Idioma, tema (claro/escuro), animação de montagem dos protótipos, hibernação de terminais parados, atalhos e "Rever o onboarding" |
| **Projetos** | Base dos cards (onde rodam, branch de origem), issues do GitHub e do Linear |
| **Provedores** | Ordem (o primeiro é o principal; os de baixo são o backup), cadastro e login, configuração da CLI num terminal embutido, modelos por nível, esforço, desvios temporários e variáveis |
| **Permissões** | Modo de execução, regras "sempre permitir", comandos liberados, triagem de artefatos e continuação automática |
| **Advisor** | Escopo (projeto ou app), modo, papéis revisados, níveis leve e de consulta, consultas por etapa |
| **Memória e skills** | Modo de aprendizado (perguntar/automático), cadência da revisão, detalhe do grafo e reindexação |
| **Uso e limites** | Uso ao vivo, pausa, modo econômico e exceções por agente, modelo por tipo de etapa e compactação |
| **Conectores** | Servidores MCP externos (6.16) |
| **Pesquisa** | Provedor auxiliar de busca na web e Firecrawl |
| **Transcrição** | Motor, modelo e microfone (6.15) |
| **Barra de ação e avisos** | Notificações nativas, modo da barra, chama, fluxos em etapas, momentos e duração dos balões |
| **Privacidade e dados** | Versão, atualização do app e dos provedores, pasta de dados e apagar dados |

### 8.13 Skills

Página ainda fora da navegação, com exemplos (TDD, systematic-debugging, write-plan…). Ainda não lê as skills reais dos agentes; as sugestões de `SKILL.md` chegam por Memória.

### 8.14 Protótipos

Canvas para desenhar telas com os agentes: cada tela é um frame em HTML/CSS/JS que funciona de verdade, e todo protótipo tem um frame de design com cores, tipografia e componentes.

- **Pedir e acompanhar:** um pedido simples vira um fluxo de telas ligadas entre si. O cursor do agente aparece no frame que ele edita, e só o que mudou é animado. Os agentes editam e inspecionam o protótipo sem pedir permissão, em qualquer modo de execução.
- **Três ferramentas:** **Interagir** (padrão: o clique esquerdo usa a tela de verdade e o direito abre as ações do elemento), **Selecionar** e **Mover canvas**.
- **Marcar uma área:** com Selecionar, arraste um retângulo em qualquer lugar, mesmo sem elemento ou atravessando telas. A área é o próprio alvo: nada dentro dela fica selecionado, e o agente recebe a posição na página, o bloco em volta e o código do que está ali só para achar o ponto.
- **Pedido direto ao ponto:** cada alvo vai com o trecho exato do código, o componente e as outras telas que o repetem. O agente altera ali e depois atualiza os similares, sem reler o protótipo inteiro.
- **Mover e dar zoom:** segurar a roda ou o botão direito arrasta o canvas em qualquer ponto, até dentro de uma tela; `Ctrl` + roda dá zoom.
- **Ajuda:** painel com os gestos desenhados, no canto inferior direito. Vem aberto até ser fechado uma vez; em telas menores começa como ícone.
- **Telas:** criar, mover, redimensionar pelas bordas, escolher o dispositivo, duplicar, auto-organizar, editar o código e enviar imagens e fontes.
- **Camadas, comentários e histórico:** árvore de elementos, comentários presos a eles, versões por turno com pedido e resposta, comparação lado a lado e desfazer o último turno de um agente.
- **Inspeção:** o agente renderiza a tela na janela e confere erros, estouro de layout e captura antes de entregar.
- **Exportar e importar:** um `.zip` leva telas, componentes, assets, tokens, comentários e uma prévia navegável, e pode ser reaberto em outro projeto. O mesmo botão de importar (ou soltar o arquivo na página) reconhece o protótipo pelo manifesto do `.zip`. Também exporta como páginas HTML independentes.
- **Voz e barra:** pedidos falados ou digitados vão para a thread do protótipo; um clique cria um card a partir dele.

### 8.15 Inbox

Decisões, permissões, revisões e erros de todos os projetos num só lugar, com um ponto no ícone quando há algo novo.

### 8.16 Diff, arquivos e terminais

- **Diff & review:** alterações por card e por worktree com totais, histórico de commits, comentários por linha enviados ao agente autor, commit de arquivos selecionados, desfazer o último commit, troca de branch protegida e sincronização com o remoto.
- **Arquivos:** visões Files, Changes e History, busca por nome e conteúdo, editor com destaque de sintaxe, abas reordenáveis e arrastar arquivo para o pedido.
- **Terminais** reais embutidos, reordenáveis por arraste e recuperados depois de uma interrupção. Os parados do Claude Code podem hibernar e voltam com a mesma conversa.

---

## 9. Fluxo ponta a ponta

1. Você pede pela barra, por "+ Novo pedido" em Tasks ou por "Virar pedido" numa mensagem.
2. O Ember roteia: conversa simples é respondida; demanda vira card em **triagem** no Backlog e no `#triagem`. `@Agente` manda direto.
3. O líder do time faz a triagem (orquestração, memória, código), pergunta o que faltar como decisão e grava o plano com etapas para os agentes do fluxo e o esforço.
4. Você revisa o plano: ajustar, descartar ou aprovar. Aprovar vincula e leva o card para Ready.
5. Ao iniciar, nasce o worktree `vokia/<id>` (com setup e porta), o card vai para In progress e a orquestração libera as etapas conforme as dependências, em paralelo quando possível, escalando instâncias se preciso.
6. Comandos sensíveis viram decisões, conforme o modo de execução. Agentes parados são retomados pelo anti-abandono; etapas paradas recebem ping do watchdog.
7. Concluídas as etapas e os critérios, o agente envia para revisão; o card vai para In review. O revisor aprova ou devolve com os pontos levantados.
8. Aprovado, o card vai para Done, o worktree é limpo (teardown antes), a celebração aparece e a revisão em segundo plano propõe memórias e skills.
9. Se a cota do provedor chega perto do limite, a barra avisa em 75%; em 90%, pausa (se ligado) ou o fallback assume, levando o pacote de passagem.

---

## 10. Regras e critérios de funcionamento

Invariantes que o código garante e que valem como critério de aceite de qualquer mudança:

- **Card:** só nasce em triagem quando vem de pedido; agentes não movem para Ready nem Done; aprovar plano não inicia execução; a continuação automática só age em In progress e In review e nunca com plano esperando aprovação.
- **Plano:** cobre todos os agentes configurados no fluxo; etapas só começam com as dependências concluídas; remover um card com plano remove o plano e as etapas.
- **Delegação:** pedidos repetidos são deduplicados; delegação para agente inexistente ou fora do time é recusada com o motivo, como texto da ferramenta.
- **Permissão:** "Sempre" por raiz recusa operadores compostos (`&&`, `|`, `;`); o modo escolhido numa conversa vale até o app fechar e depois volta ao padrão do projeto; Bypass pede confirmação.
- **Memória:** fato com arquivo inexistente é recusado; fato repetido reforça a aresta; fato substituído sai do contexto.
- **MCP:** `tools/list` respeita o teto de bytes por escopo (teste falha se crescer); comando novo entra pelo dispatcher, não como tool.
- **Uso:** leituras de cota têm cache de 4 min; a pausa automática só age se estiver ligada.
- **Interface:** todo texto vem do i18n (pt-BR e en-US com as mesmas chaves); cores só por tokens; modais fecham com Esc e clique fora e devolvem o foco; botão destrutivo pede confirmação.
- **Build:** `cargo check --bins` sem avisos; `cargo test --quiet -- --skip live_session` e `npm run typecheck` passando.

---

## 11. Sistema visual

- **Direção "Caderno de Bordo"** (desde a v0.8): papel, grafite, tinta azul de caneta e marca-texto, dois raios, sombra de papel e traço à mão estilo Excalidraw (`ui/sketch/`) só onde se pensa: canvas, notas e anotações. A fonte manual Caveat só em anotações.
- **Tokens** claro e escuro com `light-dark()`: fundo, superfícies, linha, tinta, texto suave, acento, verde (trabalhando), laranja (precisa de você), vermelho (erro).
- **Tipografia:** Geist (interface), Geist Mono (código), Caveat (anotações).
- **Componentes base** em `desktop/src/ui/`: botão, selo, chip, segmentado, campo, select, combobox, switch, checkbox, progresso de lápis, tabela, tooltip, confirmação, visualizador de imagem, skeleton, vazio e os botões padronizados de criar, editar, fechar e excluir.
- **Estados por forma:** executando (anel tracejado e ▶), esperando (pílula com três pontos), concluído (selo com ✓), falha (losango com ✕), pausado (esmaecido e ‖).
- Uma ação principal por tela.

## 12. Segurança e privacidade

- O app nunca toca em credenciais: login e troca de conta acontecem na CLI. Variáveis de provedor (gateways, chaves opcionais) ficam num cofre local e são redigidas em logs e leituras de ambiente.
- Permissões por projeto e por modo de execução; pedidos fora do permitido viram decisões.
- Dados locais; a única saída de rede do app é a checagem de atualização no GitHub Releases, com a assinatura de cada download conferida pela chave pública embutida.
- O servidor MCP é local e cada sessão recebe um token próprio pelo ambiente.

---

## 13. Ainda não implementado

Visão que continua valendo, com o requisito em `docs/backlog/` quando existe:

| Tema | Situação |
|---|---|
| Classificação do pedido em balão ("parece pequeno / parece feature") | Hoje o Ember roteia sem o balão de confirmação ([010](backlog/010.md)) |
| Barra fora do app: bandeja completa, widget na barra de tarefas, lateral da tela | Bandeja só com Abrir/Sair ([018](backlog/018.md), [019](backlog/019.md), [020](backlog/020.md)) |
| Telas de sistema (vazio sem features, CLI ausente) | Splash e atualização existem ([033](backlog/033.md)) |
| `@todos` e reações nas mensagens | [034](backlog/034.md) |
| Linha do tempo de eventos da orquestração (a tabela já existe) | [041](backlog/041.md) |
| Dependência entre cards | [043](backlog/043.md) |
| Comparar agentes na mesma tarefa | [046](backlog/046.md) |
| Automações e gatilhos | [047](backlog/047.md) |
| Limite de trabalho em andamento e tempo de ciclo | [049](backlog/049.md), [060](backlog/060.md) |
| Separar decisão e efeito na orquestração | [050](backlog/050.md) |
| Acesso remoto e celular | [051](backlog/051.md) |
| Card com conteúdo por coluna, visão em lista, painel lateral | [057](backlog/057.md), [059](backlog/059.md), [061](backlog/061.md) |
| Compactação de contexto em camadas e projeção purificada | Parcial ([102](backlog/102.md), [103](backlog/103.md)) |
| Benchmark de orquestração | [112](backlog/112.md) (adiado) |
| Replay de feature entregue | Sem requisito |
| Whiteboard, Mermaid, PlantUML e Casos de uso como artefatos | Sem requisito |
| Skills reais, canal beta | Sem requisito |
| macOS e Linux | Sem requisito |

## 13.1 Diagramas de arquitetura e fluxos

- [Arquitetura geral (Vue → Tauri IPC → Rust)](diagramas/arquitetura-geral.mmd)
- [Ciclo completo do card (do pedido ao merge)](diagramas/ciclo-do-card.mmd)
- [Adaptadores e streaming dos provedores (Claude, Codex, ACP)](diagramas/adaptadores-provedores.mmd)
- [Modelo de dados SQLite](diagramas/modelo-dados-sqlite.mmd)
- [Barra de ação](diagramas/barra-de-acao.mmd)
- [Estados do agente e da interface](diagramas/estados-do-agente.mmd) · [cobertura e código a adaptar](propostas/estados-visuais.md)
- [Mapa de evolução do Roadmap](diagramas/mapa-roadmap.mmd)

## 14. Riscos

- **Termos de uso das CLIs:** o app executa as CLIs oficiais sem modificar e sem intermediar tokens. Isso precisa ser mantido a cada atualização delas.
- **Mudanças nas CLIs:** os adaptadores dependem de formatos de saída (stream-json, app-server, ACP) que mudam sem aviso. Mitigação: testes de regressão com fixtures versionadas.
- **Conflitos entre cards:** worktree por card isola a edição, mas o merge pode conflitar. Ainda não há dependência entre cards (043).
- **Custo e limites:** muitos agentes em paralelo consomem rápido a janela de 5 h. Mitigação: medidor na sidebar, avisos, pausa opcional, fallback e estatísticas.
- **Release quebrada:** todos atualizam ao abrir. Mitigação: testes na Action e publicação manual do rascunho.
- **Excesso de decisões:** modos Auto e "Sempre neste projeto", decisões em linha e descarte reduzem o ruído.

## 15. Histórico de versões

| Versão | Data | Destaques |
|---|---|---|
| 0.2 | 01/11 | Pausa por projeto, painel de decisões e Acontecendo agora, SQLite, projetos, backlog |
| 0.3 | 11/11 | Kanban com triagem, criação de agentes, avatares, mapa por camadas |
| 0.4 | 19/11 | Servidor MCP, delegação, canais, terminal, orquestração por camadas e fluxo, worktree por item, réplicas |
| 0.5 | 21/11 | Provedores dinâmicos (Claude, Codex, OpenCode, Antigravity, custom), `vokia-cli`, fallback, metadados de custo |
| 0.6 | 21/11 | 100% dos comandos via MCP e CLI, artefatos livres, retomada de fluxo |
| 0.7 | 22/11 | Pensamento ao vivo, watchdog de delegações, permissão por comando raiz |
| 0.8 | 22/11 | Identidade "Caderno de Bordo", Tasks, modais padronizados |
| 0.9–0.12 | 22–24/11 | Threads por task, modo de execução, triagem automática, plano por etapas com dependências |
| 0.13 | 25/11 | Multi-provedor com app-server e ACP, cotas, AgentPicker, ficha do agente, plano vivo, anti-abandono, busca ⌘K, revisão de memória |
| 0.14–0.15 | 26/11 | `#triagem`, kanban compacto com ids, triagem em lote, grafo bi-temporal |
| 0.20 | 27/11 | Instâncias e filas, fluxo de fallback, momentos, notificações nativas, preparo de worktree |
| 0.21–0.22 | 27/11–01/12 | Subthreads, /btw, Vokia Decision |
| 0.23 | 01/12 | i18n pt-BR/en-US, esforço Fibonacci, emoções nos retratos |
| 0.24 | 02/12 | Delegações paralelas sem teto, tour guiado, grafo interativo, festa ao concluir |
| 0.25 | 02–03/12 | i18n completo, anexos inline, pedir alterações em revisão, arquivados, tempo e custo por etapa, escala automática de instâncias |
| 0.26–0.29 | 04–10/12 | Explorer de arquivos e worktrees (`WorkspaceTreePanel`), plano vivo do turno (`TurnPlanCard`), encerramento seguro (`CloseConfirmDialog`), terminal ao vivo na mensagem (`AgentLiveTerminalCard`, Codex `outputDelta`, ACP `terminal/*`) |
| 0.30 | 10/12 | Card a partir de issue ou PR, ambiente por card, worktree de qualquer origem, `.worktreeinclude`, editor de arquivos |
| 0.31 | 13/12 | Transcrição com Whisper, conectores MCP, canais por time com instruções, leitura de tweets, uso por provedor |
| 0.32 | 14/12 | Identidade Vokia flame, novos cards de projeto |
| 0.40 | até 20/12 | Protótipos com canvas ao vivo, issues do GitHub e do Linear, decisões na linha do tempo, planos em abas |
| 0.50 | 26/12 | Sidebar única, painel lateral, Work Hub e threads livres, chamadas de voz, Design System, milestones, portabilidade de agentes e flows, terminais reordenáveis |
| `develop` | 27/12 | Modo de execução como único controle de permissão, comandos dos provedores nas threads, configuração de CLI em terminal embutido, prompts prontos no tour; protótipo com seleção de área, redimensionar telas, arraste do canvas em qualquer ponto, ajuda e exportação/importação em `.zip` |
