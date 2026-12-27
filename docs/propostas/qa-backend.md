# QA do backend: achados e plano de melhorias

Estado: fases 0 a 4 implementadas em 2026-12-27. A análise abaixo descreve o código anterior (`cf1b0953`).

**O que ficou diferente do plano**

- D6: a retenção de 90 dias vale só para `orch_events` e `turn_work_steps`. Consumo, execuções e conversas ficam.
- D4: a causa citada estava errada. `i18n::text` só entra em pânico em teste; em produção devolve a chave. O banco passou a se recuperar de qualquer pânico com a conexão tomada.
- B5: o uso parcial de um turno que falha é medido só no Claude; Codex, ACP e OpenCode não o informam.
- Hipóteses que dependem de medição com a CLI real, como `ENABLE_TOOL_SEARCH`, não foram alteradas.

Caminhos partem de `desktop/src-tauri/src/`.

## 1. Como foi avaliado

- Leitura do servidor MCP, relay stdio, dispatcher, permissões, shell, sessões, threads avulsas, adaptadores (Claude, Codex, ACP, Antigravity), fila, watchdog, observador de PR, revisão de memória e conexão com o banco.
- Uso real de tokens, lido em modo somente leitura do banco do app instalado: 66 turnos entre 26 e 27/12.
- Suíte Rust: 1567 passaram, 4 falharam, 4 ignorados (seção 7).

**Certeza de cada achado**

- **Medido**: há dado real ou teste que mostra o problema.
- **Lido**: o caminho no código leva ao problema, mas ele não foi reproduzido. O primeiro passo da correção é um teste que falhe.
- **Hipótese**: plausível, precisa de medição antes de virar trabalho.

## 2. Resumo

A base é sólida: tokens por sessão, `Host` e `Origin` conferidos, `project_id` imposto pelo servidor, WAL, processos encerrados em árvore e quase nenhum `unwrap` em produção. Os problemas se concentram em quatro temas:

1. **Automação sem memória do que já fez**: o observador de PR reage de novo a cada 60 s e a revisão de memória repete depois de falhar.
2. **Prazos que não combinam**: o servidor aceita esperas de até 15 min, mas os clientes desistem entre 1 e 10,5 min.
3. **Regras que só valem num dos caminhos**: rotação de sessão, instruções do projeto e checagem de "já agiu" existem nas conversas de canal ou card, mas faltam nas threads ou nos provedores sem sessão viva.
4. **Comandos do app que escapam do modo de permissão**: agentes gravam arquivos e abrem PR sem passar pelo `PermissionGate`.

| ID | Achado | Tema | Gravidade | Certeza | Esforço |
| --- | --- | --- | --- | --- | --- |
| A1 | Observador de PR repete a reação a cada 60 s | Automação | Crítica | Lido | M |
| A2 | Comandos do app ignoram planejamento e modo manual | Permissões | Crítica | Lido | M |
| A3 | Relay stdio mistura respostas de agentes diferentes | Conexão | Alta | Lido | M |
| A4 | Servidor MCP stdio que cai nunca é reiniciado | Conexão | Alta | Lido | P |
| A5 | Prazos desalinhados cortam comandos e permissões | Conexão | Alta | Lido | M |
| A6 | Permissão cancelada fica pendente para sempre | Permissões | Alta | Lido | P |
| A7 | Retomada que falha repete ações já feitas | Orquestração | Alta | Lido | P |
| B1 | Threads não rotacionam a sessão | Tokens | Alta | Medido | M |
| B2 | Threads não recebem as instruções do projeto | Qualidade | Alta | Lido | P |
| B3 | Instruções do projeto cortadas em 8.000 caracteres | Qualidade | Alta | Medido | M |
| B4 | Revisão de memória repete e não registra uso | Tokens | Média | Lido | P |
| B5 | Consumo dentro do turno sem limite nem visibilidade | Tokens | Média | Medido | M |
| C1 | Corpo MCP de 64 KB menor que o artefato permitido | Tools | Alta | Lido | P |
| C2 | Desvios do protocolo JSON-RPC/MCP | Tools | Média | Lido | P |
| C3 | Prompt do sistema pode estourar o limite do Windows | Conexão | Média | Hipótese | M |
| D1 | Comandos lentos bloqueiam o runtime assíncrono | Desempenho | Média | Lido | M |
| D2 | Leituras na conexão de escrita, sem cache de statements | Desempenho | Média | Medido | M |
| D3 | Backlog inteiro carregado para achar um card | Desempenho | Média | Lido | P |
| D4 | Um pânico pode inutilizar o banco até reiniciar | Robustez | Média | Lido | P |
| D5 | Mudança de esquema exige apagar o banco | Dados | Alta | Lido | M |
| D6 | Tabelas de histórico sem retenção | Dados | Baixa | Lido | P |
| D7 | Falhas sem log persistente | Operação | Média | Lido | P |

