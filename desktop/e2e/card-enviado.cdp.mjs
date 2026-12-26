// E2E do card de execução enviado pelo agente. Uso (via card-enviado-rodar.sh): node e2e/card-enviado.cdp.mjs
// App Tauri real e banco novo; só o estado "pensando" do agente é injetado pelo canal de eventos do app.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const QUIET_MS = 800
const ITEM = 'T-1'
const EMPTY_ITEM = 'T-2'
const TITLE = 'Mensagens da loja'
const CRITERIA = ['Textos de pedido, envio e entrega revisados', 'Mensagem de erro do carrinho diz o que fazer']
const CARDS_JS = `[...document.querySelectorAll('[data-testid=task-run-card]')]`
const LAST_CARD_JS = `${CARDS_JS}.at(-1)`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-card-enviado.md',
  title: 'Card de execução enviado como mensagem do agente',
  scriptName: 'card-enviado.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/card-enviado-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}

const inLast = (id) => `${LAST_CARD_JS}?.querySelector('[data-testid=${id}]')`
const cards = () =>
  evaluate(`${CARDS_JS}.map((card) => ({
    phase: card.dataset.phase,
    frozen: card.dataset.frozen === 'true',
    done: card.querySelectorAll('[data-done=true]').length,
    controls: card.querySelectorAll('[data-testid=task-run-pause],[data-testid=task-run-stop]').length,
    sentence: card.closest('[data-testid=task-run-message]')?.querySelector('[data-testid=task-run-sentence]')?.textContent,
  }))`)
const cardsBecome = (count, phase) =>
  waitUntil(async () => {
    const list = await cards()
    return list.length === count && list.at(-1).phase === phase ? list : null
  }, TIMEOUT_MS)
const showScreen = (screen) => evaluate(`${STORE('feed')}.showScreen(${JSON.stringify(screen)})`)
const theme = (name) => evaluate(`document.documentElement.dataset.theme = '${name}'`)

const item = (done, column) => ({
  id: ITEM, title: TITLE, type: 'task', state: 'vinculado', tags: [], who: 'ember', by: 'E2E',
  questions: [], micro: [], activity: [], links: [], column,
  criteria: CRITERIA.map((text, index) => ({ id: `c${index + 1}`, text, done: index < done })),
})

const emptyItem = (column) => ({ ...item(0, column), id: EMPTY_ITEM, title: 'Pedido sem etapas', criteria: [] })

// Depois de recarregar, a restauração do app ainda pode voltar para o início: reabre até a thread se manter.
const reopenThread = (itemId) =>
  waitUntil(async () => {
    await run.openConversation()
    await showScreen({ kind: 'thread', itemId })
    await sleep(QUIET_MS)
    return evaluate(`${STORE('navigation')}.workView.kind === 'conversation' && ${STORE('feed')}.screen.kind === 'thread'`)
  }, TIMEOUT_MS)

