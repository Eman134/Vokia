# Estados visuais do Vokia: cobertura e código a adaptar

Proposta ainda não aprovada. Glifos no protótipo "Estados do Vokia — catálogo"; transições em [estados-do-agente.mmd](../diagramas/estados-do-agente.mmd).

## Cobertura: valor no código → estado proposto

"—" marca valor que não vira estado visual próprio.

| Enum (origem) | Valor | Estado |
|---|---|---|
| `AgentState` | `Sending` | Enviando |
| `AgentState` | `Thinking` | Pensando |
| `AgentState` | `Waiting` | Aguardando agentes |
| `AgentState` | `Idle` | Livre |
| `DecisionKind` | `Aprovacao` | Pergunta ou escolha |
| `DecisionKind` | `Escolha` | Pergunta ou escolha |
| `DecisionKind` | `Pergunta` | Pergunta ou escolha |
| `DecisionKind` | `Revisao` | Revisão final |
| `DecisionKind` | `Validacao` | Revisão final |
| `DecisionKind` | `Consentimento` | Ação fora do app |
| `DecisionKind` | `AcaoManual` | Ação fora do app |
| `DecisionKind` | `Plano` | Plano para aprovar |
| `DecisionKind` | `FastPath` | Pergunta ou escolha |
| `PermissionOutcome` | `Allowed` | — (o turno volta à ferramenta) |
| `PermissionOutcome` | `Denied` | Permissão negada |
| `PermissionOutcome` | `Expired` | Permissão expirada |
| `GoalState` | `Atingido` | Objetivo atingido |
| `GoalState` | `Incompleto` | Repetindo ou sem avanço |
| `GoalState` | `SemAvanco` | Repetindo ou sem avanço |
| `GoalState` | `Repetindo` | Repetindo ou sem avanço |
| `WaitingReason` | `Paused` | Pausado |
| `WaitingReason` | `TaskPaused` | Pausado |
| `WaitingReason` | `WorktreeLimit` | Esperando vaga |
| `WaitingReason` | `MaxParallel` | Esperando vaga |
| `TaskPhase` | `Fila` | Task na fila |
| `TaskPhase` | `Executando` | Task executando |
| `TaskPhase` | `Pausando` | Pausando |
| `TaskPhase` | `Pausada` | Pausado |
| `TaskPhase` | `AguardandoVoce` | Task aguardando você |
| `TaskPhase` | `Revisao` | Revisão final |
| `TaskPhase` | `Concluida` | Concluído |
| `TaskPhase` | `Parada` | Parado por você |
| `TaskPhase` | `Falhou` | Turno falhou |
| `TaskOutcome` | `Finished` | Concluído |
| `TaskOutcome` | `Stalled` | Repetindo ou sem avanço |
| `TaskOutcome` | `Failed` | Turno falhou |
| `TaskOutcome` | `Paused` | Pausado |
| `RequestOutcome` | `Started` | Enviando |
| `RequestOutcome` | `Finished` | Concluído |
| `RequestOutcome` | `Failed` | Turno falhou |
| `RequestOutcome` | `Queued` | Na fila |
| `RequestOutcome` | `Paused` | Pausado |
| `RequestOutcome` | `Steered` | Correção entregue |
| `ContinuationStopReason` | `Disabled` | — (configuração) |
| `ContinuationStopReason` | `Cancelled` | Parado por você |
| `ContinuationStopReason` | `UsageLimitPaused` | Limite atingido |
| `ContinuationStopReason` | `PendingHumanDecision` | Pergunta ou escolha |
| `ContinuationStopReason` | `PendingPlanApproval` | Plano para aprovar |
| `ContinuationStopReason` | `BlockedByCardColumn` | — (o card já mostra a coluna) |
| `ContinuationStopReason` | `Stagnated` | Repetindo ou sem avanço |
| `ContinuationStopReason` | `MaxCountReached` | Limite de continuações |
| `ContinuationStopReason` | `NextStepCapReached` | Limite de continuações |
| `ContinuationStopReason` | `FinishCheckCapReached` | Limite de continuações |
| `ContinuationStopReason` | `PlanSaveCapReached` | Limite de continuações |
| `ContinuationStopReason` | `RecoveryCapReached` | Limite de continuações |
| `TurnFailureKind` | `Compaction` | Continuação automática |
| `TurnFailureKind` | `ProviderExit` | Provedor caiu |
| `TurnFailureKind` | `Other` | Turno falhou |
| `OverrideReason` | `UsageLimit` | Modelo reserva |
| `OverrideReason` | `ModelUnavailable` | Modelo indisponível |
| `OverrideReason` | `ManualTemp` | Modelo reserva |
| `ToolCategory` | `read` | Lendo arquivo |
| `ToolCategory` | `edit` | Editando |
| `ToolCategory` | `command` | Executando comando |
| `ToolCategory` | `search` | Buscando no projeto |
| `ToolCategory` | `list` | Listando |
| `ToolCategory` | `web` | Buscando na web |
| `ToolCategory` | `mcp` | Ferramenta MCP |
| `ToolCategory` | `app` | Comando do Vokia |
| `ToolCategory` | `agent` | Subagente |
| `ToolCategory` | `plan` | Planejando |
| `ToolCategory` | `other` | Outra ferramenta |
| `TeamStatus` | `paused` | Pausado |
| `TeamStatus` | `error` | Turno falhou |
| `TeamStatus` | `needs-you` | Pergunta ou escolha |
| `TeamStatus` | `working` | Pensando |
| `TeamStatus` | `done` | Concluído |
| `TeamStatus` | `rest` | Livre |
| `LoginSessionPhase` | `starting` | Aguardando login |
| `LoginSessionPhase` | `awaiting-browser` | Aguardando login |
| `LoginSessionPhase` | `awaiting-device-code` | Aguardando login |
| `LoginSessionPhase` | `awaiting-paste-code` | Aguardando login |
| `LoginSessionPhase` | `completed` | — (volta a conectado) |
| `LoginSessionPhase` | `cancelled` | Falha no login |
| `LoginSessionPhase` | `error` | Falha no login |
| `ProviderRailStatus` | `checking` | Verificando provedor |
| `ProviderRailStatus` | `connected` | — (estado normal) |
| `ProviderRailStatus` | `signed-out` | Sessão expirada |
| `ProviderRailStatus` | `missing` | CLI ausente |
| `ProviderRailStatus` | `limit-reached` | Limite atingido |
| `ProviderRailStatus` | `error` | Erro no provedor |
| `UpdateStatus` | `idle` | — (estado normal) |
| `UpdateStatus` | `available` | Atualização disponível |
| `UpdateStatus` | `downloading` | Baixando atualização |
| `UpdateStatus` | `installing` | Baixando atualização |
| `UpdateStatus` | `ready` | Atualização pronta |
| `UpdateStatus` | `failed` | Atualização falhou |
| `VoiceRecorderState` | `idle` | — (estado normal) |
| `VoiceRecorderState` | `recording` | Gravando voz |
| `VoiceRecorderState` | `transcribing` | Transcrevendo |
| `CiStatus` | `none` | — (sem CI) |
| `CiStatus` | `running` | CI do PR |
| `CiStatus` | `passed` | CI passou |
| `CiStatus` | `failed` | CI falhou |
| `PrState` | `open` | — (o CI representa o PR aberto) |
| `PrState` | `merged` | PR mesclado |
| `PrState` | `closed` | PR fechado |
| `BacklogState` | `vazio` | — (sem atividade) |
| `BacklogState` | `triagem` | Triagem |
| `BacklogState` | `gerando` | Gerando plano |
| `BacklogState` | `proposto` | Plano para aprovar |
| `BacklogState` | `vinculado` | — (plano aceito) |