Esforço: P é uma mudança localizada; M toca vários módulos ou pede E2E próprio.

## 3. Bugs de comportamento e segurança

### A1. Observador de PR repete a reação a cada 60 s

`orchestrator/pr_watch/transitions.rs`, `watcher.rs`

`handle_pr_transitions` recebe o estado atual, não a mudança. Para cada card fora de Done com PR vinculado:

- **PR fechado sem merge**: abre uma decisão nova por minuto, gravada no banco e com notificação do sistema. `open_decision` não deduplica.
- **CI falhou ou há conflito**: pede correção ao agente a cada minuto, mesmo com a anterior em andamento. As tentativas se esgotam em poucos minutos e depois vem uma decisão nova por minuto.
- As opções "reabrir" e "arquivar" só aparecem no ponto em que são criadas; não encontrei código que aja sobre a resposta.

**Correção**: guardar por card a última reação (estado do PR, SHA do head, conclusão do CI) e agir só quando ela mudar. Não contar tentativa enquanto o agente trabalha no card. Não abrir decisão se já existe uma igual pendente. Tratar as duas opções.

**Validação**: E2E com `gh` falso. Três ciclos no mesmo estado geram uma reação; um commit novo com CI vermelho gera a segunda.

### A2. Comandos do app ignoram planejamento e modo manual

`commands/dispatcher/catalog.rs`, `dispatch.rs`

Comandos `write` executam direto, sem consultar o modo de execução. Os mais sensíveis:

| Comando | O que o agente consegue | Quem alcança |
| --- | --- | --- |
| `write_workspace_file` | Sobrescrever arquivo existente do projeto, inclusive em planejamento | Coordenador |
| `open_card_pr` | `git push` e abertura de PR sem confirmação | Coordenador |
| `prototype_export_zip` | Gravar `.zip` em caminho absoluto fora do projeto, sobrescrevendo o destino | Todos |
| `prototype_import_zip` | Ler `.zip` de qualquer caminho | Todos |

**Correção**:

1. Criar no catálogo uma política para efeitos em arquivo ou fora da máquina, que passe pelo `PermissionGate` como `Write` ou `Bash`. Assim planejamento nega, manual pergunta e auto segue as regras atuais.
2. `open_card_pr` passa a `confirm_by_user`.
3. Limitar os caminhos de protótipo ao projeto e às pastas do app quando o chamador é agente. A interface continua livre.
4. Revisar os demais `write` com um teste que obrigue cada comando a declarar seu efeito.

**Validação**: pelo MCP real, em planejamento os quatro são recusados e nada muda no disco.

### A3. Relay stdio mistura respostas de agentes diferentes

`mcp/stdio_relay/process.rs`

Agentes na mesma pasta dividem um processo por servidor MCP, e a espera é indexada pelo `id` JSON-RPC do cliente. Clientes costumam numerar a partir de 0 ou 1. Com dois agentes ao mesmo tempo, o segundo pedido com o mesmo `id` substitui o primeiro: um recebe "canal fechado" e o outro pode receber a resposta errada. O `initialize` também chega duas vezes ao mesmo processo.

**Correção**: o relay gera um `id` próprio por pedido e devolve o original na resposta. Guardar o resultado do primeiro `initialize` e reutilizá-lo.

