# Panel lateral adaptável: plano de implementação

Estado: implementado na branch `feat/side-panel`.

Ajuste pedido na aprovação: o botão do panel mostra as opções do que visualizar, com Files sugerido (quando não há abas a restaurar).

## 1. Objetivo

Um panel à direita que mostra, em abas, qualquer conteúdo de apoio sem tirar o usuário da conversa ou da tela atual: arquivo, artefato, protótipo, diff/review e terminal. Ele substitui o editor dividido e o encaixe inferior do terminal.

### Decisões já tomadas pelo usuário

| Tema | Decisão |
| --- | --- |
| Organização | Abas, uma visível por vez, com "+" |
| Lugares antigos | O panel assume o editor dividido e o encaixe do terminal; as páginas cheias continuam |
| Entrega | Os conteúdos todos juntos |
| Ordem | Em paralelo com a nova navegação, isolado em branch e worktree; encaixe no shell por último |
| Menu flutuante direito | Fica fixo na borda direita da janela e nunca cobre panel, editor ou protótipo |
| Clique em item citado na conversa | Abre no panel; Ctrl+clique ou expandir abre em página cheia |
| Terminal (`>_` e Ctrl+`) | Abre em tela cheia; ir para o panel é ação explícita |

## 2. Layout

```
┌──────────┬──────────────────┬───────────────────────┬──────────┬────┐
│ Sidebar  │ Página           │ Panel (abas)          │ Files    │menu│
│ threads  │ conversa, tasks… │ arquivo · protótipo · │ árvore   │ ▒▒ │
│ canais   │                  │ artefato · diff · >_  │          │ ▒▒ │
└──────────┴──────────────────┴───────────────────────┴──────────┴────┘
```

- **Panel** e **Files** são colunas independentes. Cada uma tem seu botão no topo e pode estar aberta sozinha.
- Clicar num arquivo em Files abre uma aba no panel, à esquerda da árvore. As duas juntas formam o modo "editor com arquivos".
- **Faixa do menu**: a largura do menu recolhido fica sempre reservada pela variável CSS `--edge-dock-w` (0 enquanto a navegação nova não existir). O menu expandido é temporário, então flutua por cima e fecha ao sair, com Escape ou clique fora.

### Larguras

| Coluna | Padrão | Mínimo | Máximo |
| --- | --- | --- | --- |
| Panel | 45% da área útil | 360 px | página com pelo menos 360 px |
| Files | automática pelos nomes (como hoje) | 220 px | 320 px automática, 45vw manual |

Quando falta espaço, nesta ordem: Files passa a flutuar sobre o panel; depois o panel ocupa toda a área da página. Nunca há rolagem horizontal da janela. A largura preferida do usuário não é alterada por esses ajustes. Duplo clique na alça volta ao padrão, e a alça aceita teclado.

## 3. Comportamento

### Botões e atalhos

- **Botão do panel** (ícone de painel à direita, o da imagem): alterna o panel, lembrando abas e aba ativa. Sempre habilitado.
- **Botão Files** (ícone de árvore): alterna a coluna Files. Só fica desabilitado sem pasta de projeto.
- **Menu de visualização**: "Barra lateral" passa a "Panel lateral" e controla o panel, sem ficar desabilitado como hoje. "Aba lateral de arquivos" vira "Arquivos".
- **Atalho**: `Ctrl+Shift+B` alterna o panel, depois de confirmado que não há conflito.
- **Modo foco**: esconde panel e Files, e ao sair restaura o que estava aberto.

### Abas

- Tipos: `file`, `artifact` (inclui protótipo e plano), `diff`, `terminal`.
- Abrir algo já aberto só ativa a aba. Diff e terminal têm uma aba cada; outro alvo de diff atualiza a existente.
- Clique simples abre em prévia (itálico) e é trocado pelo próximo; duplo clique, edição ou fixar mantém. Reaproveita as regras de `openFileTabs.ts`.
- Fechar a última aba fecha o panel. Fechar arquivo com edição não salva pede confirmação.
- Panel aberto sem abas mostra o iniciador: Arquivo, Artefato, Diff, Terminal e os abertos recentemente. O "+" mostra a mesma lista.
- Abas são lembradas por projeto; larguras são globais. Arquivo ou artefato que não existe mais mostra o erro na aba, com opção de fechar.

### Expandir

| Conteúdo | Expandir leva a |
| --- | --- |
| Arquivo | editor em tela cheia (o modo `full` atual) |
| Artefato, protótipo, plano | página Artifacts naquele documento |
| Diff | página Diff & review com o mesmo worktree e refs |
| Terminal | tela cheia de terminais |

O caminho inverso, "Abrir no panel", existe em cada página cheia.

### Terminal

- As sessões têm um só lugar por vez, porque cada processo tem um único tamanho de tela.
- O componente fica montado uma única vez e é movido com `<Teleport>` entre a tela cheia e a aba. Assim não perde histórico nem reinicia o xterm.
- Ctrl+` sempre alterna a tela cheia. Se havia aba de terminal no panel, ao sair as sessões voltam para ela.
- Quem hoje usa o encaixe inferior passa a ter a aba no panel: `dockMode` ganha esse significado, sem migração.
- Trocar de aba ou esconder o panel não encerra processo; fechar a aba também não.

### Protótipo

Continua valendo um canvas ativo por vez. Se o mesmo protótipo estiver na página principal, a aba mostra o aviso atual "aberto na tela principal". Só a aba ativa é montada.

### Diff

- Os componentes já usam consultas do container `page`; o panel declara esse mesmo container, e em largura estreita a lista fica em cima e as linhas embaixo.
- Página e panel têm estados separados. O alvo passa como argumento, em vez de ser consumido de `pendingDiffTarget` por quem montar primeiro.

### Troca de contexto

- Mudar de thread ou worktree não fecha mais as abas. Hoje a troca de raiz fecha todos os arquivos. Cada aba de arquivo guarda sua raiz e mostra de qual worktree é, quando não for a atual.
- Mudar de projeto troca o conjunto de abas. Com edição não salva, pergunta antes.
- Mudar de página mantém o panel aberto.

## 4. Arquitetura

### Arquivos novos (`desktop/src/features/sidePanel/`)

| Arquivo | Papel |
| --- | --- |
| `panelTarget.ts` | União `PanelTarget` e chave estável de cada alvo |
| `useSidePanel.ts` | Store: abas, ativa, aberto; `open`, `close`, `toggle`, `expand` |
| `usePanelTabs.ts` | Prévia, fixar, reordenar e fechar, sobre `openFileTabs.ts` |
| `panelPersistence.ts` | Leitura validada e gravação por projeto |
| `usePanelWidths.ts` | Larguras e regras de falta de espaço |
| `SidePanel.vue` | Coluna, alça e aba ativa |
| `PanelTabBar.vue`, `PanelLauncher.vue` | Abas com "+" e estado vazio |
| `views/` | `FilePanelView`, `ArtifactPanelView`, `DiffPanelView`, `TerminalPanelView`: adaptadores finos |
| `panelViews.ts` | Tabela tipo → componente, ícone, título e ação de expandir |
| `PanelToggleButtons.vue` | Os dois botões da barra superior |
| `useOpenTarget.ts` | Decide panel ou página pelo clique (Ctrl, botão do meio) |

Conteúdo novo no futuro significa um alvo, uma view e uma linha na tabela.

### Arquivos alterados

| Arquivo | Mudança |
| --- | --- |
| `App.vue` | Sai a lógica de divisão do editor (~100 linhas); entram `SidePanel` e a coluna Files |
| `shell/AppTopBar.vue`, `ProjectToolButtons.vue`, `ViewSettingsMenu.vue` | Botões e menu novos |
| `shell/useShellLayout.ts` | `showFilesEdgeTab` sai, com leitura tolerante do valor salvo; modo foco inclui o panel |
| `shell/useNavigation.ts` | `openDiff` com alvo explícito; saída da tela cheia adaptada |
| `shell/AppRail.vue` | Só as chamadas a `toggleOpen` e `setEditorLayout`; o redesenho é do outro agente |
| `workspaceTree/useWorkspaceTree.ts` | Fica com árvore, git e escopo; abas vão para o panel |
| `workspaceTree/store/useActiveFile.ts`, `useOpenFiles.ts`, `useEditorLayout.ts` | Raiz por arquivo; layout reduzido a "tela cheia ou não" |
| `workspaceTree/WorkspaceTreePanel.vue`, `panel/TreePanelHeader.vue` | Coluna Files com título e fechar; sai o modo popup/fixar |
| `workspaceTree/WorkspaceEditorPane.vue`, `editorPane/*` | Sem barra de abas própria no panel |
| `terminal/RealTerminalWorkspace.vue`, `usePtyTerminals.ts`, `ptyApi.ts` | Sai o encaixe inferior; entra o destino panel |
| `diff/DiffPage.vue`, `useDiffPage.ts`, `useDiffScope.ts` | Miolo reutilizável e alvo por argumento; textos fixos em português passam para i18n |
| `team/MarkdownText.vue`, `EntityMessageCard.vue`, `ArtifactLightbox.vue`, `quickRun/useQuickRun.ts` | Links abrem via `useOpenTarget` |
| `ArtifactDocumentView.vue`, `PanelArtifactMenu.vue` | "Abrir no panel" usa a API nova |
| `i18n/locales/pt-BR.json`, `en-US.json` | Textos novos e remoção dos mortos |

A busca global (`paletteTargets.ts`) continua abrindo página cheia, porque ali a intenção é navegar; Ctrl+Enter abre no panel.

### Arquivos removidos

- `WorkspaceTreeEdgeTab.vue`: o botão do topo e o menu flutuante ocupam esse papel e essa borda.
- `WorkspaceFileModal.vue` (536 linhas) e `PainelCompactBar.vue` (102): ninguém os importa hoje.
- `useFilesPanelToggle.ts`, `usePopupDismiss.ts` e o estado `compact`/`pinned`.

### Backend

Nenhuma migração. `dockFraction` deixa de ter uso e sai do contrato (`ptyApi.ts`, `session.rs`, `workspace.rs`, `pty_workspace.rs` e testes); a coluna fica no banco com o valor padrão.

**MCP e CLI:** não expor agora. Abrir uma aba é estado da janela, e o agente já publica links que abrem no panel com um clique. Deixar um agente abrir o panel sozinho interromperia o usuário; se fizer falta, vira uma proposta com permissão própria.

## 5. Contrato com o agente da navegação

**A navegação é dona de:** sidebar esquerda, cabeçalho da página, menu flutuante e abas Threads/Channels.
**O panel é dono de:** tudo em `features/sidePanel/`, coluna Files, editor, terminal e o miolo do diff.

O que a navegação precisa fazer:

1. Manter a ordem `sidebar | página | panel | Files | faixa do menu` na linha principal.
2. Publicar em `--edge-dock-w` a largura do menu **recolhido**, e 0 quando ele não existir.
3. Deixar no cabeçalho um lugar para `PanelToggleButtons`, à esquerda do ícone de olho.
4. Usar `useSidePanel().open(target)` se quiser abrir no panel. No menu, clique abre a página e Ctrl+clique em Diff & review abre no panel.
5. Não criar nada novo sobre `WorkspaceTreeEdgeTab`, `editorLayout: 'split'`, `toggleDock` ou `showFilesEdgeTab`: tudo isso sai.

`App.vue`, `AppTopBar.vue` e `useNavigation.ts` são os pontos de conflito. Eles são tocados só no último commit, depois de trazer a versão do outro agente.

## 6. Etapas

Branch `feat/side-panel` em worktree própria, a partir da `develop`. A entrega é única; os commits são separados para facilitar a revisão.

| # | Commit | Pronto quando |
| --- | --- | --- |
| 1 | `refactor(files): drop unused file views` | Código morto removido, tudo verde |
| 2 | `feat(panel): add side panel store and tabs` | Abas, persistência e larguras testadas |
| 3 | `feat(panel): show files and artifacts` | Arquivo, artefato e protótipo em abas; edição e salvamento funcionam |
| 4 | `feat(panel): host diff and review` | Página e panel abertos juntos sem interferência |
| 5 | `feat(panel): host terminals` | Ir e voltar mantém processo, histórico e tamanho |
| 6 | `feat(chat): open mentioned items in panel` | Clique e Ctrl+clique em todos os pontos listados |
| 7 | `feat(shell): mount side panel` | Encaixe na navegação nova; estados antigos removidos |
| 8 | `test(panel): cover side panel end to end` | Roteiro novo e os afetados passando |

O item 5 começa por um teste curto do risco principal: mover o xterm com WebGL entre dois lugares. Se falhar, o componente fica fixo e apenas sua posição acompanha a aba.

## 7. Validação

**Formas de falha que os testes de lógica cobrem:** prévia substituindo arquivo editado; aba duplicada; aba ativa fechada; dado salvo inválido; abas de um projeto em outro; mesmo caminho em dois worktrees; larguras em janela estreita.

**E2E novo (`desktop/e2e/panel-lateral`)**, com evidências e limpeza padrão:

1. Artefato citado numa conversa abre no panel e a conversa continua na tela.
2. Editar e salvar um arquivo; trocar de thread; a aba permanece e grava no worktree certo.
3. Comando em execução no terminal continua ao ir da tela cheia para o panel e voltar.
4. Diff no panel e na página com alvos diferentes.
5. Panel, Files e menu abertos juntos, sem sobreposição, em 1280, 1024 e 800 px.
6. Reiniciar o app restaura abas por projeto.
7. Sem projeto: o panel abre e o terminal funciona.

**Também:** atualizar `arvore-arquivos`, `barra-topo` e `editor-arquivos`; typecheck, `npm test`, `cargo check --bins` e testes Rust; temas claro e escuro; teclado e foco.

Os 13 roteiros quebrados pelo fim do chat direto ficam fora deste trabalho.

## 8. Riscos

| Risco | Tratamento |
| --- | --- |
| Conflito com a navegação nova | Contrato da seção 5 e encaixe só no commit 7 |
| Perder edição não salva | Confirmação ao fechar aba, trocar de projeto e sair |
| Terminal perder conteúdo ao mover | Teste no início do item 5, com alternativa definida |
| Consumo com muitas abas | Só a aba ativa é montada; o terminal é a exceção |
| Branch `feat/prototype-voice-call` mexe no protótipo | Não altero o canvas, só quem o hospeda |

## 9. Fora do escopo

Dividir o panel em cima e embaixo, soltar o panel em janela própria, arrastar abas para a página e abertura automática por agentes.
