# Vokia — diretrizes de desenvolvimento

Caminhos abaixo partem da raiz do repositório (`desktop/...`).

## Regra de ouro: toda funcionalidade nova avalia MCP e CLI

Ao criar uma funcionalidade, comando Tauri ou entidade, decida se ela pode ser acionada por agentes e por automação. Na dúvida, exponha. A exceção é o que depende de janela nativa bloqueante (`UiOnly`).

Ao criar um comando em `desktop/src-tauri/src/commands/*.rs`:

1. Escreva a lógica em `<nome>_exec(app: &AppHandle, args: <Nome>Args) -> Result<_, String>`, sem depender do runtime Tauri além do `AppHandle`. O `#[tauri::command]` só delega ao `_exec`.
2. Declare os argumentos com `#[derive(Deserialize)]` e `#[serde(rename_all = "camelCase")]`.
3. Registre o comando em `commands/dispatcher/`, nos dois lugares:
   - `COMMANDS` em `catalog.rs`: `read(...)` ou `write(...)` (executam direto; `write` só para dados do próprio app), `guarded_write(...)` (grava arquivo ou programa executável: bloqueado no planejamento, confirma no manual), `confirm_by_user(...)` (ações destrutivas ou que saem da máquina, com cartão de decisão para agentes), ou `ui_only(...)` (diálogo nativo bloqueante ou ação que só a tela deve fazer);
   - rota em `routes/<domínio>.rs`: o braço `"nome" => json_result(modulo::nome_exec(app, parse_args(arguments)?))`.
   - Argumento que recebe caminho de arquivo entra em `FILE_ARGUMENTS` (`guard.rs`), para pedir confirmação fora do projeto. Execução síncrona demorada (git, `gh`, varredura) entra em `BLOCKING_COMMANDS` (`catalog.rs`).
   - Cada entrada declara o escopo junto (`commands/dispatcher/scope.rs`): `Project` para quem recebe `projectId` (o `bound_project_id` do agente é imposto), `OwnedById(Owner::...)` para quem recebe só o id de um registro (o projeto do dono é conferido) e `Global` para o resto.
4. Escreva a descrição em `COMMANDS` com os parâmetros esperados e o que o comando devolve. O `inputSchema` publicado hoje é genérico (`{"type":"object"}`), então a descrição é o que o agente lê para saber chamar.
5. Depois do registro o comando fica disponível sem código extra:
   - MCP: `commands/list` e `commands/call`, com `tools/call` como fallback pelo prefixo `app:`;
   - CLI: `vokia-cli cmd <nome>` e `vokia-cli commands` para listar.

Comandos `UiOnly` respondem com erro explícito via MCP/CLI. Não os registre como `read`/`write` só para "completar" a lista.

## Contratos de comandos, schemas, MCP e CLI sempre em sincronia

Ao adicionar, remover ou editar um comando, uma tool MCP ou um campo de argumento, atualize **todas** as superfícies na mesma mudança. Se você mexer perto de uma delas e achar alguma divergente, corrija também.

- **Struct de argumentos x schema publicado**: o `json!` da tool em `src-tauri/src/mcp/tools/definitions.rs` (propriedades e `required`) tem de casar com a struct `*Args` que o `parse` desserializa. Atenção ao `rename_all = "camelCase"` em structs reaproveitadas (`#[serde(flatten)]` de tipos `db::*`): se o schema MCP publica `snake_case`, adicione `alias`, porque o campo seria ignorado sem erro (foi o que aconteceu com `public_id` em `save_item_plan`).
- **Descrições**: a descrição da tool, ou a de `COMMANDS` no dispatcher, cita os parâmetros e o retorno atuais. Parâmetro removido sai da descrição.
- **CLI**: flags e ajuda de `vokia-cli` (`src-tauri/src/vokia_cli/`) acompanham o contrato da tool/comando equivalente (ex.: `delegate`).
- **Renomear ou remover campo**: sessões retomadas dos agentes ainda trazem chamadas antigas no histórico. Prefira `#[serde(alias = "<antigo>")]` para o nome antigo em vez de quebrar a chamada, mas sem contornar a validação do formato novo.
- **Identificadores de agente**: ferramentas que recebem um agente resolvem por nome ou por id interno via `Team::named`. Não crie resolução paralela.
- **Erros de argumento**: `parse` devolve o detalhe do serde (campo ausente, tipo errado) para o agente corrigir sozinho. Não troque por mensagem genérica.

