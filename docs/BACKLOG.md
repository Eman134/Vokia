# Backlog · Vokia

Requisitos que **ainda não estão implementados** ou estão parciais. O backlog é temporário: quando um requisito fica pronto, o arquivo sai de `backlog/` e o comportamento passa a ser descrito em [vokia-visao-de-produto.md](vokia-visao-de-produto.md), que é a referência do produto.

Revisado no código em 2026-12-10 (v0.29.2). Os requisitos concluídos (001–009, 011–017, 021–032, 035, 036, 040, 042, 045, 052–056, 058, 062–070, 072, 073, 075–101, 104, 105, 115, 132, 133, 141) foram removidos; `019` e `020` foram movidos para plano futuro em [IDEIAS.md](IDEIAS.md).

## A · Barra de ação

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 010 | Triagem inteligente (agente único × time/auto) | Roteia tarefas pequenas para um agente e exibe opções de time/auto em features quando há divergência ou modo auto. | [010](backlog/010.md) |

## B · Fora do app

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 018 | Barra fora do app: ícone na bandeja | A bandeja tem "Abrir Vokia" e "Sair"; falta o painel com estado, decisões e limites. *(Widgets `019` e `020` movidos para plano futuro.)* | [018](backlog/018.md) |

## C · Telas de sistema e conversa

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 033 | Telas de sistema: splash, atualização, vazio e CLI ausente | Splash e atualização prontos; faltam a tela de vazio sem features e a de CLI ausente. | [033](backlog/033.md) |
| 034 | Menção @todos e reações nas mensagens *(baixa prioridade)* | Pendente (`todos` é só um nome reservado). | [034](backlog/034.md) |

## G · Entrega e orquestração

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 037 | Checkpoint por turno e desfazer | Pendente. | [037](backlog/037.md) |
| 038 | Diff do card com comentário na linha | Pendente; a página Diff e revisão não existe. | [038](backlog/038.md) |
| 039 | PR e vigilância de CI | Pendente; o card só guarda refs de PR ligadas à mão ou por agente. | [039](backlog/039.md) |
| 041 | Registro de eventos da orquestração | Parcial: a tabela `orchestration_events` registra memória e handoff; faltam delegação, turno, revisão e a linha do tempo. | [041](backlog/041.md) |
| 043 | Dependência entre cards | Pendente (só existe dependência entre etapas do mesmo plano). | [043](backlog/043.md) |
| 044 | Estado do git no card do kanban | Parcial: refs de commit, branch e PR existem; faltam tamanho do diff e CI no card. | [044](backlog/044.md) |
| 046 | Comparar agentes na mesma tarefa | Pendente. | [046](backlog/046.md) |
| 047 | Automações e gatilhos | Pendente. | [047](backlog/047.md) |
| 048 | Issues do GitHub e do Linear no backlog | Pendente. | [048](backlog/048.md) |
| 049 | Limite de trabalho em andamento e tempo de ciclo | Pendente. | [049](backlog/049.md) |
| 050 | Separar decisão e efeito na orquestração | Pendente (o `decision/` atual é o Vokia Decision, outro assunto). | [050](backlog/050.md) |
| 051 | Acesso remoto e celular | Pendente. Fora do marco 1.0.0. | [051](backlog/051.md) |

## H · Interface e experiência

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 057 | Card sem repetição e conteúdo por coluna | Parcial: a linha do plano não repete o título; falta o conteúdo por coluna. | [057](backlog/057.md) |
| 059 | Visão em lista para consulta | Pendente no quadro de Tasks (Artefatos já tem lista). | [059](backlog/059.md) |
| 060 | Limite de trabalho visível na coluna | Pendente; depende de 049. | [060](backlog/060.md) |
| 061 | Painel lateral no lugar do modal do card | Pendente. | [061](backlog/061.md) |
| 074 | Atalhos de teclado | Pendente no quadro (hoje só Esc). | [074](backlog/074.md) |
| 155 | Work global com threads agrupadas por projeto | Torna a lista do Work global, agrupada por projeto com "Precisa de você" e selos, mantendo cada conversa presa a um projeto. | [155](backlog/155.md) |

## I · Contexto e memória

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 102 | Compactação dinâmica em camadas e orçamento de tokens | Parcial: pacote de passagem de 32 KB, etapas compactas e `history_read`; faltam resumos em árvore, purga de saídas longas e métrica de economia. | [102](backlog/102.md) |
| 103 | Projeções determinísticas e contratos fail-closed | Parcial: contrato fail-closed no `memory_graph_save` e log de eventos de memória; faltam a projeção purificada e o log de recusas. | [103](backlog/103.md) |

## J · Ideias e evolução

Ordem de execução consolidada em [roadmap.md](roadmap.md).

### Etapa 0 · Correções

Concluída: os itens 104 a 108 já estão no produto (ver `vokia-visao-de-produto.md`).

### Etapa 1 · Custo e eficiência

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 112 | Benchmark de orquestração | Mede custo, tempo e acerto da orquestração para decidir modelo e esforço do orquestrador e o que deve virar código. | [112](backlog/112.md) |

### Etapa 2 · Orquestrador

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 114 | Meta-pedidos sobre o próprio Vokia | Faz o Ember entender pedidos sobre a equipe e a configuração, não só sobre o código do projeto. | [114](backlog/114.md) |
| 116 | Agentes observadores | Permite que um agente fora do fluxo comente, reaja ou opine numa conversa quando um gatilho bate. | [116](backlog/116.md) |
| 117 | Seta de retorno com limite de voltas | Modela loops como implementador → tester → revisor com limite explícito. | [117](backlog/117.md) |
| 118 | Personalidade por tags e instruções em camadas | Dá personalidade e regras específicas aos agentes sem duplicar instruções. | [118](backlog/118.md) |
| 119 | Decisão com prazo opcional | Permite que decisões reversíveis sigam com a opção recomendada após um prazo, sem decidir sozinho o que é destrutivo. | [119](backlog/119.md) |
| 120 | Log e grafo de decisões | Transforma toda decisão respondida em contexto reaproveitável. | [120](backlog/120.md) |

