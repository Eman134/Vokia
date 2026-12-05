# Backlog · Vokia

Requisitos que **ainda não estão implementados** ou estão parciais. O backlog é temporário: quando um requisito fica pronto, o arquivo sai de `backlog/` e o comportamento passa a ser descrito em [vokia-visao-de-produto.md](vokia-visao-de-produto.md), que é a referência do produto.

Revisado no código em 2026-12-04 (v0.25.7). Os requisitos concluídos até aqui (001 a 009, 011 a 017, 021 a 032, 035, 036, 040, 042, 045, 052 a 056, 058, 062 a 070, 072, 073 e 075 a 101) foram removidos; o histórico deles está no git.

## A · Barra de ação

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 010 | Triagem do pedido no balão | O Ember roteia e a triagem aparece no `#triagem`, mas sem o balão "parece pequeno / parece feature" com confirmação. | [010](backlog/010.md) |

## B · Fora do app

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 018 | Barra fora do app: ícone na bandeja | A bandeja só tem "Abrir Vokia" e "Sair"; falta o painel com estado, decisões e limites. | [018](backlog/018.md) |
| 019 | Barra fora do app: widget na barra de tarefas | Pendente. | [019](backlog/019.md) |
| 020 | Barra fora do app: lateral da tela | Pendente. | [020](backlog/020.md) |

## C · Telas de sistema e conversa

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 033 | Telas de sistema: splash, atualização, vazio e CLI ausente | Splash e atualização prontos; faltam a tela de vazio sem features e a de CLI ausente. | [033](backlog/033.md) |
| 034 | Menção @todos e reações nas mensagens | Pendente (`todos` é só um nome reservado). | [034](backlog/034.md) |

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

## I · Contexto e memória

| ID | Nome | Situação | Documento |
| --- | --- | --- | --- |
| 102 | Compactação dinâmica em camadas e orçamento de tokens | Parcial: pacote de passagem de 32 KB, etapas compactas e `history_read`; faltam resumos em árvore, purga de saídas longas e métrica de economia. | [102](backlog/102.md) |
| 103 | Projeções determinísticas e contratos fail-closed | Parcial: contrato fail-closed no `memory_graph_save` e log de eventos de memória; faltam a projeção purificada e o log de recusas. | [103](backlog/103.md) |

## Pendências

As decisões ainda abertas sobre estes requisitos estão em [PENDENCIAS.md](PENDENCIAS.md).