### Validação obrigatória

- Toda mudança de contrato vem com teste E2E que chama a tool pelo servidor MCP real (`world.call(...)` em `src-tauri/tests/mcp_*_tests.rs`) com os argumentos exatamente como o schema publica, incluindo nomes legados aceitos por `alias`. Para comandos do dispatcher, faça o mesmo por `commands/call` e, quando houver, por `vokia-cli`.
- Rode `cargo test --quiet -- --skip live_session` antes de concluir. Falha em teste de schema ou de `tools/list` é bloqueante.

## Arquitetura e responsabilidades

- `src-tauri/src/main.rs`: ponto de entrada mínimo (hoje ~27 linhas, só declara módulos e chama `app::run()`). Não ponha comandos nem setup inline.
- `src-tauri/src/app/mod.rs`: builder e handlers do Tauri. `app/bootstrap.rs`: setup e registries.
- `src-tauri/src/commands/*.rs`: lógica nas funções `_exec`; `commands/dispatcher/catalog.rs` é o catálogo único de exposição.
- `src-tauri/src/mcp/`: mantenha `tools/list` enxuto. Os agentes da orquestração pagam esses tokens a cada sessão. Funcionalidade que não precise estar sempre à vista entra por `commands/list` e `commands/call`, não como tool nova. O payload tem teto em bytes (`TOOLS_LIST_COORDINATOR_MAX_BYTES`/`TOOLS_LIST_WORKER_MAX_BYTES` em `mcp/tools/budget.rs`), guardado por `tools_list_permanece_enxuto_dentro_do_orcamento_em_bytes_e_alerta_em_inflacao`: descrições de tool (sobretudo `delegate`) ficam curtas e campos de texto livre do `delegate` mantêm `maxLength`.
- `src-tauri/src/vokia_cli/` (`vokia-cli`): CLI oficial para automação, testes e agentes locais.

## Tamanho de arquivo e modularização

- **Arquivos pequenos e coesos**: até ~400 linhas de código de produção por arquivo (Rust, TS e Vue); acima de 600 é dívida. Antes de acrescentar código a um arquivo que já passou do alvo, extraia para um módulo próprio a responsabilidade que você está mexendo, na mesma mudança ou num commit `refactor` logo antes. Nunca crie arquivo novo já acima do alvo.
- **Uma responsabilidade por módulo**: divida por etapa ou conceito, não por tipo de item. Referência: `src-tauri/src/orchestrator/flow/` (`intake`, `dispatch`, `waiting`, `job_queue`, `runner`, `exchange`, `parallel`, `decisions`, `stop`...). O `mod.rs` é fachada: declara submódulos e reexporta o que o resto usa, sem lógica.
- **Funções curtas**: até ~60 linhas. Laço ou `match` que cresce vira função ou método com nome. Mais de ~6 parâmetros, ou o mesmo grupo de parâmetros repetido, vira struct de argumentos (ex.: `ExchangeRequest`).
- **Orientação a objetos onde estado e comportamento andam juntos**:
  - comportamento que só lê ou escreve um tipo vai para o `impl` dele (GRASP Information Expert; ex.: `FlowQueue::active_running_count`, `FlowQueue::active_items`);
  - construção com valores padrão fica em construtor (Creator; ex.: `QueuedJob::new`, `DeferredSettlement::failed`);
  - varredura com vários acumuladores vira objeto com um método por etapa (ex.: `CardSweep`, `WaiterSweep`);
  - ramificação por tipo vira `enum` classificador mais `match` (ex.: `DecisionRoute`), não uma cadeia de `if` com `return`.
- **Padrões GoF/GRASP só contra duplicação ou acoplamento reais.** Não crie trait ou abstração com uma única implementação "para o futuro".
- **Testes** ficam fora do limite, mas importam explicitamente o que usam. Não dependa de `use super::*` herdar os `use` do módulo testado.
- **Frontend**: componente Vue acima de ~400 linhas se divide em subcomponentes e composables (`useX.ts`); a lógica sai do `<script setup>` para módulos `.ts`.

