# Roadmap de ideias · Vokia

Investigação das ideias do NOTES (dez/2026), com o que já existe, as decisões tomadas, as referências e a ordem de execução. Cada item com número tem um requisito em [backlog/](backlog/). O comportamento já entregue está em [vokia-visao-de-produto.md](vokia-visao-de-produto.md).

Revisado em 2026-12-04, sobre a v0.25.7.

## 1. Já existe (saiu do NOTES)

Conferido no código; não entra no roadmap:

- Ignorar/descartar decisão; modo Auto e Bypass; aba de arquivados no quadro.
- Pedido de plano, card criado e chamadas MCP/CLI aparecem como ferramenta com ícone e descrição.
- Mencionar tasks (`#task`), arquivos citados como mini card com caminho no hover.
- Ícone da fila na barra; fila própria por agente e por instância; limite de instâncias.
- Selecionar modelo e esforço por agente; fallback automático; só o Ember é embutido.
- Contagem de permissões pela raiz do comando; confirmações em modal.
- Plano proposto é artefato; Markdown e tabelas no chat; i18n pt-BR/en-US.
- Estado "Aguardando <agente>"; árvore de shells e subagentes em execução.
- Botão "Mapear grafo" e grafo de memória inspirado no Vesalius/MemPalace (bi-temporal).
- Erro de limite de uso tratado em balão (`UsageLimitFailedNotice`) — revisar no item 107.

## 2. Decisões tomadas

| Tema | Decisão |
|---|---|
| Bugs de orquestração | Etapa 0, antes de tudo, com reprodução E2E. |
| Modo econômico | Completo, em níveis: Normal, Econômico e Super econômico. |
| Mídia, esteiras e kanban customizado | Planejamento futuro. Quando entrar: motor de esteiras genérico primeiro; vídeo (Remotion), imagem, som e design viram templates sobre ele. |
| Licença | Futuro. Gratuito com limite de 1 projeto; licença permanente com updates para sempre; código fechado; login de conta. Ideia de backend: Supabase (auth + licenças) com webhook de pagamento. |
| Orquestrador | Entram meta-pedidos, advisor e agentes observadores. Lotes com fila ficam de fora por ora. |
| Comunicação entre agentes | Push por eventos, com watchdog só como rede de segurança, validado por benchmark. |
| Loops no fluxo | Seta de retorno com limite de voltas e ação ao estourar. |
| Personalidade | Tags reutilizáveis + instruções em camadas (papel < time < agente no time < card). |
| Decisão com prazo | Opcional por decisão, desligado por padrão, só para decisões reversíveis. |
| Renderização | KaTeX, Mermaid, HTML em sandbox e colagens grandes como chip. |
| Composer | A expansão já existe: corrigir o foco perdido ao passar de estendido para super estendido. |
| Conversa | Estado Enviando, feedback fora de Conversas, rolagem virtual, busca, `!bash` e menu nas threads. |
| Card × artefato | Independentes; a confirmação oferece remover o ligado (desmarcado). |
| Quadro | Duplicar card e Editar com IA. Replay e metas ficam para depois. |
| Projetos | Worktree só quando preciso, projeto automático, diagnóstico e explorer. |
| Ao vivo | Árvore do plano, fluxo animado, olhos e emoções, progresso no anel. |
| Integrações | Discord Rich Presence, ditado por voz e navegador do agente. |
| Skills | Skills dentro de Agentes, skills do Vokia e leitura de regras globais. |
| Permissões | Allowlist configurável, modo computador e encerramento seguro. |
| Eficiência | Benchmark, auto compact e log/grafo de decisões. Contrato JSON validado fica anotado como futuro. |

## 3. Etapas

A ordem segue dependência e risco: primeiro o que corrige o que existe, depois o que reduz custo (e destrava rodar mais agentes), depois capacidade nova.

### Etapa 0 · Correções

| ID | Item |
|---|---|
| [104](backlog/104.md) | Marcador de decisão em texto vira decisão real |
| [105](backlog/105.md) | Resposta de decisão edita o card de origem |
| [106](backlog/106.md) | Foco do composer ao trocar de modo |
| [107](backlog/107.md) | Erros das CLIs com UX clara |
| [108](backlog/108.md) | Despacho de eventos do front por registro (inversão de dependência) |

Conferir no código antes de abrir requisito (podem já estar resolvidos): texto "workspace" no trilho e alinhamento dos ícones recolhido/expandido; título "Etapas" sem etapas; selo "temporário" só na mensagem em que o fallback ocorreu, salvo no banco; estado do agente sem alternar durante uma tarefa; mensagens alinhadas em telas estreitas; texto quebrado da barra ("2 em paralelo · … ☰ · entra na fila dele").

### Etapa 1 · Custo e eficiência

| ID | Item |
|---|---|
| [109](backlog/109.md) | Modo econômico em níveis |
| [110](backlog/110.md) | Roteamento de modelo e esforço por tarefa |
| [111](backlog/111.md) | Auto compact |
| [112](backlog/112.md) | Benchmark de orquestração |
| [113](backlog/113.md) | Comunicação entre agentes por eventos |

### Etapa 2 · Orquestrador