### Etapa 3 · Conversa e barra

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 121 | Renderização rica no chat | Mostra fórmulas, diagramas, HTML e colagens grandes de forma legível, offline. | [121](backlog/121.md) |
| 122 | Estado Enviando e feedback fora de Conversas | Mostra que o pedido saiu e o que está acontecendo com ele, em qualquer tela. | [122](backlog/122.md) |
| 123 | Rolagem virtual e busca na conversa | Mantém conversas longas rápidas e pesquisáveis. | [123](backlog/123.md) |
| 124 | Bash com ! no composer | Roda um comando direto pelo composer, com o resultado visível para o usuário e para o agente. | [124](backlog/124.md) |
| 125 | Menu nas threads | Dá ações às threads de card na barra lateral das Conversas. | [125](backlog/125.md) |

### Etapa 4 · Quadro e projetos

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 126 | Duplicar card | Cria um card novo a partir de outro. | [126](backlog/126.md) |
| 127 | Editar com IA | Reescreve partes do card com IA como sugestão aceitável. | [127](backlog/127.md) |
| 128 | Card e artefato independentes | Remover um card não remove o plano ligado, e vice-versa, salvo se o usuário pedir. | [128](backlog/128.md) |
| 129 | Worktree só quando preciso | Evita criar worktree quando não há concorrência no projeto. | [129](backlog/129.md) |
| 130 | Projeto automático | Escolhe o projeto do pedido sem o usuário precisar trocar. | [130](backlog/130.md) |
| 131 | Diagnóstico do projeto | Entende um projeto novo e propõe melhorias, bugs e pequenas features. | [131](backlog/131.md) |

### Etapa 5 · Orquestração ao vivo

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 134 | Fluxo animado *(baixa prioridade)* | Anima o diagrama de orquestração em tempo real. | [134](backlog/134.md) |
| 135 | Olhos e emoções por estado *(baixa prioridade)* | Faz os retratos reagirem ao estado do agente. | [135](backlog/135.md) |
| 146 | Acessórios no visual do agente *(baixa prioridade)* | Deixa personalizar o retrato do agente com chapéu, óculos, fone e outros acessórios. | [146](backlog/146.md) |

### Etapa 6 · Skills e permissões

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 136 | Skills dentro de Agentes | Mostra as skills reais em vez dos exemplos. | [136](backlog/136.md) |
| 137 | Skills do Vokia | Ensina os agentes a usar o Vokia por skills versionadas, em vez de prompts fixos longos. | [137](backlog/137.md) |
| 138 | Regras globais dos provedores | Aproveita as regras que o usuário já mantém nas CLIs. | [138](backlog/138.md) |
| 139 | Allowlist de comandos configurável | Tira a `BASH_ALLOWLIST` fixa do código. | [139](backlog/139.md) |
| 140 | Modo computador | Permite que agentes trabalhem fora da pasta do projeto quando o usuário autoriza. | [140](backlog/140.md) |

### Etapa 7 · Integrações

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 142 | Discord Rich Presence *(baixa prioridade)* | Mostra no Discord o que o Vokia está fazendo. | [142](backlog/142.md) |
| 143 | Ditado por voz e melhorar prompt | Permite falar o pedido e melhorar o texto antes de enviar. | [143](backlog/143.md) |
| 144 | Navegador do agente | Mostra ao vivo o navegador que o agente usa e permite assumir. | [144](backlog/144.md) |
| 145 | Controle de tela para agentes | Permite que o agente veja e opere a janela do Vokia para reproduzir bugs de interface. | [145](backlog/145.md) |

### Etapa 8 · Controle de engenharia e entrega

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 147 | Verification Gate determinístico pré-revisão | Roda `typecheck`, testes e lint na worktree antes de mover o card para Revisão, devolvendo falhas ao agente. | [147](backlog/147.md) |
| 148 | Fast Path / Quick Run (`Ctrl+K`) | Dispara um agente em worktree isolada e descartável sem passar por triagem/breakdown formal. | [148](backlog/148.md) |
| 149 | Aceleração de worktree (`.env` e caches) | Copia arquivos locais ignorados e compartilha caches de build/dependências entre worktrees. | [149](backlog/149.md) |
| 150 | Preview web e console do dev server por worktree | Sobe dev server na porta da worktree (`4100–4999`) com logs separados e preview integrado no card. | [150](backlog/150.md) |
| 151 | Inbox unificada cross-project | Centraliza decisões, revisões prontas e falhas de todos os projetos em uma fila única por prioridade. | [151](backlog/151.md) |
| 152 | Orçamento e handoff de modelo por card | Mostra custo/tokens acumulados por card, aplica teto configurável e permite escalar modelo no meio do card. | [152](backlog/152.md) |
| 153 | Edição interativa do plano vivo (`TurnPlan`) | Permite editar, reordenar ou remover passos pendentes do plano do agente em tempo real. | [153](backlog/153.md) |

### Etapa 9 · Distribuição e licenciamento

| ID | Nome | O que faz | Documento |
| --- | --- | --- | --- |
| 154 | Distribuição privada e licença para +1 projeto | Mantém código privado com releases/auto-update públicos e exige licença paga a partir do 2º projeto. | [154](backlog/154.md) |

## Pendências

As decisões ainda abertas sobre estes requisitos estão em [PENDENCIAS.md](PENDENCIAS.md).