## Internacionalização (i18n)

- **Sempre use i18n para todos os textos no idioma configurado pelo usuário (`pt-BR` e `en-US`) — nunca deixe strings hardcoded em um único idioma**, seja na interface ou no backend: inclui textos de UI, mensagens de erro/status, decisões/consentimentos, **prompts** do sistema e orquestração (`src-tauri/src/orchestrator/prompts.rs`), descrições/parâmetros/respostas de comandos e tools MCP (`src-tauri/locales/*/dispatcher.json`, `src-tauri/src/mcp/tools/`) e saídas de `vokia-cli`.
- **Frontend (`src/`)**: use `useI18n()` / `i18n.global.t()` com chaves nos arquivos por domínio de `src/i18n/locales/pt-BR/` e `en-US/`.
- **Backend (`src-tauri/`)**: use `crate::i18n` (`locale_from_app` / `locale_from_db` com `i18n::text`, `i18n::format` e `i18n::command_field`) e armazene os textos localizados em arquivos externos por idioma por domínio em `src-tauri/locales/pt-BR/` e `src-tauri/locales/en-US/` — não deixe textos localizados hardcoded no código Rust. Em `mcp/tools/`, respeite o teto em bytes de `tools/list` emitindo apenas o idioma ativo; ao localizar erros do dispatcher, mantenha `CommandError::classify_message` (`src-tauri/src/commands/error.rs`) compatível com ambos os idiomas.

## Mensagens respeitam o escopo do canal

- Tudo que aparece na conversa (decisão, consentimento, permissão, cartão de execução, sugestão, nota do sistema) é uma mensagem e segue a mesma regra de qualquer outra: aparece só na tela em que foi enviada (canal ou thread do card), e na visão `all`. Não existe chat direto com agente nem tela por cópia: toda mensagem tem `channelId` ou `itemId`.
- Nenhum tipo de item tem exceção que o faça aparecer em todos os canais. Ao criar ou alterar um item da linha do tempo, ele carrega `channelId`/`itemId` de origem e passa por `decisionMatchesScreen` (`src/features/team/conversation/useScreenInbox.ts`) ou pelo filtro equivalente da tela.
- Sem origem conhecida, o item pertence ao #geral (`anchored_channel` no backend); nunca a todos os canais. **Exceção intencional:** sugestões de memória sem `sourceCardId` são do projeto inteiro e aparecem em qualquer canal e na visão `all` (`suggestionFits` em `useScreenInbox.ts`).
- Toda implementação nova de mensagem valida no navegador, em pelo menos dois canais, que ela não vaza para o canal errado.

## Frontend (Vue 3 + Vite + Tailwind v4)

- **Design System (`docs/design-system.html`)**: consulte `docs/design-system.html` antes de criar ou alterar qualquer componente, cor, tipografia, ícone de marca/mascote ou padrão visual. Reaproveite os primitivos de `desktop/src/ui/` e a gramática hand-drawn documentados ali; sempre que adicionar ou alterar tokens (`src/styles/tokens.css`), animações, marca/mascote ou componentes de `src/ui/`, mantenha `docs/design-system.html` sincronizado na mesma mudança.
- Use os tokens de `src/styles/tokens.css` (`text-ink`, `text-muted`, `bg-surface`, `border-line`, `accent`, `ok`...). Eles usam `light-dark()` e já servem os temas claro e escuro. Não escreva cores fixas.
- Botão habilitado: `cursor-pointer`. Desabilitado: `disabled:cursor-not-allowed`.
- Modal e popover: `Escape` fecha, clique fora fecha e o foco é tratado (`focus-within`, devolver o foco a quem abriu). Referências: o popup de limpar conversa em `features/team/conversation/ClearConversationButton.vue` (via `ui/usePopoverMenu.ts`) e o diálogo de canal em `features/channels/ChannelDialog.vue`.
- Constantes nomeadas para classes repetidas e textos, como nos componentes existentes.
- Sem teste de componente para detalhes visuais; valide no navegador.

## Verificação

