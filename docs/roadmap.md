# Roadmap de Desenvolvimento · Vokia

> **Atualizado em:** 2026-12-10 (`v0.29.2`) · **Mapa visual:** [mapa-roadmap.mmd](diagramas/mapa-roadmap.mmd)  
> Guia compacto de execução ordenado por impacto e dependências. Especificações detalhadas em [BACKLOG.md](BACKLOG.md) e estado atual do produto em [vokia-visao-de-produto.md](vokia-visao-de-produto.md).

---

## Base concluída (`v0.29.2`)

As fases fundacionais (**S1–S13**), o ciclo inicial de correções (`104`–`108`), Explorer de arquivos (`132`), Plano vivo (`133`), Encerramento seguro (`141`) e **Terminal ao vivo na mensagem** (`AgentLiveTerminalCard` + ACP `terminal/*` + Codex `outputDelta`) já estão entregues no código.

---

## Onda 1 · Ciclo de Entrega & Qualidade *(prioridade máxima)*

Fechar o caminho "do pedido ao merge" com segurança determinística sem sair do app:

| Ordem | ID | Item | Dependência |
|---|---|---|---|
| 1 | [040](backlog/040.md) | Notificação nativa do SO para decisões, revisão e CI | — |
| 2 | [149](backlog/149.md) | Aceleração de worktree (sync de `.env` e cache de dependências) | — |
| 3 | [037](backlog/037.md) | Checkpoint Git por turno e desfazer na conversa | — |
| 4 | [147](backlog/147.md) | Verification Gate determinístico pré-revisão (`typecheck`/`test`/`lint`) | — |
| 5 | [038](backlog/038.md) | Diff unificado do card com comentário inline voltando ao agente | 037, 147 |
| 6 | [039](backlog/039.md) | Abrir PR pelo card e vigiar CI devolvendo falhas ao agente | 038 |
| 7 | [044](backlog/044.md) | Estado do Git no card (tamanho do diff, PR, CI) | 039 |

---

## Onda 2 · Agilidade & Controle Multi-Projeto

| ID | Item | Foco |
|---|---|---|
| [148](backlog/148.md) | Fast Path / Quick Run (`Ctrl+K`) | Execução rápida em worktree descartável sem triagem formal |
| [010](backlog/010.md) | Triagem inteligente (agente único × time/auto) | Roteamento proporcional ao escopo com anti-ruído |
| [151](backlog/151.md) | Inbox unificada cross-project ("Precisa de você agora") | Fila global de decisões, revisões e bloqueios |
| [152](backlog/152.md) | Orçamento de custo/tokens e handoff de modelo por card | Teto por card + escalação de modelo no meio do card |
| [153](backlog/153.md) | Edição interativa do plano vivo (`TurnPlan`) | Ajustar passos pendentes em tempo real via steer |
| [074](backlog/074.md) | Atalhos de teclado globais e no quadro | Navegação keyboard-first |

---

## Onda 3 · Robustez, Orquestração & UX do Quadro

| Grupo | IDs |
|---|---|
| **Arquitetura de orquestração** | [050](backlog/050.md) (decisão × efeito) → [041](backlog/041.md) (log de eventos), [043](backlog/043.md) (dependência entre cards), [112](backlog/112.md) (benchmark), [117](backlog/117.md) (loops com limite), [118](backlog/118.md) (personalidade em camadas), [119](backlog/119.md) (decisão com prazo), [120](backlog/120.md) (log/grafo de decisões) |
| **Contexto & Memória** | [102](backlog/102.md) (compactação em camadas), [103](backlog/103.md) (projeções determinísticas) |
| **UX de Tasks & Conversa** | [057](backlog/057.md), [059](backlog/059.md), [061](backlog/061.md), [121](backlog/121.md), [122](backlog/122.md), [123](backlog/123.md), [124](backlog/124.md), [125](backlog/125.md), [126](backlog/126.md), [127](backlog/127.md), [128](backlog/128.md), [129](backlog/129.md), [130](backlog/130.md), [131](backlog/131.md) |
| **Skills & Permissões** | [136](backlog/136.md), [137](backlog/137.md), [138](backlog/138.md), [139](backlog/139.md), [140](backlog/140.md) |

---

## Onda 4 · Produto, Integrações & Baixa Prioridade

- **Produto & Integrações:** [150](backlog/150.md) (Preview web + console do dev server por worktree), [046](backlog/046.md) (comparar agentes), [047](backlog/047.md) (automações/gatilhos), [048](backlog/048.md) (issues GitHub/Linear), [049](backlog/049.md) / [060](backlog/060.md) (WIP limit), [114](backlog/114.md), [116](backlog/116.md), [143](backlog/143.md), [144](backlog/144.md), [145](backlog/145.md), [051](backlog/051.md) (acesso remoto).
- **Baixa prioridade (cosméticos / fora do foco dev):** [034](backlog/034.md) (reações emoji), [134](backlog/134.md) (fluxo animado), [135](backlog/135.md) (olhos e emoções), [142](backlog/142.md) (Discord Rich Presence), `146` (acessórios no retrato).
- **Plano futuro (sem requisito ativo):** Widgets fora do app (barra de tarefas / lateral da tela — antigos `019`/`020`), motor de esteiras/mídia e licenciamento (detalhes em [IDEIAS.md](IDEIAS.md)).