async function scenario(projectId) {
  const save = (done, column) => must('save_backlog_item', { projectId, item: item(done, column) })
  await save(0, 'Ready')
  await evaluate(`${STORE('backlog')}.load(${projectId})`)
  await showScreen({ kind: 'thread', itemId: ITEM })

  await must('move_backlog_item', { projectId, id: ITEM, column: 'In progress' })
  let list = await cardsBecome(1, 'executando')
  check('começar a task envia o primeiro card como mensagem do agente', list?.[0].sentence === 'Comecei. Vou te mandando o andamento por aqui.' && !list[0].frozen, await cards())
  check('o card atual tem Pausar e Parar', list?.[0].controls === 2, list)

  await invoke('plugin:event|emit', { event: 'vokia://event', payload: { type: 'agent-state', projectId, agent: 'ember', state: 'thinking', itemId: ITEM, since: Date.now() } })
  const label = await waitUntil(() => evaluate(`Boolean(document.querySelector('[data-testid=agent-thinking-label]'))`), TIMEOUT_MS)
  check('o estado do agente aparece fora do card', label && (await evaluate(`!document.querySelector('[data-testid=agent-thinking-label]').closest('[data-testid=task-run-card]')`)))
  check('o bloco do agente não repete o Parar do card', await evaluate(`!document.querySelector('[data-testid=agent-thinking-stop]')`))
  await screenshot('01-primeiro-card-escuro')

  await save(1, 'In progress')
  list = await cardsBecome(2, 'executando')
  check('critério pronto congela o card antigo e envia outro', list?.[0].frozen && list[0].done === 0 && list[0].controls === 0 && !list[1].frozen && list[1].done === 1, await cards())
  check('a mensagem nova diz o que mudou', list?.[1].sentence === `Critério pronto: ${CRITERIA[0]}`, list)
  await screenshot('02-congelado-e-atual-escuro')
  await theme('light')
  await screenshot('03-congelado-e-atual-claro')
  await theme('dark')

  await save(1, 'In progress')
  await sleep(QUIET_MS)
  check('gravar sem mudança não envia outro card', (await cards()).length === 2, await cards())

  await invoke('plugin:event|emit', { event: 'vokia://event', payload: { type: 'agent-state', projectId, agent: 'ember', state: 'idle', itemId: ITEM } })
  await clickElement(inLast('task-run-pause'))
  list = await cardsBecome(3, 'pausada')
  check('pausar pelo card envia o card pausado', Boolean(list), await cards())
  await clickElement(inLast('task-run-pause'))
  list = await cardsBecome(4, 'executando')
  check('retomar envia outro card em andamento', list?.[3].sentence === 'Retomei de onde parei.', await cards())

  await viewport(900, 520)
  await evaluate(`${CARDS_JS}[0].scrollIntoView({ block: 'start' })`)
  const mini = await waitUntil(() => evaluate(`Boolean(document.querySelector('[data-testid=task-run-mini]'))`), TIMEOUT_MS)
  check('longe do card atual aparece o atalho no topo', mini)
  await screenshot('04-atalho-janela-pequena')
  // O aviso de atualização de provedores chega a qualquer momento e, na janela pequena, cobre o botão.
  await dismissCornerOverlays(evaluate)
  await clickElement(`${CARDS_JS}[0].querySelector('[data-testid=task-run-show-current]')`)
  const visible = await waitUntil(
    () => evaluate(`(() => { const r = ${LAST_CARD_JS}.getBoundingClientRect(); return ${LAST_CARD_JS}.dataset.frozen === 'false' && r.top >= 0 && r.bottom <= innerHeight })()`),
    TIMEOUT_MS,
  )
  check('"Ver atual" leva ao último card', visible)
  await viewport(1280, 860)

  await save(2, 'In progress')
  await cardsBecome(5, 'executando')
  await must('move_backlog_item', { projectId, id: ITEM, column: 'In review' })
  list = await cardsBecome(6, 'revisao')
  check('em revisão o card oferece revisar e não tem Pausar nem Parar', list?.[5].controls === 0 && (await evaluate(`Boolean(${inLast('task-run-review')})`)), await cards())
  await screenshot('05-revisao')

  await must('move_backlog_item', { projectId, id: ITEM, column: 'Done' })
  list = await cardsBecome(7, 'concluida')
  check('concluir envia o card final e só ele fica sem congelar', list?.filter((card) => !card.frozen).length === 1, await cards())
  await screenshot('06-concluida')

  for (const [name, screen] of [['#geral', { kind: 'channel', channel: 'geral' }], ['todos', { kind: 'all' }]]) {
    await showScreen(screen)
    await sleep(QUIET_MS)
    check(`o card não vaza para ${name}`, (await cards()).length === 0, await cards())
  }

  await showScreen({ kind: 'thread', itemId: EMPTY_ITEM })
  await must('save_backlog_item', { projectId, item: emptyItem('Ready') })
  await evaluate(`${STORE('backlog')}.load(${projectId})`)
  await must('move_backlog_item', { projectId, id: EMPTY_ITEM, column: 'In progress' })
  const announced = await waitUntil(() => evaluate(`Boolean(document.querySelector('[data-testid=task-run-sentence]'))`), TIMEOUT_MS)
  await sleep(QUIET_MS)
  check('card sem critérios, etapas nem turnos envia só a mensagem', announced && (await cards()).length === 0, await cards())
  await screenshot('07-sem-conteudo')
  await showScreen({ kind: 'thread', itemId: ITEM })

  const before = list
  await evaluate('location.reload()')
  await waitUntil(() => evaluate(`Boolean(document.querySelector('#app')?.__vue_app__)`).catch(() => false), TIMEOUT_MS)
  await waitUntil(() => evaluate(`Boolean(${STORE('projects')}.selected)`).catch(() => false), TIMEOUT_MS)
  await reopenThread(ITEM)
  const after = await cardsBecome(7, 'concluida')
  check('depois de recarregar, os cards congelados voltam iguais', JSON.stringify(after) === JSON.stringify(before), { before, after: await cards() })
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await theme('dark')
  await scenario(project.id)
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)