**Validação**: dois clientes concorrentes, mesmo `id`, servidor falso que responde fora de ordem.

### A4. Servidor MCP stdio que cai nunca é reiniciado

`mcp/stdio_relay/state.rs` (`stdio_client`)

O processo morto continua no mapa e é devolvido em toda chamada. A ferramenta falha até a última sessão da pasta fechar. Dois problemas próximos:

- `merge_stdio_configs` usa `or_insert`: trocar uma chave ou argumento não vale enquanto houver sessão aberta.
- Uma linha que não seja UTF-8 encerra o leitor, mas o processo segue vivo, e quem espera só sai pelo prazo. O transporte ACP tem a mesma forma de leitura.

**Correção**: marcar o processo como encerrado e recriá-lo na chamada seguinte, com limite de tentativas. Recriar também quando a configuração mudar. Ler bytes por linha e converter com perda, num leitor único para os transportes.

### A5. Prazos desalinhados cortam comandos e permissões

Uma chamada de `shell` pode esperar 300 s pela permissão e rodar por mais 600 s. Quem espera por ela:

| Cliente | Prazo | Onde |
| --- | --- | --- |
| Relay (provedores ACP) | 60 s | `mcp/stdio_relay/config.rs` |
| `vokia-cli` (Antigravity, OpenCode, genérico) | 120 s | `vokia_cli/http.rs` |
| Claude, silêncio entre linhas | 600 s | `claude/command.rs` |
| Claude e Codex, por ferramenta | 630 s | `shell_runner.rs` |

Quando o cliente desiste, o comando é encerrado. Num provedor ACP, um `cargo test` de mais de 60 s não termina, e uma permissão respondida depois de 1 min chega tarde.

**Correção**: um módulo único de prazos, com os dos clientes derivados do servidor (permissão + execução + folga). O relay usa 60 s só para servidores de terceiros, não para a ponte do Vokia. O prazo de silêncio do Claude precisa considerar chamada MCP em andamento.

**Validação**: teste que compara as constantes, e E2E de um comando de 90 s pelo relay.

### A6. Permissão cancelada fica pendente para sempre

`permissions/broker.rs` (`request`)

A limpeza só roda depois da resposta ou do prazo. Se a chamada for cancelada antes (cliente desistiu ou turno parado), a entrada fica no mapa e `PermissionClosed` não é emitido. Efeitos: cartão que não responde, aviso de atenção preso e, em canal ou card, sessão que o coletor de ociosas considera ocupada. A5 torna isso mais frequente.

**Correção**: uma guarda com `Drop` que remove a entrada, emite `PermissionClosed` e atualiza o aviso.

### A7. Retomada que falha repete ações já feitas

`orchestrator/agent_session/step_attempt.rs` (`fresh_attempt`)

Se um turno retomado falha por qualquer motivo que não seja limite ou modelo indisponível, o pedido é reenviado do zero, sem conferir `has_acted()`. Um timeout depois de editar arquivos ou criar cards repete tudo. A sessão viva e as threads já se protegem disso.

**Correção**: reenviar só quando a sessão se perdeu (`is_session_loss`) e nada foi feito.

## 4. Tokens e qualidade do contexto

### Medição

| Dado (66 turnos) | Valor |
| --- | --- |
| Tokens lidos do cache | 39,8 milhões |
| Tokens gravados no cache | 2,0 milhões |
| Tokens de saída | 0,41 milhão |
| Turnos vindos de threads | 63 de 66 |
| Maior turno | 7,3 milhões de tokens de entrada |
| Contexto típico do Ember | 10 a 26 mil |
| Maior contexto de uma thread | 215 mil |

O custo está em reler o contexto a cada chamada de ferramenta, não no texto gerado.

### B1. Threads não rotacionam a sessão

`orchestrator/ephemeral_turn.rs` (`build_call`)

A rotação (30 mensagens, 150 mil tokens ou 75 mil no econômico) só existe em `AgentSession`, usada por canais e cards. Threads sempre retomam a sessão anterior. O app está no modo econômico e há threads com 178, 187 e 215 mil tokens.