| ID | Item |
|---|---|
| [114](backlog/114.md) | Meta-pedidos sobre o próprio Vokia |
| [115](backlog/115.md) | Advisor |
| [116](backlog/116.md) | Agentes observadores |
| [117](backlog/117.md) | Seta de retorno com limite de voltas |
| [118](backlog/118.md) | Personalidade por tags e instruções em camadas |
| [119](backlog/119.md) | Decisão com prazo opcional |
| [120](backlog/120.md) | Log e grafo de decisões |

### Etapa 3 · Conversa e barra

| ID | Item |
|---|---|
| [121](backlog/121.md) | Renderização rica: KaTeX, Mermaid, HTML em sandbox e colagens |
| [122](backlog/122.md) | Estado Enviando e feedback fora de Conversas |
| [123](backlog/123.md) | Rolagem virtual e busca na conversa |
| [124](backlog/124.md) | Bash com `!` no composer |
| [125](backlog/125.md) | Menu nas threads |

### Etapa 4 · Quadro e projetos

| ID | Item |
|---|---|
| [126](backlog/126.md) | Duplicar card |
| [127](backlog/127.md) | Editar com IA |
| [128](backlog/128.md) | Card e artefato independentes |
| [129](backlog/129.md) | Worktree só quando preciso |
| [130](backlog/130.md) | Projeto automático |
| [131](backlog/131.md) | Diagnóstico do projeto |
| [132](backlog/132.md) | Explorer de arquivos |

### Etapa 5 · Orquestração ao vivo

| ID | Item |
|---|---|
| [133](backlog/133.md) | Árvore do plano ao vivo e progresso no anel |
| [134](backlog/134.md) | Fluxo animado |
| [135](backlog/135.md) | Olhos e emoções por estado |

### Etapa 6 · Skills e permissões

| ID | Item |
|---|---|
| [136](backlog/136.md) | Skills dentro de Agentes |
| [137](backlog/137.md) | Skills do Vokia |
| [138](backlog/138.md) | Regras globais dos provedores |
| [139](backlog/139.md) | Allowlist de comandos configurável |
| [140](backlog/140.md) | Modo computador |
| [141](backlog/141.md) | Encerramento seguro |

### Etapa 7 · Integrações

| ID | Item |
|---|---|
| [142](backlog/142.md) | Discord Rich Presence |
| [143](backlog/143.md) | Ditado por voz e melhorar prompt |
| [144](backlog/144.md) | Navegador do agente |

## 4. Futuro (anotado, sem requisito)

- **Esteiras e kanban customizado:** motor de esteiras (etapas, portões de decisão, quem atua) que define as colunas do quadro; o quadro atual vira a esteira "Software". Sobre ele: vídeo com [Remotion](https://remotion.dev/) (`renderMedia()` gera MP4 a partir de React, com props por vídeo; licença gratuita só até 3 pessoas por empresa), imagem, som e uma tela de design/protótipo no estilo dos canvas com agentes ([Figma](https://www.figma.com/solutions/ai-design-agent/), [Replit Canvas](https://docs.replit.com/features/design/canvas)). "Synara" não foi encontrado na busca; confirmar o nome.
- **Licença e distribuição:** grátis com 1 projeto, licença permanente com updates para sempre, código fechado, login de conta. Backend sugerido: Supabase (auth + tabela de licenças) com webhook do checkout (Polar, Lemon Squeezy ou Stripe); o app guarda um token assinado para funcionar offline por N dias. Fechar o código exige mover as releases para um repositório público só de binários ou um endpoint próprio, porque o updater hoje lê `Eman134/Vokia`.
- **Contrato JSON validado** nas entradas e saídas de ferramentas e CLI, com correção de formato por código.
- **Modelo local** (Ollama/llama.cpp) para classificar pedidos e orquestrar na dúvida.
- **Temas de elenco** pelo `vokia-cli` (Grécia, Deuses, Minérios): nomes, retratos e personalidades.
- **Lotes com fila:** "para cada plano que eu mandar, aloque o melhor agente, revise e ponha pronto no backlog".
- Replay do card (só depois que alguma etapa começou), metas/mini Linear, pets, cliente HTTP estilo Postman, chat em widgets com statusbar, artefatos de link, mini grafo por conversa, fixar painel com autofechamento, resumo inicial da resposta, breadcrumb melhorado, manter o computador acordado enquanto há agentes trabalhando ("awake"), papéis gerais além do Ember (PO geral, Artefatos geral).

## 5. Referências

- Prazo em pergunta de agente: o Claude Code passou a seguir sozinho após 60 s sem resposta e recebeu reclamações de decisões indesejadas, o que motivou a regra "só reversíveis, desligado por padrão" ([classmethod](https://dev.classmethod.jp/en/articles/claude-code-ask-user-question-timeout/), [issue 73393](https://claudeissues.com/issue/73393-askuserquestion-60s-auto-proceed-is-too-short-for-considered-decisions-make-the)).
- Discord: [tauri-plugin-drpc](https://docs.rs/tauri-plugin-drpc) e o crate `discord-rich-presence`; a presença roda numa thread própria.
- Vídeo: [Remotion](https://remotion.dev/), [renderMedia](https://remotion.dev/docs/renderer/render-media).
- Canvas com agentes: [Progress](https://www.progress.com/blogs/designing-on-the-canvas-with-agents), [Figma](https://www.figma.com/solutions/ai-design-agent/).
- Memória e grafo: [Vesalius](https://github.com/haplollc/Vesalius) (já usado no item 100).