- **Antes de iniciar qualquer teste, verifique portas e instâncias do Vokia em execução**, para evitar conflitos:
  - Processos: `tasklist | grep -i vokia` (inclui binários de teste `vokia-<hash>.exe`) e, para saber de onde cada um veio, `Get-CimInstance Win32_Process -Filter "Name LIKE 'vokia%'" | Select-Object ProcessId, ExecutablePath`.
  - Portas: `netstat -ano | grep LISTENING | grep -E ":(1420|<VITE_PORT>|<CDP_PORT>) "`, com as portas declaradas no `*-rodar.sh` do roteiro (1420 é o Vite do dev; a suíte usa 1699 no Vite).
  - Porta ocupada, ou outro teste com o mesmo identificador ou o mesmo alvo do cargo: espere terminar ou use portas e identificador livres. Um Vokia do usuário aberto não impede E2E isolado.
  - Nunca encerre processo que você não iniciou, muito menos por nome (`taskkill /IM vokia.exe`): pode ser o app em uso pelo usuário. Se ele bloquear o teste, pergunte antes.
- Rust: `cd desktop/src-tauri && cargo check --bins` e `cargo test --quiet -- --skip live_session`.
- Frontend: `cd desktop && npm run typecheck`.
- E2E de app (`desktop/e2e/*-rodar.sh`): todo driver que sobe o app inclui `e2e/limpeza-comum.sh`, chama `e2e_isolar "$IDENTIFIER"` antes do build e registra `e2e_limpar` no `trap EXIT` depois da checagem de portas. Ao terminar ficam só as evidências (`evidencias-*`): o alvo isolado do cargo sai por `cargo clean`, e saem também os shims compilados e os dados do identificador `com.vokia.desktop.e2e*` em `%APPDATA%`/`%LOCALAPPDATA%`. Nunca rode `cargo clean` no `src-tauri/target` compartilhado. Use `E2E_KEEP_ARTIFACTS=1` só para inspecionar dados ou reaproveitar o build.

## Git

- **Branch de desenvolvimento**: trabalhe sempre na branch `develop` (nunca faça commits diretos na `main`). Para levar mudanças para a `main`, abra um **Pull Request (PR)** de `develop` para `main`.
- Conventional commits objetivos: `<tipo>(<escopo>): <assunto>` (até 50 caracteres, imperativo).
- Sem trailers como `Co-Authored-By`.
- Commits agrupados: junte num mesmo commit as mudanças de uma mesma entrega (código, testes, i18n e docs), em vez de fragmentar em vários commits pequenos.

## Releases e CI/CD

- **Sempre pergunte ao usuário antes de criar uma nova release**; nunca crie tag ou dispare release sem confirmação explícita.
- Para gerar uma release:
  1. Atualize a versão em `desktop/package.json`, `desktop/package-lock.json` e `desktop/src-tauri/Cargo.toml`, e sincronize `desktop/src-tauri/Cargo.lock` (`cargo check --manifest-path desktop/src-tauri/Cargo.toml`). Confira também que a versão exibida dentro do programa em **Configurações › Atualizações** (`desktop/src/features/settings/row/AppVersionControl.vue`, que lê `getVersion()` em `features/updater/updaterApi.ts` com fallback em `desktop/package.json`) está atualizada e use `rg "<versão anterior>"` para garantir que nenhum outro lugar a repete fixa.
  2. Faça o commit das alterações e crie uma **tag anotada** (`git tag -a v<versão> -m "..."`) contendo as release notes na mensagem (o workflow `.github/workflows/release.yml` valida que a tag é anotada e igual à versão de `desktop/package.json`).
     - **Releases de patch (`0.xx.1..N`, alterando apenas o patch final)**: copie integralmente as release notes da versão base `0.xx.0` e apenas acrescente as correções feitas em todos os patches acumulados desde a `0.xx.0` até a versão atual (ex.: `git tag -l --format='%(contents)' v0.xx.0`).
  3. Envie o commit e a tag (`git push origin main v<versão>`) e acompanhe o workflow (`gh run watch <run-id> --exit-status`).
  4. Como o workflow cria a release como rascunho (`releaseDraft: true`), publique e marque como `latest` ao final: `gh release edit v<versão> --draft=false --latest`.