Seis turnos retomaram uma sessão que já passava de 75 mil. Eles somam 11,3 milhões de tokens lidos, **28% do total**. A economia será menor que isso, porque o contexto volta a crescer dentro do turno.

**Correção**: guardar por sessão de thread as mensagens e o último `contextTokens`, e aplicar `rotation_due_for_economy`. Ao rotacionar, usar o `opening_prompt` que já existe, enriquecido com as etapas de trabalho, e emitir `ContextCompacted`. Conversa direta com o provedor não deve rotacionar em silêncio, porque ali o usuário controla o `/compact`.

O histórico de abertura leva as 6 últimas mensagens inteiras, sem teto. Definir um orçamento total, como já existe para mensagens de outros agentes.

**Validação**: thread com 80 mil tokens no econômico abre sessão nova e ainda responde sobre uma decisão anterior.

### B2. Threads não recebem as instruções do projeto

`orchestrator/ephemeral_turn.rs` (`prepare`)

O turno usa `project_context_without_tree`, que traz só nome, pasta e descrição. O comentário da função justifica isso para o Ember, que só roteia, mas todos os agentes da thread passam por ali. Como o Claude roda sem fontes de configuração, `CLAUDE.md` e instruções globais não chegam a quem edita código, a menos que o agente os leia por conta própria.

**Correção**: Ember continua enxuto; os demais recebem as instruções da raiz e as globais, como nos cards. Isso aumenta o prompt inicial, mas ele fica em cache. Entregar junto com B1 e B3 e comparar os números.

### B3. Instruções do projeto cortadas em 8.000 caracteres

`orchestrator/project_context.rs` (`ROOT_INSTRUCTIONS_MAX_CHARS`)

O `CLAUDE.md` deste repositório tem 14.164 caracteres. O corte cai no meio de i18n e elimina escopo de canal, frontend, verificação, Git e releases. Os agentes trabalham sem saber que não devem commitar na `main`, por exemplo.

**Correção**: cortar em limite de seção e listar os títulos omitidos com o caminho do arquivo, para o agente ler o que precisar. Avisar na tela do projeto quando houver corte. Reavaliar o teto depois de resolver C3.

**Ação imediata, sem código**: `desktop/CLAUDE.md` repete quase tudo da raiz e já divergiu dela. Manter um só e enxugá-lo.

### B4. Revisão de memória repete e não registra uso

`orchestrator/memory_review/`

- Depois de uma falha, o contador de turnos não zera e não há espera: cada turno seguinte tenta de novo. A verificação de ociosidade também, a cada minuto.
- As etapas de trabalho enviadas são sempre as 80 mais recentes, já revisadas ou não. Depois da primeira revisão, "sem novidade" quase nunca acontece.
- O consumo não é gravado em `usage_records`.

**Correção**: espera crescente após falha, marcador da última etapa revisada e registro com origem `background`. Fazer o mesmo com turnos de thread que falham ou são parados, que hoje também não entram na conta.

### B5. Consumo dentro do turno

Os maiores turnos (7,1, 7,0 e 4,8 milhões) foram os primeiros do agente na thread, então B1 não os alcança. Eles crescem por muitas chamadas em sequência, com teto de 120.

1. Registrar por turno o número de chamadas à API e os bytes devolvidos por ferramenta. Sem isso não dá para saber o que otimizar.
2. Mostrar aviso quando um turno passar de um limite configurável.
3. Com os dados, decidir entre agrupar leituras, reduzir a saída do `shell` (hoje até 24 mil caracteres, 12 mil no econômico) ou delegar exploração a um modelo menor.

### Ajustes menores de tokens

- `attach_schema_context` devolve o schema com indentação; usar JSON compacto.
- O comentário de `mcp/tools/budget.rs` cita 13,1 KB, mas o teto é 11,5 KB. Corrigir.
- `ENABLE_TOOL_SEARCH=false` carrega por inteiro as ferramentas de conectores externos. **Hipótese**: ligar a busca só quando houver conector externo pode compensar. Medir antes.