Fora do escopo por serem dados, não atividade: coluna do card, sprint, evidência de memória, status de arquivo no git, tipo de conversa e de artefato.

## Código a adaptar

Caminhos a partir de `desktop/`. A coluna "Trecho" é o que há na linha hoje.

| Local | Trecho | Mudança |
|---|---|---|
| `src/features/console/AgentThinking.vue:41` | `SENDING_LABEL` | texto fixo vai para o i18n |
| `src/features/console/AgentThinking.vue:42` | `THINKING_LABEL` | texto fixo vai para o i18n |
| `src/features/console/AgentThinking.vue:43` | `STOP_LABEL` | texto fixo vai para o i18n |
| `src/features/team/LiveTurnBody.vue:20` | `THINKING_DOT_CLASSES` | três pontos saem, entra o glifo |
| `src/features/team/LiveTurnBody.vue:148` | `THINKING_DOT_ANIMATIONS` | idem |
| `src/styles/tokens.css:148` | `--animate-dot-1` | trocar pelos keyframes de estado |
| `src/shell/sidebar/SidebarThreadRow.vue:79` | `WORKING_ICON_PATH` | glifo do estado no lugar do arco |
| `src/features/workHub/sidebar/threadStatuses.ts:44` | `WORKING_ICON_PATH` | remover a constante |
| `src/features/team/bar/StatusRing.vue:197` | `animate-spin` | glifo no anel |
| `src/features/team/bar/StatusRing.vue:167` | `waiting` | bolinha por agente vira glifo |
| `src/features/team/agentStateStyle.ts:20` | `sending` | `DOT_CLASSES` passa a usar o resolvedor |
| `src/features/team/agentEmotion.ts:14` | `resolveAgentEmotion` | base do resolvedor de estado visual |
| `src/features/team/status/index.ts:61` | `STATUS_RING` | precedência única com o resolvedor |
| `src/features/team/useActiveTurns.ts:60` | `agentResponding` | separar Pensando de Respondendo |
| `src/features/workHub/ephemeral/EphemeralPendingBlock.vue:15` | `animate-pulse` | glifo |
| `src/features/workHub/ephemeral/EphemeralPendingBlock.vue:74` | `agentResponding` | rótulo pelo resolvedor |
| `src/features/team/conversation/PendingActivityList.vue:7` | `STATUS_DOT_CLASSES` | glifo |
| `src/features/team/conversation/ConversationHeader.vue:44` | `animate-pulse` | glifo |
| `src/features/team/conversation/ConversationBanners.vue:37` | `animate-pulse` | glifo |
| `src/features/team/conversation/ThreadInstancesBar.vue:40` | `WORKING_STATES` | glifo por participante |
| `src/features/team/bar/ConversationTools.vue:89` | `animate-pulse` | glifo |
| `src/features/team/bar/ThreadStepsBar.vue:40` | `animate-pulse` | glifo da etapa atual |
| `src/features/team/bar/BtwWindow.vue:54` | `animate-pulse` | glifo |
| `src/features/backlog/TaskBtwDialog.vue:112` | `animate-pulse` | glifo |
| `src/features/backlog/taskModal/TaskModalFooter.vue:22` | `PULSE_DOT_CLASSES` | glifo |
| `src/features/team/taskCard/taskRunView.ts:59` | `executando` | glifo por `TaskPhase` |
| `src/features/team/StepGlyph.vue:25` | `animate-pulse` | alinhar ao glifo de execução |
| `src/features/orchestration/BatchProgressList.vue:87` | `animate-pulse` | glifo da atividade do agente |
| `src/features/decisions/DecisionCard.vue:242` | `animate-pulse` | glifo |
| `src/features/team/AgentSubprocessTreeCard.vue:26` | `animate-pulse` | glifo de subagente |
| `src/features/console/AgentLiveTerminalCard.vue:127` | `animate-pulse` | glifo de comando |
| `src/features/agents/AgentPicker.vue:259` | `animate-pulse` | glifo de presença |
| `src/features/providers/modelPicker/modelPickerStyle.ts:6` | `checking` | glifo de verificação |
| `src/features/transcription/MicrophoneButton.vue:82` | `animate-pulse` | glifo de gravação |
| `src/features/transcription/MicrophoneButton.vue:88` | `animate-spin` | glifo de transcrição |
| `src/features/team/bar/voiceCall/VoiceCallIsland.vue:85` | `call.muted` | glifo de chamada |
| `src/features/diff/page/GitSyncStatus.vue:29` | `animate-pulse` | glifo de sincronização |
| `e2e/estado.cdp.mjs:244` | `animate-spin` | o seletor quebra ao trocar o arco |

Mantidos como carregamento genérico: `UiSkeleton`, `UiCombobox`, botões de atualizar, árvore de arquivos, destaque do protótipo, `PingDot` e o mascote.

Arquivos novos sugeridos: `src/ui/UiStateGlyph.vue` (desenho) e um resolvedor em `src/features/team/` (precedência), mais os textos em `src/i18n/locales/pt-BR/` e `en-US/`.

## O que depende do backend

| Estado | Falta |
|---|---|
| Abrindo sessão | evento enquanto o processo do provedor sobe |
| Compactando contexto | evento de início (`context-compacted` só chega depois) |
| Advisor revisando | evento durante a revisão |
| Esperando vaga | `WaitingReason` só aparece em `queue_metrics`; falta evento |
| Limite de continuações | o motivo da parada não chega à interface |
| Rodando testes e Operação git | classificar o comando |

Evento novo entra em `src-tauri/src/events.rs` e em `src/features/team/eventTypes/`, na mesma mudança. A troca visual não cria comando, então não há nada novo para MCP ou CLI.