## 5. Uso de tools e conexão

### C1. Corpo MCP de 64 KB

`mcp/server.rs` (`MAX_BODY_BYTES`)

Um artefato aceita 100 mil caracteres e um recurso de protótipo, 1,5 MB, mas o servidor recusa acima de 64 KB. O agente recebe HTTP 413 sem explicação e tende a repetir a chamada inteira. O relay aceita 4 MB e repassa para o mesmo limite.

**Correção**: subir para 4 MB, igual ao relay (a rota é local e autenticada), e responder o excesso como erro JSON-RPC com o limite e a alternativa. O teste que fixa os 64 KB muda junto.

### C2. Desvios do protocolo

`mcp/protocol.rs`, `mcp/stdio_relay/server.rs`

- Notificação desconhecida, como `notifications/cancelled`, recebe um erro com `id` nulo. Notificação não deve ter resposta.
- Notificação aceita devolve 204; o transporte HTTP do MCP especifica 202.
- Falha da ponte no relay responde com `id` nulo, e o cliente não consegue associá-la ao pedido.
- Mensagens fixas em português ("JSON inválido", "comando desconhecido"), contra a regra de i18n. O contexto das threads em `ephemeral_context.rs` tem o mesmo problema.
- A checagem de domínio do worker aparece duas vezes em `protocol.rs`; basta a de `dispatch_as_agent`.

### C3. Limite da linha de comando no Windows

`claude/command.rs` passa o papel do agente em `--append-system-prompt`. O Windows aceita 32.767 caracteres na linha inteira. No pior caso permitido hoje, a soma já encosta nisso: 8.000 da raiz por arquivo, 16.000 globais, 4.000 do agente, 1.800 da árvore, mais regras e lista de ferramentas. O erro seria uma falha de abertura difícil de entender.

**Correção**: medir o tamanho real e, perto do limite, passar o papel por arquivo, se a versão instalada da CLI aceitar. Confirmar na documentação antes. É pré-requisito para aumentar B3.

### Outros pontos de permissão

Uma regra "sempre" por raiz vale para `rtk *`, `bash *` ou `env *`, e então libera qualquer comando simples que comece por eles. Recusar raízes que são interpretadores ou envoltórios, ou usar o programa real. `permissions/command_risk.rs` já tem a lista de envoltórios.

## 6. Desempenho, dados e operação

### D1. Comandos lentos bloqueiam o runtime

As ferramentas MCP e vários comandos rodam de forma síncrona dentro do handler. `open_card_pr` executa `git push` e `gh` (até 25 s cada) numa thread do tokio. Vários ao mesmo tempo atrasam streaming, prazos e outros agentes.

**Correção**: marcar no catálogo os comandos bloqueantes e rodá-los em `spawn_blocking`. Começar por entrega, git e verificações do projeto.

### D2. Uso do banco

Contagem aproximada por busca no código: 48 funções de leitura usam a conexão de escrita e 13 a de leitura. Há 103 `prepare` e nenhum `prepare_cached`. Leituras disputam o lock com gravações.

**Correção**: mover leituras puras para `read_conn()` e usar `prepare_cached` nas consultas frequentes. Medir com um E2E de vários agentes antes e depois. Não mover leitura que faz parte de uma sequência ler e gravar.

### D3. Backlog inteiro para achar um card

Itens já avaliados na varredura de 25/12, prontos para implementar:

- `active_card` e `active_card_keys` no lugar de `list_backlog` em `turns/exchange.rs`, `routing.rs`, `coordination/delegate.rs`, `graph_prepopulate.rs` e `compact_context.rs`.
- Junção de `list_unread` pelo projeto normalizado.
- Leitura enxuta em `handoff.rs`, com saída idêntica.

Acrescentar o observador de PR, que carrega o backlog de todos os projetos a cada minuto mesmo sem nenhum PR. Uma consulta só pelos vínculos resolve.

### D4. Um pânico pode inutilizar o banco

`db/connection.rs` devolve `Poisoned` para sempre se houver pânico com o lock tomado.

**Correção**: recuperar o lock (a transação aberta é desfeita ao sair de escopo). Em produção, chave ausente devolve a própria chave e registra o erro; nos testes continua falhando. Os laços de fundo (watchdog, coletor, observador de PR) também devem sobreviver a um pânico: hoje param em silêncio.

### D5. Mudança de esquema exige apagar o banco

`db/bootstrap.rs` recusa versões diferentes e orienta apagar o banco. É uma decisão registrada no código, mas o app já tem releases e atualização automática: a próxima mudança de esquema custa ao usuário todo o histórico.

**Proposta**: migrações numeradas em transação, com cópia do banco antes. Depende da sua decisão (seção 9).

### D6 e D7. Retenção e diagnóstico

- `orch_events`, `orchestration_events`, `task_executions` e `usage_records` não têm limpeza por idade. Hoje o banco é pequeno. Agregar por dia o que passar de 90 dias.
- O backend só escreve em `stderr`, que se perde no app instalado, e muitas falhas são descartadas com `let _ =`. Adotar log em arquivo com rotação, sem tokens nem conteúdo de conversa, e registrar ao menos as falhas de gravação e de emissão de evento.

## 7. Testes

As 4 falhas atuais bloqueiam a regra de rodar a suíte antes de concluir:

| Teste | Causa |
| --- | --- |
| `comandos_de_entrega_respondem_pelo_commands_call...` | Espera uma máquina sem `gh`; aqui ele está instalado |
| Três testes de `mcp::firecrawl_tests` | O ambiente de teste não registra `McpState` |

**Correção**: tornar o localizador do `gh` substituível no teste e registrar `McpState` em `tests/mcp_support.rs`.

Lacunas que deixaram os achados passar: relay com dois clientes, cancelamento de permissão, ciclos repetidos do observador de PR e modo planejamento aplicado aos comandos do app.

## 8. Plano de execução

Cada fase termina com a suíte verde e um commit agrupado. Toda correção marcada como "Lido" começa por um teste que falhe.

| Fase | Conteúdo | Pronto quando |
| --- | --- | --- |
| 0. Base confiável | 4 testes quebrados, D7 | Suíte verde com e sem `gh`; falhas aparecem no log |
| 1. Parar danos | A1, A2, A6, A7 | Uma reação por mudança de PR; planejamento não altera nada; nenhuma permissão órfã |
| 2. Conexão e tools | A3, A4, A5, C1, C2 | Dois agentes usam o mesmo servidor; comando de 90 s termina por ACP; artefato de 100 mil caracteres é salvo |
| 3. Tokens e contexto | C3, B1, B2, B3, B4, B5 | Nenhuma thread retoma acima do teto; regras do projeto chegam a quem edita |
| 4. Desempenho e dados | D1, D2, D3, D4, D5, D6 | Medição antes e depois; banco antigo abre após mudança de esquema |

Dentro da fase 3, a medição de B5 vem primeiro para servir de comparação, e C3 antes de aumentar qualquer texto do papel.

**Metas da fase 3**, comparadas com a linha de base da seção 4:

- Nenhum turno de thread retoma sessão acima de 75 mil tokens no econômico ou 150 mil no normal.
- Queda de tokens lidos do cache por turno em threads longas, sem aumento de turnos refeitos.
- Todo consumo registrado, inclusive falhas, paradas e revisão de memória.

## 9. Decisões que dependem de você

1. **D5**: adotar migrações agora ou manter a recriação do banco até uma versão definida? Recomendo adotar antes da próxima mudança de esquema.
2. **A2**: `write_workspace_file` deve perguntar no modo manual ou ficar indisponível para agentes, que já têm as próprias ferramentas de edição? Recomendo tornar indisponível.
3. **B1**: a rotação em threads deve ser automática ou pedir confirmação? Recomendo automática, com o aviso de contexto compactado que já existe.

## 10. Fora desta análise

Frontend, PTY, Whisper, atualizador e pipeline de release não foram revisados. Nenhum E2E de app foi executado, e nenhum provedor real foi chamado.
