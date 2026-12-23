// E2E das Etapas PB-1 (chip e ação do card) e PB-7 (balão "Mandado para o agente"). Uso (via paridade-kanban-rodar.sh):
//   node e2e/paridade-kanban.cdp.mjs <pre|run|post|report> <fase>
// Fases: PB-1, PB-1-reabre, PB-7, PB-7-offline, PB-7-semprojeto. App Tauri real, CLI falso em e2e/fake-claude.
// Itens e planos semeados por invoke('save_backlog_item') e invoke('save_item_plan') em projetos descartáveis.
// Cada check leva o estado observado no nome, para o relatório mostrar a evidência também quando passa.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { APP_MOUNTED_JS, STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-paridade-kanban'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-paridade'
const FIXTURE_FILE = join(OUT_DIR, 'fixture.json')
const POLL_MS = 250
const SETTLE_MS = 400
const WAIT_MS = 15000
const LONG_WAIT_MS = 60000
const PROJECT_SYMBOL = 'folder'
const PROJECT_A = 'Paridade A'
const PROJECT_B = 'Paridade B'
const BROKEN_ID = 'ERR-1'
const BROKEN_JSON = '{não é json'
const PLAN = { id: 'PLAN-A', name: 'Plano A', meta: 'proposta aceita' }
const CTRL_MODIFIER = 2
const COLUMN_NAMES = ['Backlog', 'Ready', 'In progress', 'In review', 'Done']
const QUEUED_TEXT = (position) => `Entrou na fila, em ${position}º. Você vê o andamento nas Conversas.`
const PAUSED_TEXT = (agent) => `Pausado para ${agent}: o pedido sai da fila quando você retomar.`
const SENT_STARTED_TEXT = 'Já começou. Você vê o andamento nas Conversas.'
const evidenceLimit = 230

const INPUT = `document.querySelector('form input[role="combobox"]')`
const GRID = `document.querySelector('[role="list"][aria-label="Colunas do backlog"]')`
const COLUMN = (name) => `document.querySelector('section[aria-label="${name}"]')`
const cardLabel = (id) => `[...document.querySelectorAll('article')].find((a) => a.querySelector('header span')?.textContent.trim() === ${JSON.stringify(id)})`
const RAIL_BUTTON = (label) => `[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === '${label}')`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-paridade-kanban.md',
  title: 'Etapas PB-1 e PB-7 · Paridade do Kanban de backlog',
  scriptName: 'paridade-kanban.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/paridade-kanban-rodar.sh',
})
const { resetDataDir } = kit
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, clickElement, send } = cdp
const fake = fakeCli(FAKE_DIR ?? '')

// O nome do check carrega o estado observado: o relatório só detalha falhas.
function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
  const short = text.length > evidenceLimit ? `${text.slice(0, evidenceLimit)}…` : text
  kit.check(`${name} → observado: ${short}`, passed, observed)
}

async function waitUntilTrue(read, description, timeoutMs = WAIT_MS) {
  const deadline = Date.now() + timeoutMs
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, `${PHASE}-${name}.png`), Buffer.from(data, 'base64'))
}

const goTo = (page) => evaluate(`${STORE('navigation')}.goTo(${JSON.stringify(page)})`)
const currentPage = () => evaluate(`${STORE('navigation')}.page`)
const reloadProjects = () => evaluate(`${STORE('projects')}.load()`)

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await reloadProjects()
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

const item = (id, extra = {}) => ({
  id,
  title: `Título ${id}`,
  type: 'task',
  state: 'vazio',
  tags: [],
  who: 'voce',
  by: 'Kayke',
  questions: [],
  micro: [],
  criteria: [],
  activity: [],
  links: [],
  ...extra,
})

async function seedItem(projectId, entry) {
  const saved = await invoke('save_backlog_item', { projectId, item: entry })
  return saved.err === undefined ? null : { id: entry.id, err: saved.err }
}

async function seedPlan(projectId, itemId, plan) {
  const saved = await invoke('save_item_plan', { projectId, itemId, plan })
  if (saved.err !== undefined) throw new Error(`save_item_plan(${itemId}) falhou: ${JSON.stringify(saved.err)}`)
}

const linkedPlan = { state: 'vinculado', plan: PLAN, agent: 'ember' }
const proposedPlan = { state: 'proposto', proposal: 'Proposta do agente', agent: 'ember' }

const reloadBacklog = (projectId) => evaluate(`${STORE('backlog')}.load(${projectId})`)
const allCards = () => evaluate(`[...document.querySelectorAll('article')].map((a) => a.querySelector('header span')?.textContent.trim())`)

async function openBacklog() {
  await goTo('backlog')
  await waitUntilTrue(() => evaluate(`Boolean(${GRID})`), 'página do backlog montada')
}

// Lê do DOM onde o chip e a ação estão: o rodapé (normal) ou o cabeçalho (compacta).
const cardInfo = (id) =>
  evaluate(`(() => {
    const article = ${cardLabel(id)}
    if (!article) return null
    const footer = article.querySelector('footer')
    const chips = (element) => [...(element?.querySelectorAll('span.rounded-chip') ?? [])].map((span) => span.textContent.trim())
    return {
      column: article.closest('section[aria-label]')?.getAttribute('aria-label'),
      header: chips(article.querySelector('header')),
      footer: chips(footer),
      buttons: [...article.querySelectorAll('button')].filter((button) => button.getAttribute('aria-label') !== 'Vincular plano').map((button) => button.textContent.trim()),
      hasFooter: Boolean(footer),
      segments: [...article.querySelectorAll('[class~="h-1.5"]')].map((segment) => (segment.className.includes('bg-ok') ? 'ok' : 'off')),
    }
  })()`)

const chipOf = (info) => (info === null ? null : (info.footer.at(-1) ?? null))
const footerChipAndButtons = (info) => ({ column: info?.column, footerChip: chipOf(info), headerChips: info?.header, buttons: info?.buttons })

async function waitCard(id, predicate, description, timeoutMs = WAIT_MS) {
  return waitUntilTrue(async () => {
    const info = await cardInfo(id)
    return info !== null && predicate(info) ? info : false
  }, `${id}: ${description}`, timeoutMs)
}

async function openCard(id) {
  await clickElement(cardLabel(id))
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="dialog"]'))`), `modal de ${id}`)
}

async function closeModal() {
  await evaluate(`${STORE('backlog')}.close()`)
  await waitUntilTrue(() => evaluate(`!document.querySelector('[role="dialog"]')`), 'modal fechado')
}

const dialogButton = (label) => `[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim().startsWith(${JSON.stringify(label)}))`
const dialogText = () => evaluate(`document.querySelector('[role="dialog"]')?.innerText ?? ''`)

const teamSnapshot = () =>
  evaluate(`(() => { const t = ${STORE('team')}; return { states: { ...t.states }, queue: t.queue.map((r) => ({ id: r.id, to: r.to, text: r.text })), checking: t.checking } })()`)

const waitIdle = (description = 'time ocioso', timeoutMs = LONG_WAIT_MS) =>
  waitUntilTrue(async () => {
    const snap = await teamSnapshot()
    return snap.queue.length === 0 && snap.states.ember === 'idle' && snap.states.vexa === 'idle' && !snap.checking
  }, description, timeoutMs)

// ------------------------------------------------------------------ PB-1

const PB1_ITEMS = [
  ['V-1', {}, null],
  ['T-1', { state: 'triagem' }, null],
  ['L-1', {}, linkedPlan],
  ['P-1', {}, proposedPlan],
  ['MOD-1', {}, null],
  ['DESV-1', {}, linkedPlan],
  ['G-1', {}, null],
  ['X-1', {}, linkedPlan],
  ['X-2', {}, null],
  ['R-1', { column: 'Ready' }, null],
  ['RP-1', { column: 'Ready' }, proposedPlan],
  ['IR-1', { column: 'In review' }, null],
  ['D-1', { column: 'Done' }, null],
  ['RUN-1', {}, linkedPlan],
  [BROKEN_ID, {}, null],
]

async function setupProjects() {
  const rootA = mkdtempSync(join(tmpdir(), 'vokia-e2e-paridade-a-'))
  const rootB = mkdtempSync(join(tmpdir(), 'vokia-e2e-paridade-b-'))
  writeFileSync(FIXTURE_FILE, JSON.stringify({ roots: [rootA, rootB] }))
  const projectA = await addProject(PROJECT_A, rootA)
  const projectB = await addProject(PROJECT_B, rootB)
  return { projectA, projectB }
}

async function seedProjectA(projectA) {
  const rejected = []
  for (const [id, extra, plan] of PB1_ITEMS) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  return rejected
}

async function pb1() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA, projectB } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const rejected = await seedProjectA(projectA)
  verify('semeadura: save_backlog_item e save_item_plan aceitaram todos os itens', rejected.length === 0, rejected)
  const bX = await seedItem(projectB.id, item('X-1'))
  await seedItem(projectB.id, item('X-2'))
  verify('semeadura: itens X-1 e X-2 também no projeto B', bX === null, bX)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === PB1_ITEMS.length, 'cartões semeados no quadro')

  // In progress sem execução em memória volta a Ready em reconcile() (comportamento existente): o chip "em andamento" é provado pelo Rodar real (crit 4).
  const ipFailure = await seedItem(projectA.id, item('IP-1', { column: 'In progress' }))
  verify('semeadura: save_backlog_item aceita column "In progress"', ipFailure === null, ipFailure)

  // crit 1
  let info = await cardInfo('V-1')
  verify('crit 1: item vazio em Backlog → chip "não triado" no RODAPÉ e botão Triar', info.column === 'Backlog' && chipOf(info) === 'não triado' && info.buttons.join() === 'Triar' && !info.header.includes('não triado'), footerChipAndButtons(info))
  await screenshot('card-vazio-normal')
  info = await cardInfo('T-1')
  verify('falha: item em triagem sem plano → chip "triagem", sem botão', chipOf(info) === 'triagem' && info.buttons.length === 0, footerChipAndButtons(info))
  info = await cardInfo('P-1')
  verify('falha: item com plano proposto em Backlog → chip "proposta" e botão Revisar', chipOf(info) === 'proposta' && info.buttons.join() === 'Revisar', footerChipAndButtons(info))
  // Prova de utilidade sem editar produção: o código antigo lia item.state (vazio) e mostrava "não triado" + Triar aqui.
  info = await cardInfo('L-1')
  verify('crit 2 (semeado): item vazio com plano vinculado em Backlog → chip "pronto", sem Triar', info.column === 'Backlog' && chipOf(info) === 'pronto' && info.buttons.length === 0, footerChipAndButtons(info))
  info = await cardInfo('RUN-1')
  verify('crit 2 (semeado): RUN-1 vinculado → "pronto" sem botão', chipOf(info) === 'pronto' && info.buttons.length === 0, footerChipAndButtons(info))

  // crit 2 pela UI: Vincular existente na janela do plano, sem recarregar (PB-9: plano revisado leva a Ready)
  await openPlanDialog('MOD-1')
  await clickElement(planDialogButton('Vincular existente'))
  await sleep(SETTLE_MS)
  await clickElement(`[...(${PLAN_DIALOG}).querySelectorAll('label')].find((l) => l.innerText.includes('Plano A'))`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS * 3)
  await closePlanDialog()
  info = await cardInfo('MOD-1')
  verify('crit 2 (UI): Vincular plano revisado na janela → card sem recarregar mostra "ready" (PB-9) com "Iniciar" e sem Triar', chipOf(info) === 'ready' && info.column === 'Ready' && info.buttons.join() === 'Iniciar', footerChipAndButtons(info))
  await openItemModal('MOD-1')
  const mText = await modalText()
  verify('crit 7: o modal mostra "Pronto para o time" e o botão principal "Iniciar" (antes "Rodar") para o mesmo item', mText.includes('Pronto para o time') && (await modalMainLabel()) === 'Iniciar', { text: mText.slice(0, 120), main: await modalMainLabel() })
  await closeModal()

  // desvincular volta ao estado do item
  await openPlanDialog('DESV-1')
  await clickElement(planDialogButton('Desvincular'))
  await sleep(SETTLE_MS * 2)
  await closePlanDialog()
  info = await cardInfo('DESV-1')
  verify('falha: Desvincular → card volta a "não triado" com Triar', chipOf(info) === 'não triado' && info.buttons.join() === 'Triar', footerChipAndButtons(info))
  await openItemModal('DESV-1')
  verify('crit 7: modal do item desvinculado mostra "Não triado"', (await modalText()).includes('Não triado'), (await modalText()).slice(0, 120))
  await closeModal()
  await openItemModal('P-1')
  verify('crit 7: modal de P-1 (proposta) mostra "Proposta"', (await modalText()).includes('Proposta'), (await modalText()).slice(0, 120))
  await closeModal()

  // crit 3: chips por coluna, sem botão
  const expectations = [['R-1', 'Ready', 'ready'], ['RP-1', 'Ready', 'ready'], ['IR-1', 'In review', 'em revisão'], ['D-1', 'Done', 'feito']]
  for (const [id, column, label] of expectations) {
    info = await cardInfo(id)
    verify(`crit 3: ${id} em ${column} → chip "${label}" no rodapé, sem botão de ação`, info.column === column && chipOf(info) === label && info.buttons.length === 0, footerChipAndButtons(info))
  }
  info = await cardInfo('RP-1')
  verify('falha: item "proposto" em Ready → chip "ready" e sem Revisar (a coluna vence o estado)', chipOf(info) === 'ready' && !info.buttons.includes('Revisar'), footerChipAndButtons(info))
  info = await cardInfo('D-1')
  verify('crit 3: Done → barra cheia', info.segments.length > 0 && info.segments.every((segment) => segment === 'ok'), info.segments)
  await screenshot('colunas')

  // falha: plano gerando e cancelado
  fake.reset({ delayMs: 3000 })
  await openPlanDialog('G-1')
  await clickElement(planDialogButton('Pedir plano'))
  await sleep(SETTLE_MS)
  await closePlanDialog()
  info = await waitCard('G-1', (card) => chipOf(card) === 'escrevendo', 'chip "escrevendo"')
  verify('falha: plano sendo gerado → chip "escrevendo", sem botão', chipOf(info) === 'escrevendo' && info.buttons.length === 0, footerChipAndButtons(info))
  await openPlanDialog('G-1')
  await clickElement(planDialogButton('Cancelar'))
  await sleep(SETTLE_MS)
  await closePlanDialog()
  info = await cardInfo('G-1')
  verify('falha: plano cancelado → chip volta a "não triado" com Triar', chipOf(info) === 'não triado' && info.buttons.join() === 'Triar', footerChipAndButtons(info))
  await waitIdle('Ember termina a resposta descartada do plano cancelado')
  await sleep(SETTLE_MS)
  info = await cardInfo('G-1')
  verify('falha: a resposta que chega depois do cancelamento é descartada (continua "não triado")', chipOf(info) === 'não triado', footerChipAndButtons(info))

  // crit 4: Iniciar real (antes Rodar)
  fake.reset({ delayMs: 3000 })
  await openItemModal('RUN-1')
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
  info = await waitCard('RUN-1', (card) => chipOf(card) === 'em andamento', 'chip "em andamento" depois do Rodar', 20000)
  verify('crit 4: depois de Rodar → "em andamento" em In progress, sem botão', info.column === 'In progress' && info.buttons.length === 0, footerChipAndButtons(info))
  info = await waitCard('RUN-1', (card) => chipOf(card) === 'em revisão', 'chip "em revisão" quando o agente termina', LONG_WAIT_MS)
  verify('crit 4: agente terminou → "em revisão" em In review, sem botão', info.column === 'In review' && info.buttons.length === 0, footerChipAndButtons(info))
  await closeModal()
  await waitIdle()

  // falha: mesmo id em dois projetos
  info = await cardInfo('X-1')
  verify('falha (projeto A): X-1 com plano vinculado → "pronto"', chipOf(info) === 'pronto', footerChipAndButtons(info))
  await selectProject(projectB.id)
  await waitUntilTrue(async () => JSON.stringify((await allCards()).sort()) === JSON.stringify(['X-1', 'X-2']), 'backlog do projeto B')
  info = await cardInfo('X-1')
  verify('falha (projeto B): X-1 sem plano em B → "não triado" com Triar (plano vinculado em A não vaza)', chipOf(info) === 'não triado' && info.buttons.join() === 'Triar', footerChipAndButtons(info))
  await selectProject(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === PB1_ITEMS.length + 1, 'volta ao projeto A')
  info = await cardInfo('X-1')
  verify('falha (volta ao A): X-1 continua "pronto"', chipOf(info) === 'pronto', footerChipAndButtons(info))

  // falha: plano em escrita no A, troca para o B com o mesmo id
  fake.reset({ delayMs: 3000 })
  await openPlanDialog('X-2')
  await clickElement(planDialogButton('Pedir plano'))
  await sleep(SETTLE_MS)
  await closePlanDialog()
  await waitCard('X-2', (card) => chipOf(card) === 'escrevendo', 'X-2 escrevendo no A')
  await selectProject(projectB.id)
  await waitUntilTrue(async () => (await allCards()).includes('X-2') && !(await allCards()).includes('RUN-1'), 'backlog do projeto B de novo')
  info = await cardInfo('X-2')
  verify('falha (gerando no A, troca para B): X-2 do projeto B (sem plano) deve ficar "não triado" com Triar', chipOf(info) === 'não triado' && info.buttons.join() === 'Triar', footerChipAndButtons(info))
  await screenshot('x2-no-projeto-b')
  await waitIdle('fim do plano de X-2')
  await selectProject(projectA.id)
  await waitUntilTrue(async () => (await allCards()).includes('RUN-1'), 'projeto A de novo')

  // crit 5: densidade compacta (o controle está desabilitado na tela; o valor é posto no estado da página em dev)
  const densitySet = await evaluate(`(() => {
    let component = ${GRID}?.__vueParentComponent
    while (component && component.setupState?.density === undefined) component = component.parent
    if (!component) return false
    component.setupState.density = 'compacta'
    return true
  })()`)
  verify('crit 5 (preparo): densidade compacta posta no estado da página (o segmento "Densidade" está desabilitado na UI)', densitySet === true, densitySet)
  await sleep(SETTLE_MS)
  info = await cardInfo('V-1')
  verify('crit 5: compacta, item vazio → chip "não triado" no CABEÇALHO, sem rodapé (em compacta o card não mostra botões de ação desde a PB-2)', info.header.includes('não triado') && info.footer.length === 0 && info.hasFooter === false, info)
  info = await cardInfo('T-1')
  verify('crit 5: compacta, item sem ação → chip no cabeçalho e sem rodapé', info.header.includes('triagem') && info.hasFooter === false, info)
  info = await cardInfo('D-1')
  verify('crit 5: compacta, Done → chip "feito" no cabeçalho e sem rodapé', info.header.includes('feito') && info.hasFooter === false, info)
  await screenshot('compacta')
  await evaluate(`(() => { let c = ${GRID}?.__vueParentComponent; while (c && c.setupState?.density === undefined) c = c.parent; if (c) c.setupState.density = 'normal' })()`)

  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function pb1Reabre() {
  const list = (await invoke('list_projects')).ok
  const project = list.find((entry) => entry.name === PROJECT_A)
  await selectProject(project.id)
  await openBacklog()
  await waitUntilTrue(async () => (await allCards()).length >= PB1_ITEMS.length, 'itens depois de reabrir')
  const cases = [
    ['L-1', 'pronto', []],
    ['MOD-1', 'ready', ['Iniciar']],
    ['DESV-1', 'não triado', ['Triar']],
    ['P-1', 'proposta', ['Revisar']],
    ['V-1', 'não triado', ['Triar']],
  ]
  for (const [id, label, buttons] of cases) {
    const info = await cardInfo(id)
    verify(`falha: depois de reiniciar o app, ${id} → "${label}"${buttons.length ? ` com ${buttons[0]}` : ' sem botão'}`, chipOf(info) === label && info.buttons.join() === buttons.join(), footerChipAndButtons(info))
  }
  const info = await cardInfo(BROKEN_ID)
  verify('crit 6: item com error (JSON inválido no banco) → sem botão de ação', info !== null && info.buttons.length === 0, footerChipAndButtons(info))
  const text = await evaluate(`${cardLabel(BROKEN_ID)}?.innerText ?? ''`)
  verify('crit 6: o card mostra "Erro ao ler este item"', text.includes('Erro ao ler este item'), text.slice(0, 120))
  await screenshot('reabre')
}

// ------------------------------------------------------------------ PB-7

const balloonView = () =>
  evaluate(`(() => {
    const s = ${STORE('balloons')}
    const el = [...document.querySelectorAll('[role="status"]')].find((node) => node.innerText.includes('Mandado para')) ?? null
    return {
      id: s.current?.id ?? null,
      kind: s.current?.kind ?? null,
      source: s.current?.source ?? null,
      title: s.current?.title ?? null,
      text: s.current?.text ?? null,
      actions: (s.current?.actions ?? []).map((a) => ({ id: a.id, label: a.label, disabled: Boolean(a.disabled) })),
      queued: s.queue.map((i) => ({ id: i.id, title: i.title, text: i.text })),
      confirmation: s.confirmation,
      dom: el ? el.innerText.replace(/\\s+/g, ' ') : null,
      domButtons: el ? [...el.querySelectorAll('button')].map((b) => ({ label: b.innerText.trim(), disabled: b.disabled || b.getAttribute('aria-disabled') === 'true' })) : [],
    }
  })()`)

const clearBalloons = () => evaluate(`(() => { const s = ${STORE('balloons')}; s.queue = []; s.dismiss(); s.queue = []; s.dismiss() })()`)
const balloonButton = (label) => `[...[...document.querySelectorAll('[role="status"]')].find((n) => n.innerText.includes('Mandado para'))?.querySelectorAll('button') ?? []].find((b) => b.innerText.trim() === ${JSON.stringify(label)})`

const KEYS = {
  Enter: { code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' },
  Escape: { code: 'Escape', windowsVirtualKeyCode: 27 },
  Backspace: { code: 'Backspace', windowsVirtualKeyCode: 8, commands: ['deleteBackward'] },
}
async function press(key) {
  const { code, windowsVirtualKeyCode, text, commands } = KEYS[key]
  const common = { key, code, windowsVirtualKeyCode, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text, commands })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function clearComposer() {
  const value = await evaluate(`${INPUT}.value`)
  if (value === '') return
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: CTRL_MODIFIER, commands: ['selectAll'] })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: CTRL_MODIFIER })
  await press('Backspace')
}

async function composerSend(text) {
  await waitUntilTrue(() => evaluate(`${INPUT}?.disabled === false`), 'campo da barra habilitado')
  await clickElement(INPUT)
  await evaluate(`${INPUT}.focus()`)
  await clearComposer()
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
  await press('Enter')
}

const sentLog = []

async function sendAndWaitBalloon(text, expectedId = null) {
  await composerSend(text)
  const view = await waitUntilTrue(async () => {
    const current = await balloonView()
    return current.id !== null && current.id.startsWith('request:sent:') && (expectedId === null || current.id === expectedId) ? current : false
  }, `balão de "${text}"`)
  const stillQueued = await evaluate(`${STORE('team')}.queue.some((r) => 'request:sent:' + r.id === ${JSON.stringify(view.id)})`)
  sentLog.push({ text, balloonText: view.text, stillQueued })
  return view
}

const fakeSaw = (text) => fake.agentCalls().some((call) => call.message.includes(text))
const sentIds = (view) => [view.id, ...view.queued.map((entry) => entry.id)].filter((id) => id !== null)

async function diag(label) {
  const snap = await teamSnapshot()
  const view = await balloonView()
  const paused = await evaluate(`[...${STORE('agentControl')}.paused]`)
  verify(`diagnóstico: ${label}`, true, { states: snap.states, queue: snap.queue, paused, balloon: view.id, title: view.title, text: view.text })
}

async function resetTeam(config) {
  await waitIdle('time ocioso antes do cenário')
  fake.reset(config)
  await clearBalloons()
  await evaluate(`${STORE('agentControl')}.paused.clear()`)
}

async function pb7() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await reloadProjects()
  await openBacklog()
  fake.reset({})
  await clearBalloons()

  // crit 1: agente livre (destinatário padrão) + crit 3: Ver conversa
  let view = await sendAndWaitBalloon('pb7 livre')
  verify('crit 1: agente livre → título "Mandado para Ember" (destinatário padrão), texto "Já começou…", kind request', view.kind === 'request' && view.title === 'Mandado para Ember' && view.text === SENT_STARTED_TEXT, { id: view.id, kind: view.kind, title: view.title, text: view.text })
  verify('crit 1: ações "Ver conversa" ativa e "Desfazer" desabilitada (store e DOM)', JSON.stringify(view.actions) === JSON.stringify([{ id: 'view', label: 'Ver conversa', disabled: false }, { id: 'undo', label: 'Desfazer', disabled: true }]) && view.domButtons.some((b) => b.label === 'Desfazer' && b.disabled) && view.domButtons.some((b) => b.label === 'Ver conversa' && !b.disabled), { actions: view.actions, dom: view.domButtons })
  await screenshot('balao-livre')
  verify('crit 1: o campo foi limpo e a barra mostra o balão visível', (await evaluate(`${INPUT}.value`)) === '' && view.dom !== null && view.dom.includes('Mandado para Ember'), view.dom)
  verify('crit 3 (preparo): página antes do clique não é Conversas', (await currentPage()) === 'backlog', await currentPage())
  await clickElement(balloonButton('Ver conversa'))
  await sleep(SETTLE_MS)
  const afterView = await balloonView()
  verify('crit 3: "Ver conversa" abre a página Conversas e fecha o balão', (await currentPage()) === 'work-hub' && afterView.id === null && afterView.dom === null, { page: await currentPage(), balloon: afterView.id })
  await waitIdle()

  // crit 4: Esc com o foco no campo e com o foco no corpo
  await goTo('backlog')
  view = await sendAndWaitBalloon('pb7 esc campo')
  const focusOnInput = await evaluate(`document.activeElement === ${INPUT}`)
  await press('Escape')
  await sleep(SETTLE_MS)
  let closed = (await balloonView()).id === null
  verify('crit 4: Esc com o foco no campo da barra fecha o balão', closed, { focusOnInput, balloonAfter: (await balloonView()).id })
  await clearBalloons()
  await waitIdle()
  view = await sendAndWaitBalloon('pb7 esc corpo')
  await evaluate('document.activeElement?.blur()')
  await press('Escape')
  await sleep(SETTLE_MS)
  closed = (await balloonView()).id === null
  verify('crit 4: Esc com o foco no corpo fecha o balão', closed, { balloonAfter: (await balloonView()).id })
  await clearBalloons()
  await waitIdle()

  // @menção, slash command e destinatário padrão
  await resetTeam({})
  view = await sendAndWaitBalloon('@vexa pb7 mencao')
  verify('falha: @menção a Vexa → "Mandado para Vexa"', view.title === 'Mandado para Vexa' && view.text === SENT_STARTED_TEXT, { title: view.title, text: view.text })
  await clearBalloons()
  await waitIdle()
  view = await sendAndWaitBalloon('/plano pb7 comando')
  verify('falha: slash command /plano → "Mandado para Ember" e o texto expandido chega ao agente', view.title === 'Mandado para Ember' && view.text === SENT_STARTED_TEXT, { title: view.title, text: view.text })
  await clearBalloons()
  await waitIdle()

  // crit 2: agente ocupado, dois envios seguidos, posição real e Desfazer
  await resetTeam({ delayMs: 6000 })
  view = await sendAndWaitBalloon('@vexa pb7 longo')
  await clearBalloons()
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'thinking', 'Vexa pensando')
  view = await sendAndWaitBalloon('@vexa pb7 segundo')
  const snapQueued = await teamSnapshot()
  verify('crit 2: Vexa ocupado, 1º na fila → "Entrou na fila dele, em 2º", Desfazer ativo', view.text === QUEUED_TEXT(2) && view.actions.find((a) => a.id === 'undo').disabled === false && snapQueued.queue.length === 1 && snapQueued.queue[0].text.includes('segundo'), { text: view.text, undoDisabled: view.actions.find((a) => a.id === 'undo').disabled, queue: snapQueued.queue })
  const secondId = view.id
  await composerSend('@vexa pb7 terceiro')
  const third = await waitUntilTrue(async () => {
    const next = await balloonView()
    return next.queued.length === 1 ? next : false
  }, 'segundo balão entra na fila de balões')
  verify('falha: dois envios seguidos → 2 balões com ids distintos, o primeiro visível, o segundo na fila de balões (não substitui)', third.id === secondId && third.queued[0].id !== secondId && third.queued[0].text.includes('em 3º'), { visible: third.id, waiting: third.queued })
  await screenshot('balao-ocupado')
  await clickElement(balloonButton('Desfazer'))
  await sleep(SETTLE_MS)
  const undone = await balloonView()
  const afterUndo = await teamSnapshot()
  verify('crit 2: Desfazer retira da fila e mostra "✓ Pedido retirado da fila"', undone.confirmation === '✓ Pedido retirado da fila' && !afterUndo.queue.some((r) => r.text.includes('segundo')) && afterUndo.queue.some((r) => r.text.includes('terceiro')), { confirmation: undone.confirmation, queue: afterUndo.queue })
  const next = await waitUntilTrue(async () => {
    const after = await balloonView()
    return after.id !== null && after.id !== secondId ? after : false
  }, 'balão seguinte depois da confirmação', 6000)
  verify('falha: depois da confirmação, o balão do 3º envio aparece', next.id === third.queued[0].id && next.title === 'Mandado para Vexa', { id: next.id, text: next.text })
  await clearBalloons()
  await waitIdle('fila de Vexa até o fim')
  verify('crit 2: o pedido desfeito nunca chegou ao CLI; o longo e o terceiro sim', !fakeSaw('pb7 segundo') && fakeSaw('pb7 longo') && fakeSaw('pb7 terceiro'), fake.agentCalls().map((call) => call.message.slice(-40)))

  // crit 2 (já começou): Desfazer depois que o pedido saiu da fila
  await resetTeam({ delayMs: 1500 })
  await sendAndWaitBalloon('@vexa pb7 um')
  await clearBalloons()
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'thinking', 'Vexa pensando (já começou)')
  view = await sendAndWaitBalloon('@vexa pb7 dois')
  await waitUntilTrue(async () => !(await teamSnapshot()).queue.some((r) => r.text.includes('pb7 dois')), 'pedido dois sai da fila e começa', 30000)
  await clickElement(balloonButton('Desfazer'))
  await sleep(SETTLE_MS)
  const started = await balloonView()
  verify('crit 2: Desfazer depois que o pedido começou → "✓ Já começou, não dá para desfazer"', started.confirmation === '✓ Já começou, não dá para desfazer', started.confirmation)
  await clearBalloons()
  await waitIdle()
  verify('crit 2: nada foi removido — o pedido "dois" chegou ao CLI', fakeSaw('pb7 dois'), fake.agentCalls().map((call) => call.message.slice(-30)))

  // crit 6: Rodar e o campo do painel "Acontecendo agora" não geram balão
  const itemId = 'PB7-RUN'
  await seedItem(project.id, item(itemId, { column: 'Backlog' }))
  await seedPlan(project.id, itemId, linkedPlan)
  await resetTeam({ delayMs: 1500 })
  await reloadBacklog(project.id)
  await openBacklog()
  await waitCard(itemId, () => true, 'item de Rodar')
  await openCard(itemId)
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
  await waitCard(itemId, (card) => card.column === 'In progress', 'Rodar moveu para In progress', 20000)
  const duringRun = await balloonView()
  verify('crit 6: Rodar (backlog) não gera balão enquanto envia', duringRun.id === null && duringRun.queued.length === 0 && duringRun.dom === null, { id: duringRun.id, queued: duringRun.queued })
  await waitCard(itemId, (card) => card.column === 'In review', 'Rodar terminou', LONG_WAIT_MS)
  const afterRun = await balloonView()
  verify('crit 6: depois que o Rodar termina, ainda nenhum balão (atual e fila vazios)', afterRun.id === null && afterRun.queued.length === 0, { id: afterRun.id, queued: afterRun.queued })
  await closeModal()
  await waitIdle()

  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await clickElement(`[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim().startsWith('Acontecendo agora'))`)
  await sleep(SETTLE_MS)
  verify('diagnóstico: painel de decisões', true, await evaluate(`document.querySelector('[data-testid="decision-panel"]')?.innerHTML.slice(0, 1800) ?? 'sem painel'`))
  await clickElement(`document.querySelector('[data-testid="now-subtab-vexa"]')`)
  await sleep(SETTLE_MS)
  const fieldSelector = `document.querySelector('[data-testid="agent-now-vexa"] form input, [data-testid="agent-now-ember"] form input')`
  await clickElement(fieldSelector)
  await send('Input.insertText', { text: 'pb7 campo do painel' })
  await press('Enter')
  await waitUntilTrue(async () => fakeSaw('pb7 campo do painel'), 'pedido do painel chega ao CLI', 30000)
  const panelBalloon = await balloonView()
  verify('crit 6: campo do painel "Acontecendo agora" envia ao agente e não gera balão', panelBalloon.id === null && panelBalloon.queued.length === 0, { id: panelBalloon.id, queued: panelBalloon.queued })
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await sleep(SETTLE_MS)
  const afterPanel = await balloonView()
  verify('crit 6: ao fechar o painel, nenhum balão de pedido aparece', afterPanel.id === null && afterPanel.queued.length === 0, { id: afterPanel.id, queued: afterPanel.queued })
  await waitIdle()

  // falha: painel de decisões aberto com o balão visível
  await resetTeam({})
  view = await sendAndWaitBalloon('pb7 painel aberto')
  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await sleep(SETTLE_MS)
  const hidden = await balloonView()
  verify('falha: painel de decisões aberto → balão sai da tela e volta para a fila de balões', hidden.id === null && hidden.dom === null && hidden.queued.some((entry) => entry.id === view.id), { visible: hidden.id, queued: hidden.queued.map((entry) => entry.id) })
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await sleep(SETTLE_MS)
  const back = await balloonView()
  verify('falha: fechar o painel traz o balão de volta', back.id === view.id && back.dom !== null, { id: back.id })
  await clearBalloons()
  await waitIdle()
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

const balloonOf = (id) =>
  evaluate(`(() => { const s = ${STORE('balloons')}; const found = [s.current, ...s.queue].filter(Boolean).find((b) => b.id === 'request:sent:${id}'); return found ? { title: found.title, text: found.text, undoDisabled: found.actions.find((a) => a.id === 'undo').disabled === true } : null })()`)
const queueIdOf = async (fragment) => (await teamSnapshot()).queue.find((r) => r.text.includes(fragment))?.id ?? null
const waitInFlight = (agent) => waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.states[agent] === 'thinking' && snap.queue.length === 0 }, `${agent} com pedido em voo e fila vazia`)
const queueTexts = async () => (await teamSnapshot()).queue.map((r) => r.text)
const undoEnabled = (view) => view.actions.find((a) => a.id === 'undo').disabled === false

async function pb7Reteste() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  await selectBaseProject(evaluate)
  await reloadProjects()
  await openBacklog()

  // cenário 1: agente pausado com o pedido na fila
  await resetTeam({})
  await evaluate(`${STORE('agentControl')}.pause('vexa')`)
  await waitUntilTrue(() => evaluate(`${STORE('agentControl')}.isPaused('vexa')`), 'Vexa pausado')
  let view = await sendAndWaitBalloon('@vexa pb7 pausado')
  let snap = await teamSnapshot()
  verify('cenário 1: Vexa pausado → balão "Pausado para Vexa…", Desfazer ATIVO (store e DOM), pedido mantido em team.queue', view.text === PAUSED_TEXT('Vexa') && undoEnabled(view) && view.domButtons.some((b) => b.label === 'Desfazer' && !b.disabled) && snap.queue.some((r) => r.text.includes('pb7 pausado')), { text: view.text, actions: view.actions, domButtons: view.domButtons, queue: snap.queue })
  await screenshot('pausado')
  await clickElement(balloonButton('Desfazer'))
  await sleep(SETTLE_MS)
  const undone = await balloonView()
  verify('cenário 1: Desfazer remove o pedido e mostra "✓ Pedido retirado da fila"', undone.confirmation === '✓ Pedido retirado da fila' && !(await queueTexts()).some((t) => t.includes('pb7 pausado')), { confirmation: undone.confirmation, queue: await queueTexts() })
  await clearBalloons()
  view = await sendAndWaitBalloon('@vexa pb7 pausado-retoma')
  const frozenText = view.text
  await evaluate(`${STORE('agentControl')}.resume('vexa')`)
  await waitUntilTrue(async () => fakeSaw('pb7 pausado-retoma'), 'pedido pausado é despachado ao retomar', 30000)
  const afterResume = await balloonView()
  verify('cenário 1: retomar sem desfazer despacha o pedido e o balão já exibido não muda; o desfeito nunca chegou ao CLI', afterResume.text === frozenText && frozenText === PAUSED_TEXT('Vexa') && !fakeSaw('pb7 pausado"') && !fake.agentCalls().some((call) => call.message.endsWith('pb7 pausado')), { before: frozenText, after: afterResume.text })
  await clearBalloons()
  await waitIdle()

  // cenário 2: fila serial, Ember livre atrás do pedido em voo do Vexa
  await resetTeam({ delayMs: 6000 })
  await sendAndWaitBalloon('@vexa pb7 voo')
  await clearBalloons()
  await waitInFlight('vexa')
  view = await sendAndWaitBalloon('@ember pb7 ember-atras')
  snap = await teamSnapshot()
  verify('cenário 2: Ember livre atrás do Vexa em voo → "Entrou na fila, em 2º", Desfazer ATIVO, team.queue com 1 item', view.title === 'Mandado para Ember' && view.text === QUEUED_TEXT(2) && undoEnabled(view) && snap.queue.length === 1 && snap.states.ember === 'idle', { title: view.title, text: view.text, queue: snap.queue, ember: snap.states.ember })
  await screenshot('ember-atras-do-vexa')
  await composerSend('@vexa pb7 terceiro')
  const third = await waitUntilTrue(async () => { const id = await queueIdOf('pb7 terceiro'); return id === null ? false : balloonOf(id) }, 'balão do terceiro envio')
  verify('cenário 2: segundo envio seguido → "em 3º", Desfazer ativo, balão do 1º continua visível', third.text === QUEUED_TEXT(3) && third.undoDisabled === false && (await balloonView()).id === view.id, third)
  await waitUntilTrue(async () => !(await queueTexts()).some((t) => t.includes('pb7 ember-atras')), 'pedido da Ember é despachado quando o do Vexa termina', 40000)
  await clickElement(balloonButton('Desfazer'))
  await sleep(SETTLE_MS)
  const late = await balloonView()
  verify('cenário 2: Desfazer depois do despacho → "✓ Já começou, não dá para desfazer"', late.confirmation === '✓ Já começou, não dá para desfazer', late.confirmation)
  await clearBalloons()
  await waitIdle('fila serial até o fim', 90000)
  verify('cenário 2: nada foi removido — voo, ember e terceiro chegaram ao CLI', ['pb7 voo', 'pb7 ember-atras', 'pb7 terceiro'].every(fakeSaw), fake.agentCalls().map((call) => call.message.slice(-24)))

  // critério 4: pedidos de agente pausado não contam para quem vem depois
  await resetTeam({})
  await evaluate(`${STORE('agentControl')}.pause('vexa')`)
  await waitUntilTrue(() => evaluate(`${STORE('agentControl')}.isPaused('vexa')`), 'Vexa pausado (crit 4)')
  await sendAndWaitBalloon('@vexa pb7 p1')
  await clearBalloons()
  await sendAndWaitBalloon('@vexa pb7 p2')
  await clearBalloons()
  view = await sendAndWaitBalloon('@ember pb7 livre-depois-de-pausado')
  snap = await teamSnapshot()
  verify('crit 4: Vexa pausado com 2 na fila e Ember livre → "Já começou", Desfazer desabilitado, só os 2 do Vexa em team.queue', view.text === SENT_STARTED_TEXT && !undoEnabled(view) && snap.queue.length === 2 && snap.queue.every((r) => r.to === 'vexa'), { text: view.text, queue: snap.queue })
  await clearBalloons()
  await evaluate(`${STORE('agentControl')}.resume('vexa')`)
  await waitIdle('Vexa retomado')

  // pedido em edição na frente da fila
  await resetTeam({ delayMs: 6000 })
  await sendAndWaitBalloon('@vexa pb7 voo2')
  await clearBalloons()
  await waitInFlight('vexa')
  await sendAndWaitBalloon('@ember pb7 ed1')
  await clearBalloons()
  const ed1 = await queueIdOf('pb7 ed1')
  await evaluate(`${STORE('team')}.startEdit(${ed1})`)
  view = await sendAndWaitBalloon('@ember pb7 ed2')
  verify('editing: pedido atrás de um em edição → "em 3º" (a regra conta o editing como elegível), Desfazer ativo', view.text === QUEUED_TEXT(3) && undoEnabled(view), { text: view.text, queue: (await teamSnapshot()).queue })
  await clearBalloons()
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'idle', 'pedido em voo do Vexa termina', 40000)
  await sleep(2000)
  snap = await teamSnapshot()
  const stalled = snap.queue.length === 2 && !fakeSaw('pb7 ed1') && !fakeSaw('pb7 ed2') && snap.states.ember === 'idle'
  verify('editing (observação): com o editing na frente o drain para — ed1 e ed2 seguem em team.queue, Ember idle, nada chega ao CLI', stalled, { queue: snap.queue, states: snap.states })
  view = await sendAndWaitBalloon('@ember pb7 ed3')
  verify('editing: com o drain parado no editing, novo envio mostra "em 3º" (posição real) e nunca "Já começou"', view.text === QUEUED_TEXT(3) && undoEnabled(view), { text: view.text })
  await clearBalloons()
  await evaluate(`${STORE('team')}.cancelEdit(${ed1})`)
  await waitIdle('fila destravada ao cancelar a edição', 90000)
  verify('editing: cancelar a edição destrava a fila — ed1, ed2 e ed3 chegam ao CLI', ['pb7 ed1', 'pb7 ed2', 'pb7 ed3'].every(fakeSaw), fake.agentCalls().map((call) => call.message.slice(-20)))

  const violations = sentLog.filter((entry) => entry.stillQueued && entry.balloonText === SENT_STARTED_TEXT)
  verify(`regressão: nenhum dos ${sentLog.length} envios com o pedido ainda em team.queue mostrou "Já começou"`, violations.length === 0 && sentLog.length > 0, sentLog.map((entry) => `${entry.text} → ${entry.balloonText.slice(0, 24)} (na fila: ${entry.stillQueued})`))
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

const DECISION_TITLE = 'Adotar qrcode'
const DECISION_REPLY = `Preciso de você.\n#decisao aprovacao|${DECISION_TITLE}|usar a biblioteca qrcode|`
const PAUSES_DELAY_MS = 20000
const EXTERNAL_FLOW_DELAY_MS = 12000
const DECISION_UNDO_WINDOW_MS = 8000
const BACKEND_QUEUED_TEXT = (agent, position) => `Entrou na fila de ${agent}, em ${position}º. Já foi enviado e não dá para desfazer. Você vê o andamento nas Conversas.`
const RUN_QUEUED_NOTE = 'Vexa está ocupado; o pedido espera na fila dele.'
const decisionButton = (label) => `[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`

// Atrasa só a requisição IPC das pausas (dependência externa).
const DELAY_PAUSES_SCRIPT = `(() => {
  const originalFetch = window.fetch.bind(window)
  window.fetch = (input, init) => {
    const url = typeof input === 'string' ? input : (input?.url ?? String(input))
    if (!url.includes('list_agent_pauses')) return originalFetch(input, init)
    window.__pausesRequestedAt = Date.now()
    return new Promise((resolve) => setTimeout(resolve, ${PAUSES_DELAY_MS})).then(() => { window.__pausesResolvedAt = Date.now(); return originalFetch(input, init) })
  }
  window.__pausesWrapped = true
})()`

const vexaBusy = async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && ['sending', 'thinking'].includes(snap.states.vexa) }

// Decisão real do Vexa respondida pelo painel: depois da janela de desfazer, a resposta roda no backend fora do drain.
async function startExternalFlow(delayMs = EXTERNAL_FLOW_DELAY_MS) {
  await waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && !['sending', 'thinking'].includes(snap.states.vexa) && !snap.checking }, 'Vexa livre antes do fluxo externo', 60000)
  await clearBalloons()
  fake.reset({ script: [DECISION_REPLY] })
  await evaluate(`${STORE('team')}.send('preciso de uma decisão', 'vexa')`)
  const decisionId = (await waitUntilTrue(() => evaluate(`(() => { const first = ${STORE('decisions')}.pending[0]; return first ? { id: first.id } : null })()`), 'decisão pendente do Vexa', 30000)).id
  await waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && !['sending', 'thinking'].includes(snap.states.vexa) && !snap.checking }, 'Vexa termina o pedido que gerou a decisão', 30000)
  fake.reset({ delayMs })
  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await clickElement(decisionButton('Aprovar'))
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await waitUntilTrue(vexaBusy, 'Vexa ocupado pelo fluxo da decisão (fora do drain)', DECISION_UNDO_WINDOW_MS + 15000)
  return decisionId
}

// Amostra síncrona de todo balão de pedido (texto e Desfazer); dismissOnStarted fecha o balão assim que ele aparece como "Já começou".
const installSampler = (dismissOnStarted) =>
  evaluate(`(() => {
    const s = ${STORE('balloons')}
    window.__unsub?.()
    window.__samples = []
    window.__unsub = s.$subscribe(() => {
      const cur = s.current
      if (!cur || !cur.id.startsWith('request:sent:')) return
      const undoDisabled = cur.actions.find((a) => a.id === 'undo').disabled === true
      const last = window.__samples.at(-1)
      if (last && last.id === cur.id && last.text === cur.text && last.undoDisabled === undoDisabled) return
      window.__samples.push({ id: cur.id, text: cur.text, undoDisabled })
      if (${dismissOnStarted} && cur.text.startsWith('Já começou')) s.dismiss()
    }, { flush: 'sync' })
  })()`)
const samples = () => evaluate('window.__samples ?? []')

async function pb7Complemento() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await reloadProjects()
  await openBacklog()

  // critério 5: fluxo externo por decisão
  await startExternalFlow()
  const busy = await teamSnapshot()
  verify('crit 5 (preparo): a resposta da decisão deixa o Vexa ocupado com team.queue vazia (fluxo fora do drain)', busy.queue.length === 0, { vexa: busy.states.vexa, queue: busy.queue })
  await installSampler(false)
  const view = await sendAndWaitBalloon('@vexa pb7 externo')
  const afterSend = await teamSnapshot()
  verify('crit 5: Vexa ocupado por decisão → "Entrou na fila de Vexa, em 2º. Já foi enviado e não dá para desfazer…" (nunca "Já começou")', view.text === BACKEND_QUEUED_TEXT('Vexa', 2), { text: view.text, queue: afterSend.queue, vexa: afterSend.states.vexa })
  verify('crit 5: Desfazer DESABILITADO (store e DOM) e team.queue vazia', !undoEnabled(view) && view.domButtons.some((b) => b.label === 'Desfazer' && b.disabled) && afterSend.queue.length === 0, { actions: view.actions, domButtons: view.domButtons, queue: afterSend.queue })
  await screenshot('externo')
  await waitIdle('fluxo externo e pedido enfileirado terminam', 90000)
  const finalView = await balloonView()
  const vexa = await evaluate(`${STORE('team')}.feed.filter((e) => e.type === 'message' && e.from === 'vexa' && e.to === 'user').map((e) => e.text)`)
  const calls = fake.agentCalls().map((call) => call.message)
  const answerAt = calls.findIndex((message) => message.includes(`Decisão "${DECISION_TITLE}"`))
  const externalAt = calls.findIndex((message) => message.includes('pb7 externo'))
  verify('crit 5: ao fim do fluxo o pedido roda depois da decisão e a conversa mostra a resposta', answerAt !== -1 && externalAt > answerAt && vexa.some((text) => text.includes('pb7 externo')), { order: calls.map((m) => m.slice(-24)), replies: vexa.map((t) => t.slice(0, 40)) })
  const history = (await samples()).filter((entry) => entry.id === view.id)
  verify('crit 5: o balão NÃO muda quando o pedido termina (mesmo texto, uma única amostra)', finalView.id === view.id && finalView.text === view.text && history.length === 1, { final: finalView.text, samples: history.length })
  await clearBalloons()

  // critério 6: corrida — evento atrasado, Vexa ainda "idle" no front, backend responde queued
  await startExternalFlow()
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'thinking', 'Vexa em thinking', 30000)
  const key = await evaluate(`\`\${${STORE('projects')}.selected.id}:vexa\``)
  await installSampler(false)
  await evaluate(`${STORE('team')}.activity[${JSON.stringify(key)}] = 'idle'`)
  const stale = await evaluate(`({ activity: ${STORE('team')}.activity[${JSON.stringify(key)}], backendQueueEmpty: ${STORE('team')}.queue.length === 0 })`)
  verify('crit 6 (preparo): o estado que o send consulta (activity) diz que o Vexa está idle (evento atrasado) enquanto o backend roda o fluxo', stale.activity === 'idle' && stale.backendQueueEmpty, stale)
  await composerSend('@vexa pb7 corrida')
  await waitUntilTrue(async () => (await samples()).length >= 1, 'balão da corrida aparece', 15000)
  await sleep(1500)
  const race = await samples()
  verify('crit 6: o balão começa em "Já começou" e é TROCADO uma única vez (mesmo id) por "Entrou na fila de Vexa, em 2º…" com Desfazer desabilitado', race.length === 2 && race[0].text === SENT_STARTED_TEXT && race[1].text === BACKEND_QUEUED_TEXT('Vexa', 2) && race[0].id === race[1].id && race[1].undoDisabled === true, race)
  await screenshot('corrida')
  await waitIdle('corrida termina', 90000)
  const afterRace = await samples()
  verify('crit 6: o balão não muda mais quando o pedido enfileirado termina, e o pedido rodou', afterRace.length === 2 && fakeSaw('pb7 corrida'), { samples: afterRace.length, ran: fakeSaw('pb7 corrida') })
  await clearBalloons()

  // critério 6 (balão já fechado): nada reaparece
  await startExternalFlow()
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'thinking', 'Vexa em thinking (2)', 30000)
  await installSampler(true)
  await evaluate(`${STORE('team')}.activity[${JSON.stringify(key)}] = 'idle'`)
  await composerSend('@vexa pb7 corrida-fechada')
  await waitUntilTrue(async () => (await samples()).length >= 1, 'balão da corrida (fechado) aparece', 15000)
  await sleep(2000)
  const closedRace = await samples()
  const closedView = await balloonView()
  verify('crit 6: com o balão fechado antes do queued, nada reaparece (só "Já começou" amostrado, sem balão atual nem fila de balões)', closedRace.length === 1 && closedRace[0].text === SENT_STARTED_TEXT && closedView.id === null && closedView.queued.length === 0, { samples: closedRace, current: closedView.id, queued: closedView.queued })
  await waitIdle('corrida fechada termina', 90000)
  verify('crit 6 (fechado): o pedido rodou normalmente', fakeSaw('pb7 corrida-fechada'), fake.agentCalls().length)
  await evaluate('window.__unsub?.()')
  await clearBalloons()

  // critério 9: Rodar sem regressão — backend responde queued, a atividade do item registra a espera
  const itemId = 'PB7-RUN-OCUPADO'
  await seedItem(project.id, item(itemId, { column: 'Backlog' }))
  await seedPlan(project.id, itemId, { state: 'vinculado', plan: PLAN, agent: 'vexa' })
  await reloadBacklog(project.id)
  await openBacklog()
  await waitCard(itemId, () => true, 'item de Rodar')
  await startExternalFlow()
  await openCard(itemId)
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
  await waitCard(itemId, (card) => card.column === 'In progress', 'Rodar moveu para In progress', 20000)
  const activity = await waitUntilTrue(async () => {
    const entries = await evaluate(`${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(itemId)}).activity.map((a) => a.text)`)
    return entries.includes(RUN_QUEUED_NOTE) ? entries : false
  }, 'atividade "está ocupado; o pedido espera na fila dele"', 30000)
  const runBalloon = await balloonView()
  verify('crit 9: Rodar com o Vexa ocupado por fluxo externo → backend responde queued e a atividade do item registra "Vexa está ocupado; o pedido espera na fila dele."', activity.includes(RUN_QUEUED_NOTE), activity)
  verify('crit 9: Rodar não gera balão', runBalloon.id === null && runBalloon.queued.length === 0, { id: runBalloon.id, queued: runBalloon.queued })
  await waitCard(itemId, (card) => card.column === 'In review', 'Rodar termina depois do fluxo externo', 90000)
  await closeModal()
  await waitIdle()
  verify('crit 9: o Rodar enfileirado terminou e o card foi para In review', true, await cardInfo(itemId))

  // critério 7: início do app com pausesLoaded falso
  await resetTeam({})
  await send('Page.enable')
  const registered = await send('Page.addScriptToEvaluateOnNewDocument', { source: DELAY_PAUSES_SCRIPT })
  await evaluate('window.__antesDoReload = true')
  await send('Page.reload', { ignoreCache: false })
  await waitUntilTrue(async () => { try { return (await evaluate('window.__antesDoReload ?? false')) === false } catch { return true } }, 'página recarregada', 30000)
  const probe = () => evaluate(`({ team: ${APP_MOUNTED_JS}, project: Boolean(${STORE('projects')}?.selected), composer: Boolean(${INPUT}), requestedAt: window.__pausesRequestedAt ?? null, resolvedAt: window.__pausesResolvedAt ?? null })`)
  await waitUntilTrue(async () => { try { const state = await probe(); return state.team && state.project ? state : false } catch { return false } }, 'store do time e projeto carregados', 60000)
  const early = await probe()
  verify('crit 7 (preparo): app no ar com projeto carregado e a leitura das pausas ainda pendente (atrasada em 20 s)', early.resolvedAt === null, early)
  verify('crit 7 (observação): com as pausas pendentes o campo da barra ainda não existe', early.composer === false, early)
  const sendInWindow = (text) => evaluate(`(async () => {
    const team = ${STORE('team')}
    const infos = []
    const accepted = await team.send(${JSON.stringify(text)}, 'ember', { onEnqueued: (info) => infos.push(info) })
    return { accepted, infos }
  })()`)
  const first = await sendInWindow('pb7 inicio1')
  const second = await sendInWindow('pb7 inicio2')
  const early2 = await teamSnapshot()
  const timing = await probe()
  verify('crit 7 (preparo): no momento dos envios as pausas ainda não tinham carregado', timing.resolvedAt === null, timing)
  verify('crit 7: pausesLoaded falso → 1º envio informa ahead 0, dispatched false, externalBusy false (balão "em 1º"), pedido em team.queue', first.infos[0]?.dispatched === false && first.infos[0]?.ahead === 0 && first.infos[0]?.externalBusy === false && early2.queue.some((r) => r.text.includes('pb7 inicio1')), { info: first.infos[0], queue: early2.queue })
  verify('crit 7: pausesLoaded falso → 2º envio informa ahead 1 e dispatched false (balão "em 2º")', second.infos[0]?.dispatched === false && second.infos[0]?.ahead === 1, { info: second.infos[0] })
  verify('crit 7: nada chegou ao CLI enquanto as pausas não carregaram', !fakeSaw('pb7 inicio'), fake.agentCalls().length)
  await evaluate(`${STORE('team')}.removeQueued(${first.infos[0].id})`)
  verify('crit 7: retirar o 1º da fila (ação do Desfazer) deixa só o 2º em team.queue', !(await queueTexts()).some((t) => t.includes('pb7 inicio1')) && (await queueTexts()).some((t) => t.includes('pb7 inicio2')), await queueTexts())
  await waitUntilTrue(async () => fakeSaw('pb7 inicio2'), 'pedido restante é despachado quando as pausas carregam', PAUSES_DELAY_MS + 30000)
  await waitIdle()
  const loaded = await probe()
  verify('crit 7: quando as pausas carregam o 2º é despachado, o retirado nunca chega ao CLI e o campo da barra aparece', fakeSaw('pb7 inicio2') && !fakeSaw('pb7 inicio1') && loaded.composer === true, { calls: fake.agentCalls().map((call) => call.message.slice(-20)), composer: loaded.composer })
  await send('Page.removeScriptToEvaluateOnNewDocument', { identifier: registered.identifier })

  const violations = sentLog.filter((entry) => entry.stillQueued && entry.balloonText === SENT_STARTED_TEXT)
  verify(`regressão: nenhum dos ${sentLog.length} envios pela barra com o pedido ainda em team.queue mostrou "Já começou"`, violations.length === 0 && sentLog.length > 0, sentLog.map((entry) => `${entry.text} → ${entry.balloonText.slice(0, 24)} (na fila: ${entry.stillQueued})`))
}

async function refusedSend(label) {
  await evaluate(`${STORE('balloons')}.dismiss()`)
  const text = `pb7 recusado ${label}`
  verify(`diagnóstico: tela antes do envio (${label})`, true, { page: await currentPage(), body: (await evaluate('document.body.innerText')).slice(0, 300), input: await evaluate(`Boolean(${INPUT})`) })
  await waitUntilTrue(() => evaluate(`Boolean(${INPUT})`), 'campo da barra existe', 4000)
  await composerSend(text)
  await sleep(2500)
  const view = await balloonView()
  const snap = await teamSnapshot()
  const draft = await evaluate(`${INPUT}.value`)
  const notices = await evaluate(`${STORE('team')}.feed.filter((e) => e.type === 'notice' || e.type === 'error').map((e) => e.text ?? e.message)`)
  return { view, snap, draft, notices, text }
}

async function pb7Offline() {
  fake.reset({})
  const screen = { page: await currentPage(), body: (await evaluate('document.body.innerText')).slice(0, 80), composer: await evaluate(`Boolean(${INPUT})`) }
  verify('crit 5 (offline, CLI ausente): a tela mostra "Claude Code não encontrado" e não há campo de pedido', screen.body.startsWith('Claude Code não encontrado') && screen.composer === false, screen)
  // Mesmo ponto de envio da barra (ActionBar.submit): team.send com o callback real do balão.
  const sent = await evaluate(`${STORE('team')}.send('pb7 recusado offline', null, { onEnqueued: () => { window.__announced = true } })`)
  const view = await balloonView()
  const snap = await teamSnapshot()
  verify('crit 5 (offline): team.send devolve false, sem balão e sem fila', sent === false && view.id === null && view.queued.length === 0 && snap.queue.length === 0 && (await evaluate('window.__announced ?? false')) === false, { sent, balloon: view.id, queue: snap.queue, announced: await evaluate('window.__announced ?? false') })
}

async function pb7SemProjeto() {
  await evaluate(`${STORE('navigation')}.openConversation()`)
  fake.reset({})
  const projects = await evaluate(`${STORE('projects')}.projects.length`)
  const refused = await refusedSend('sem projeto')
  verify('crit 5 (sem projeto): envio recusado não gera balão nem entra na fila', projects === 0 && refused.view.id === null && refused.view.queued.length === 0 && refused.snap.queue.length === 0, { projects, balloon: refused.view.id, queue: refused.snap.queue, notices: refused.notices })
  verify('crit 5 (sem projeto): o texto volta ao campo', refused.draft === refused.text, refused.draft)
  await screenshot('sem-projeto')
}

// ------------------------------------------------------------------ PB-11

const FLIGHT_DELAY_MS = 6000
const SHORT_DELAY_MS = 4000
const IDLE_OBSERVATION_MS = 2500
const CPU_BUDGET_SECONDS = 0.3
const queueState = () => evaluate(`${STORE('team')}.queue.map((r) => ({ id: r.id, to: r.to, text: r.text, editing: r.editing }))`)
const callTail = () => fake.agentCalls().map((call) => call.message.replace(/\s+/g, ' ').slice(-20))
const callIndex = (fragment) => fake.agentCalls().findIndex((call) => call.message.includes(fragment))
const inOrder = (...fragments) => fragments.map(callIndex).every((value, index, list) => value !== -1 && (index === 0 || value > list[index - 1]))

async function enqueue(text) {
  await sendAndWaitBalloon(text)
  await clearBalloons()
  return queueIdOf(text.replace(/^@\w+ /, ''))
}

async function startFlight(tag, delayMs) {
  await resetTeam({ delayMs })
  await enqueue(`@vexa ${tag}`)
  await waitInFlight('vexa')
}

const cpuSeconds = async () => (await send('Performance.getMetrics')).metrics.find((metric) => metric.name === 'TaskDuration').value

async function pb11() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  await selectBaseProject(evaluate)
  await reloadProjects()
  await openBacklog()
  await send('Performance.enable')
  const team = STORE('team')
  const control = STORE('agentControl')
  const pause = async (agent) => { await evaluate(`${control}.pause('${agent}')`); await waitUntilTrue(() => evaluate(`${control}.isPaused('${agent}')`), `${agent} pausado`) }
  const bothIdle = async () => { const s = await teamSnapshot(); return s.states.ember === 'idle' && s.states.vexa === 'idle' }

  // crit 1: cenário da Artemis
  await startFlight('pb11 voo1', FLIGHT_DELAY_MS)
  const ed1 = await enqueue('@ember pb11 ed1')
  const ed2 = await enqueue('@ember pb11 ed2')
  await evaluate(`${team}.startEdit(${ed1})`)
  let snap = await queueState()
  verify('crit 1 (preparo): Vexa em voo, fila [ed1 em edição, ed2]', snap.length === 2 && snap[0].id === ed1 && snap[0].editing && snap[1].id === ed2 && !snap[1].editing, snap)
  await waitUntilTrue(() => fakeSaw('pb11 ed2'), 'ed2 chega ao CLI depois do voo do Vexa', 40000)
  await waitUntilTrue(bothIdle, 'time ocioso depois de ed2', 40000)
  snap = await queueState()
  verify('crit 1: ed2 despachado depois do voo do Vexa (voo1, ed2); ed1 segue em team.queue, em edição, sem ir ao CLI; Ember idle', inOrder('pb11 voo1', 'pb11 ed2') && !fakeSaw('pb11 ed1') && snap.length === 1 && snap[0].id === ed1 && snap[0].editing, { calls: callTail(), queue: snap })

  // crit 4 e 8: drain ocioso, fila [ed1 em edição]
  const sentX = await sendAndWaitBalloon('@ember pb11 x')
  await waitUntilTrue(() => fakeSaw('pb11 x'), 'x despachado na hora')
  snap = await queueState()
  verify('crit 4: drain ocioso com [ed1 em edição] → x vai ao CLI na hora e ed1 fica na fila, em edição', fakeSaw('pb11 x') && snap.length === 1 && snap[0].id === ed1 && snap[0].editing, { queue: snap, calls: callTail() })
  verify('crit 8: envio novo com ed1 em edição e nada em voo nem elegível → "Já começou", Desfazer desabilitado, ed1 permanece na fila', sentX.text === SENT_STARTED_TEXT && !undoEnabled(sentX), { text: sentX.text, queue: snap })
  await screenshot('pb11-ed1-editando-x-comecou')
  await clearBalloons()
  await evaluate(`${team}.cancelEdit(${ed1})`)
  await waitIdle('ed1 do crit 1 termina', 60000)

  // crit 2: confirmar a edição com texto novo; a ordem dos demais não muda
  await startFlight('pb11 voo2', SHORT_DELAY_MS)
  const a1 = await enqueue('@ember pb11 a1')
  await enqueue('@ember pb11 a2')
  await enqueue('@ember pb11 a3')
  await evaluate(`${team}.startEdit(${a1})`)
  await waitUntilTrue(async () => { const s = await teamSnapshot(); return s.queue.length === 2 && s.states.ember !== 'idle' }, 'a2 em voo com a1 em edição e a3 na fila', 40000)
  const rejected = await evaluate(`${team}.saveEdit(${a1}, '   ')`)
  snap = await queueState()
  verify('falha: saveEdit com texto vazio retorna false, a1 continua em edição e nada de a1 chega ao CLI', rejected === false && snap.find((r) => r.id === a1)?.editing === true && !fakeSaw('pb11 a1'), { rejected, queue: snap, calls: callTail() })
  const saved = await evaluate(`${team}.saveEdit(${a1}, '@ember pb11 a1-NOVO')`)
  await waitIdle('fila do crit 2 termina', 90000)
  const messages = fake.agentCalls().map((call) => call.message)
  verify('crit 2: confirmar a edição → a1 vai com o texto novo (nunca o original), na posição original: ordem voo2, a2, a1-NOVO, a3', saved === true && inOrder('pb11 voo2', 'pb11 a2', 'pb11 a1-NOVO', 'pb11 a3') && !messages.some((m) => m.includes('pb11 a1') && !m.includes('a1-NOVO')), callTail())

  // crit 3: cancelar a edição despacha o texto original
  await startFlight('pb11 voo3', SHORT_DELAY_MS)
  const c1 = await enqueue('@ember pb11 c1')
  await enqueue('@ember pb11 c2')
  await evaluate(`${team}.startEdit(${c1})`)
  await waitUntilTrue(async () => { const s = await teamSnapshot(); return s.queue.length === 1 && s.states.ember !== 'idle' }, 'c2 em voo com c1 em edição', 40000)
  await evaluate(`${team}.cancelEdit(${c1})`)
  await waitIdle('fila do crit 3 termina', 90000)
  verify('crit 3: cancelar a edição → c1 despachado com o texto original, depois de c2 (que o ultrapassou enquanto editava)', inOrder('pb11 voo3', 'pb11 c2', 'pb11 c1'), callTail())

  // crit 5: startEdit(B) com A em edição acorda o drain; A é despachado
  await startFlight('pb11 voo5', SHORT_DELAY_MS)
  const idA = await enqueue('@ember pb11 A')
  await evaluate(`${team}.startEdit(${idA})`)
  await waitUntilTrue(bothIdle, 'Vexa termina; drain ocioso com [A em edição]', 40000)
  await pause('vexa')
  const idB = await enqueue('@vexa pb11 B')
  snap = await queueState()
  verify('crit 5 (preparo): drain ocioso, fila [A (Ember) em edição, B (Vexa, pausado)], nada de A nem B no CLI', snap.length === 2 && snap[0].id === idA && snap[0].editing && snap[1].id === idB && !snap[1].editing && !fakeSaw('pb11 A') && !fakeSaw('pb11 B'), { queue: snap, calls: callTail() })
  await evaluate(`${team}.startEdit(${idB})`)
  await waitUntilTrue(() => fakeSaw('pb11 A'), 'A despachado por startEdit(B)', 20000)
  snap = await queueState()
  verify('crit 5: startEdit(B) com A em edição → A deixa a edição e é despachado na hora; B fica em edição na fila', snap.length === 1 && snap[0].id === idB && snap[0].editing, { queue: snap, calls: callTail() })
  await waitUntilTrue(async () => (await teamSnapshot()).states.ember === 'idle', 'A termina', 60000)

  // B em edição e de agente pausado
  const savedPaused = await evaluate(`${team}.saveEdit(${idB}, '@vexa pb11 B-NOVO')`)
  await sleep(SETTLE_MS)
  verify('falha: B em edição E de agente pausado → saveEdit(B) não o despacha (continua na fila até retomar)', savedPaused === true && !fakeSaw('pb11 B-NOVO') && (await queueState()).length === 1, { queue: await queueState() })

  // crit 6: nada elegível; sem CPU; reacordado por confirmação e por retomada
  await evaluate(`${team}.startEdit(${idB})`)
  await enqueue('@vexa pb11 D')
  snap = await queueState()
  verify('crit 6 (preparo): fila só com pedidos não elegíveis — B em edição (Vexa pausado) e D (Vexa pausado)', snap.length === 2 && snap.every((r) => r.to === 'vexa'), snap)
  await sleep(SETTLE_MS)
  const cpuBefore = await cpuSeconds()
  const callsBefore = fake.agentCalls().length
  await sleep(IDLE_OBSERVATION_MS)
  const cpuUsed = (await cpuSeconds()) - cpuBefore
  verify(`crit 6: com tudo pausado ou em edição o drain termina — nada vai ao CLI e a CPU da página em ${IDLE_OBSERVATION_MS} ms fica abaixo de ${CPU_BUDGET_SECONDS}s`, fake.agentCalls().length === callsBefore && cpuUsed < CPU_BUDGET_SECONDS, { cpuUsed, queue: await queueState() })
  await evaluate(`${team}.saveEdit(${idB}, '@vexa pb11 B-NOVO')`)
  await sleep(SETTLE_MS)
  verify('crit 6: confirmar a edição com Vexa ainda pausado não despacha nada', !fakeSaw('pb11 B-NOVO') && !fakeSaw('pb11 D') && (await queueState()).length === 2, { queue: await queueState(), calls: callTail() })
  await evaluate(`${control}.resume('vexa')`)
  await waitIdle('Vexa retomado', 60000)
  verify('crit 6: retomar a pausa reacorda o drain — B-NOVO e D vão ao CLI, nessa ordem, e a fila esvazia', inOrder('pb11 B-NOVO', 'pb11 D') && (await queueState()).length === 0, { calls: callTail() })

  // crit 6 (confirmação reacorda): fila [B em edição] sem pausa, drain ocioso
  await startFlight('pb11 voo6', SHORT_DELAY_MS)
  const f1 = await enqueue('@ember pb11 f1')
  await evaluate(`${team}.startEdit(${f1})`)
  await waitUntilTrue(bothIdle, 'drain ocioso com [f1 em edição]', 40000)
  await evaluate(`${team}.saveEdit(${f1}, '@ember pb11 f1-NOVO')`)
  await waitUntilTrue(() => fakeSaw('pb11 f1-NOVO'), 'confirmar a edição reacorda o drain ocioso', 20000)
  verify('crit 6: com o drain ocioso e só [f1 em edição], confirmar a edição o reacorda: f1-NOVO vai ao CLI', fakeSaw('pb11 f1-NOVO') && !fakeSaw('pb11 f1 ') , callTail())
  await waitIdle('f1 termina', 60000)

  // crit 7: ahead não conta o pedido em edição
  await startFlight('pb11 voo7', FLIGHT_DELAY_MS)
  const e1 = await enqueue('@ember pb11 e1')
  await evaluate(`${team}.startEdit(${e1})`)
  const viewX = await sendAndWaitBalloon('@ember pb11 ex')
  await clearBalloons()
  const viewY = await sendAndWaitBalloon('@ember pb11 ey')
  snap = await queueState()
  verify('crit 7: Vexa em voo e fila [e1 em edição, ex elegível] → ex "em 2º" (voo, sem e1) e o envio seguinte "em 3º" (voo + ex, sem e1), Desfazer ativo', viewX.text === QUEUED_TEXT(2) && viewY.text === QUEUED_TEXT(3) && undoEnabled(viewY) && snap.length === 3, { x: viewX.text, y: viewY.text, queue: snap })
  await screenshot('pb11-ahead-sem-editando')
  await clearBalloons()

  // crit 9: contador, serial, remover e Desfazer com pedido em edição
  const badge = await evaluate(`!!document.querySelector('form button[aria-label="Na fila, 3 pedidos"]')`)
  verify('crit 9: contador da fila segue team.queue.length (inclui o em edição): 3 pedidos', badge === true, { queue: snap.length, badge })
  verify('crit 9: serial entre agentes — com o Vexa em voo, nem ex nem ey foram ao CLI', !fakeSaw('pb11 ex') && !fakeSaw('pb11 ey'), callTail())
  await evaluate(`${team}.removeQueued(${e1})`)
  snap = await queueState()
  verify('crit 9: removeQueued funciona com o pedido em edição (e1 sai; ex e ey ficam na ordem)', snap.length === 2 && snap[0].text.includes('pb11 ex') && snap[1].text.includes('pb11 ey'), snap)
  await waitIdle('fila do crit 7 termina', 90000)
  verify('crit 9: e1 removido nunca chegou ao CLI; voo7, ex, ey chegaram nessa ordem (serial)', !fakeSaw('pb11 e1') && inOrder('pb11 voo7', 'pb11 ex', 'pb11 ey'), callTail())

  await startFlight('pb11 voo9', FLIGHT_DELAY_MS)
  const viewU = await sendAndWaitBalloon('@ember pb11 u1')
  const u1 = await queueIdOf('pb11 u1')
  await evaluate(`${team}.startEdit(${u1})`)
  await clickElement(balloonButton('Desfazer'))
  await sleep(SETTLE_MS)
  const undone = await balloonView()
  snap = await queueState()
  verify('crit 9: Desfazer do balão com o pedido em edição → "✓ Pedido retirado da fila"; u1 sai da fila', undoEnabled(viewU) && undone.confirmation === '✓ Pedido retirado da fila' && snap.length === 0, { confirmation: undone.confirmation, queue: snap })
  await clearBalloons()
  await waitIdle('fila do Desfazer termina', 60000)
  verify('crit 9: u1 desfeito nunca chegou ao CLI', !fakeSaw('pb11 u1'), callTail())

  const violations = sentLog.filter((entry) => entry.stillQueued && entry.balloonText === SENT_STARTED_TEXT)
  verify(`regressão: nenhum dos ${sentLog.length} envios com o pedido ainda em team.queue mostrou "Já começou"`, violations.length === 0 && sentLog.length > 0, violations)
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ PB-2

const TRIAR_TITLE = 'Mandar para a triagem da líder'
const REVISAR_TITLE = 'Ver a proposta do plano'
const LINK_LABEL = 'Vincular plano'
const TAB_ASK = 'Pedir a um agente'
const TAB_LINK = 'Vincular existente'
const PLAN_REQUEST_DELAY_MS = 2500
const OUTSIDE_POINT = { x: 6, y: 6 }
const SHIFT_MODIFIER = 8
const FOCUSABLE = 'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex="-1"])'

const PLAN_DIALOG = `[...document.querySelectorAll('[role="dialog"]')].find((d) => d.querySelector('header b')?.textContent.trim() === 'Plano')`
const planDialogButton = (label) => `[...(${PLAN_DIALOG}).querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(${JSON.stringify(label)}))`
const cardButton = (id, key) => `(${cardLabel(id)})?.querySelector(${JSON.stringify(key)})`
const triarButton = (id) => cardButton(id, `button[title="${TRIAR_TITLE}"]`)
const revisarButton = (id) => cardButton(id, `button[title="${REVISAR_TITLE}"]`)
const linkButton = (id) => cardButton(id, `button[aria-label="${LINK_LABEL}"]`)

const dialogView = () =>
  evaluate(`(() => {
    const dialogs = [...document.querySelectorAll('[role="dialog"]')].filter((d) => d.querySelector('header b')?.textContent.trim() === 'Plano')
    const d = dialogs[0]
    const store = ${STORE('itemPlan')}
    const backlog = ${STORE('backlog')}
    return {
      count: dialogs.length,
      storeItem: store.dialogItemId,
      openModal: backlog.openId,
      header: d ? d.querySelector('header').innerText.replace(/\\s+/g, ' ').trim() : null,
      pressed: d ? [...d.querySelectorAll('[aria-pressed="true"]')].map((b) => b.textContent.trim()) : [],
      text: d ? d.innerText.replace(/\\s+/g, ' ').trim() : null,
      focusInside: d ? d.contains(document.activeElement) : false,
      labelled: d ? document.getElementById(d.getAttribute('aria-labelledby'))?.textContent.trim() ?? null : null,
      modal: d ? d.getAttribute('aria-modal') : null,
    }
  })()`)

const actionsOf = (id) =>
  evaluate(`(() => {
    const article = ${cardLabel(id)}
    if (!article) return null
    return [...article.querySelectorAll('button')].map((b) => ({ label: b.getAttribute('aria-label') ?? b.textContent.trim(), footer: b.closest('footer') !== null }))
  })()`)

const focusedDescription = () =>
  evaluate(`(() => { const a = document.activeElement; return { tag: a?.tagName ?? null, title: a?.getAttribute('title') ?? null, label: a?.getAttribute('aria-label') ?? null, text: a?.textContent.trim().slice(0, 24) ?? null, inArticle: a?.closest('article')?.querySelector('header span')?.textContent.trim() ?? null } })()`)

async function pressTab(shift = false) {
  const common = { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, modifiers: shift ? SHIFT_MODIFIER : 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'rawKeyDown' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
  await sleep(120)
}

async function clickOutside() {
  const point = { ...OUTSIDE_POINT, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...point, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...point, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...point, type: 'mouseReleased' })
  await sleep(SETTLE_MS)
}

async function openByButton(selector, description) {
  await clickElement(selector)
  await waitUntilTrue(async () => (await dialogView()).count === 1, `janela Plano aberta (${description})`)
  await sleep(SETTLE_MS)
  return dialogView()
}

async function closeWithEsc() {
  await press('Escape')
  await sleep(SETTLE_MS)
}

async function pb2() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA, projectB } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const seeded = [
    ['V-1', {}, null], ['V-2', {}, null], ['V-3', {}, null], ['V-4', {}, null], ['V-5', {}, null], ['V-6', {}, null],
    ['P-1', {}, proposedPlan], ['L-1', {}, linkedPlan], ['T-1', { state: 'triagem' }, null],
    ['R-1', { column: 'Ready' }, null], ['ERR-1', {}, null],
  ]
  const rejected = []
  for (const [id, extra, plan] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  await seedItem(projectB.id, item('X-1'))
  verify('semeadura: itens e planos aceitos', rejected.length === 0, rejected)
  const db = new DatabaseSync(kit.dbPath)
  try {
    db.exec(`UPDATE backlog_items SET tasks = '${BROKEN_JSON}' WHERE id = 'ERR-1'`)
  } finally {
    db.close()
  }
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')

  // crit 1: botões no corpo do card (não no rodapé)
  let actions = await actionsOf('V-1')
  verify('crit 1: card vazio em Backlog → "Triar" e o ícone de elo ("Vincular plano") no CORPO do card, nenhum botão no rodapé', JSON.stringify(actions) === JSON.stringify([{ label: 'Triar', footer: false }, { label: LINK_LABEL, footer: false }]), actions)
  await screenshot('card-triar-elo')

  // crit 1 e 2: Triar abre a janela na aba "Pedir a um agente"
  let view = await openByButton(triarButton('V-1'), 'Triar')
  verify('crit 1: Triar abre a janela "Plano do item" (role=dialog, aria-modal, título "Plano") com o id e o título do item, chip "sem plano", na aba "Pedir a um agente"', view.count === 1 && view.modal === 'true' && view.labelled === 'Plano' && view.header.includes('V-1 · Título V-1') && view.header.includes('sem plano') && view.pressed.includes(TAB_ASK) && !view.pressed.includes(TAB_LINK), view)
  verify('crit 5: o modal do item NÃO abre junto (backlog.openId null) e o foco está dentro da janela', view.openModal === null && view.focusInside === true && view.storeItem === 'V-1', { openModal: view.openModal, focusInside: view.focusInside })
  await screenshot('janela-triar')

  // crit 2: foco preso
  const focusables = await evaluate(`[...(${PLAN_DIALOG}).querySelectorAll(${JSON.stringify(FOCUSABLE)})].length`)
  let outside = 0
  const visited = new Set()
  for (let step = 0; step < focusables + 3; step += 1) {
    await pressTab()
    const inside = await evaluate(`(${PLAN_DIALOG}).contains(document.activeElement)`)
    if (!inside) outside += 1
    visited.add(await evaluate(`[...(${PLAN_DIALOG}).querySelectorAll(${JSON.stringify(FOCUSABLE)})].indexOf(document.activeElement)`))
  }
  verify(`crit 2: Tab ${focusables + 3} vezes nunca sai da janela e percorre todos os ${focusables} elementos focáveis`, outside === 0 && focusables > 1 && [...visited].filter((index) => index >= 0).length === focusables, { focusables, outside, visited: [...visited] })
  await evaluate(`(${PLAN_DIALOG}).querySelector(${JSON.stringify(FOCUSABLE)}).focus()`)
  await pressTab(true)
  const wrapped = await evaluate(`(() => { const list = [...(${PLAN_DIALOG}).querySelectorAll(${JSON.stringify(FOCUSABLE)})]; return document.activeElement === list.at(-1) })()`)
  verify('crit 2: Shift+Tab no primeiro elemento focável volta para o último (dentro da janela)', wrapped === true, wrapped)

  // crit 2: Esc fecha e devolve o foco ao botão Triar do card
  await evaluate(`(${PLAN_DIALOG}).focus()`)
  await closeWithEsc()
  view = await dialogView()
  const focus = await focusedDescription()
  verify('crit 2: Esc fecha só a janela (modal do item continua fechado) e devolve o foco ao botão "Triar" do card V-1', view.count === 0 && view.storeItem === null && view.openModal === null && focus.title === TRIAR_TITLE && focus.inArticle === 'V-1', { view: { count: view.count, store: view.storeItem, modal: view.openModal }, focus })

  // crit 1: ícone de elo abre na aba "Vincular existente"; aba preferida não vaza
  view = await openByButton(linkButton('V-2'), 'elo')
  verify('crit 1: o ícone de elo abre a janela de V-2 na aba "Vincular existente"', view.header.includes('V-2 · Título V-2') && view.pressed.includes(TAB_LINK) && !view.pressed.includes(TAB_ASK), { header: view.header, pressed: view.pressed, text: view.text.slice(0, 120) })
  await clickElement(`(${PLAN_DIALOG}).querySelector('header button')`)
  await sleep(SETTLE_MS)
  const afterFechar = await dialogView()
  const focusFechar = await focusedDescription()
  verify('crit 2: botão Fechar fecha a janela e o foco volta ao ícone de elo do card', afterFechar.count === 0 && focusFechar.label === LINK_LABEL && focusFechar.inArticle === 'V-2', { count: afterFechar.count, focus: focusFechar })
  view = await openByButton(triarButton('V-2'), 'Triar depois do elo')
  verify('falha: a aba preferida não vaza — Triar logo depois do elo abre em "Pedir a um agente" (e não em "Vincular existente")', view.pressed.includes(TAB_ASK) && !view.pressed.includes(TAB_LINK), view.pressed)

  // crit 2: clique fora fecha; clique dentro não
  await clickElement(`(${PLAN_DIALOG}).querySelector('header b')`)
  await sleep(SETTLE_MS)
  verify('crit 2: clique dentro da janela (no título) não fecha', (await dialogView()).count === 1, (await dialogView()).count)
  await clickOutside()
  view = await dialogView()
  verify('crit 2: clique fora (no fundo escuro) fecha a janela e devolve o foco ao card', view.count === 0 && view.storeItem === null, { count: view.count, focus: await focusedDescription() })

  // crit 1: Revisar abre na proposta
  actions = await actionsOf('P-1')
  verify('crit 1 (preparo): card com plano proposto → só "Revisar" no corpo, sem ícone de elo', JSON.stringify(actions) === JSON.stringify([{ label: 'Revisar', footer: false }]), actions)
  view = await openByButton(revisarButton('P-1'), 'Revisar')
  verify('crit 1: Revisar abre a janela de P-1 com chip "esperando você" e a proposta ("Proposta de Ember", "Proposta do agente")', view.header.includes('P-1 · Título P-1') && view.header.includes('esperando você') && view.text.includes('Proposta de Ember') && view.text.includes('Proposta do agente'), { header: view.header, text: view.text.slice(0, 160) })
  await screenshot('janela-revisar')
  await closeWithEsc()

  // crit 3: pedir um plano pela janela atualiza card e chip sem recarregar
  fake.reset({ delayMs: PLAN_REQUEST_DELAY_MS })
  view = await openByButton(triarButton('V-3'), 'Triar V-3')
  await clickElement(planDialogButton('Pedir plano à'))
  const generating = await waitUntilTrue(async () => { const v = await dialogView(); return v.header?.includes('escrevendo') ? v : false }, 'chip "escrevendo…" na janela')
  let info = await cardInfo('V-3')
  verify('crit 3: ao pedir, o chip da janela vira "escrevendo…" e o card muda de estado na hora (sem recarregar)', generating.header.includes('escrevendo…') && chipOf(info) !== 'não triado', { dialog: generating.header, cardChip: chipOf(info) })
  const proposed = await waitUntilTrue(async () => { const v = await dialogView(); return v.header?.includes('esperando você') ? v : false }, 'chip "esperando você" na janela', LONG_WAIT_MS)
  info = await cardInfo('V-3')
  verify('crit 3: a resposta do agente muda o chip da janela para "esperando você" e o card para "proposta" com botão "Revisar" (janela continua aberta, sem recarregar)', proposed.count === 1 && chipOf(info) === 'proposta' && (await actionsOf('V-3')).some((a) => a.label === 'Revisar'), { dialog: proposed.header, cardChip: chipOf(info), actions: await actionsOf('V-3') })
  await clickElement(planDialogButton('Aceitar e vincular'))
  await sleep(SETTLE_MS)
  view = await dialogView()
  info = await cardInfo('V-3')
  verify('crit 3 (PB-9): "Aceitar e vincular" na janela → chip da janela "vinculado", card em Ready ("ready") com o botão "Iniciar"', view.header.includes('vinculado') && chipOf(info) === 'ready' && (await actionsOf('V-3')).map((a) => a.label).join() === 'Iniciar', { dialog: view.header, cardChip: chipOf(info), actions: await actionsOf('V-3') })
  const focusAfterAccept = await focusedDescription()
  await closeWithEsc()
  view = await dialogView()
  verify('falha: Esc logo depois de "Aceitar e vincular" (o botão focado sai da tela e o foco vai para o corpo) fecha a janela', view.count === 0, { count: view.count, focusAfterAccept })
  if (view.count === 1) {
    await clickElement(`(${PLAN_DIALOG}).querySelector('header button')`)
    await sleep(SETTLE_MS)
  }

  // crit 3: vincular um plano existente pela janela (ícone de elo)
  fake.reset({})
  view = await openByButton(linkButton('V-4'), 'elo V-4')
  await clickElement(`(${PLAN_DIALOG}).querySelector('input[type="radio"][name="linked-plan"]')`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS)
  view = await dialogView()
  info = await cardInfo('V-4')
  verify('crit 3 (PB-9): "Vincular plano" pela janela (aba Vincular existente) → chip da janela "vinculado", card em Ready ("ready") com "Iniciar", sem recarregar', view.header.includes('vinculado') && chipOf(info) === 'ready' && (await actionsOf('V-4')).map((a) => a.label).join() === 'Iniciar', { dialog: view.header, cardChip: chipOf(info) })
  const focusAfterLink = await focusedDescription()
  await closeWithEsc()
  view = await dialogView()
  verify('falha: Esc logo depois de "Vincular plano" pela janela (o botão focado sai da tela) fecha a janela', view.count === 0, { count: view.count, focusAfterLink })
  if (view.count === 1) {
    await clickElement(`(${PLAN_DIALOG}).querySelector('header button')`)
    await sleep(SETTLE_MS)
  }

  // crit 4: sem botões fora de Backlog, com erro, com plano, em triagem
  verify('crit 4: item fora de Backlog (Ready) → nenhum botão', JSON.stringify(await actionsOf('R-1')) === '[]', await actionsOf('R-1'))
  verify('crit 4: item com erro de leitura → nenhum botão', JSON.stringify(await actionsOf('ERR-1')) === '[]' && (await evaluate(`${cardLabel('ERR-1')}?.innerText ?? ''`)).includes('Erro ao ler este item'), await actionsOf('ERR-1'))
  verify('crit 4: item em triagem e item vinculado → nenhum botão', JSON.stringify(await actionsOf('T-1')) === '[]' && JSON.stringify(await actionsOf('L-1')) === '[]', { triagem: await actionsOf('T-1'), vinculado: await actionsOf('L-1') })

  // crit 5: modal do item e janela nunca juntos
  view = await openByButton(triarButton('V-5'), 'Triar V-5')
  await evaluate(`${cardLabel('V-6')}.querySelector('h3').click()`)
  await sleep(SETTLE_MS)
  view = await dialogView()
  verify('crit 5: com a janela aberta, abrir o corpo de outro card fecha a janela e abre o modal do item (V-6)', view.count === 0 && view.storeItem === null && view.openModal === 'V-6', { count: view.count, store: view.storeItem, modal: view.openModal })
  await evaluate(`${triarButton('V-5')}.click()`)
  await sleep(SETTLE_MS)
  view = await dialogView()
  verify('crit 5 / falha: com o modal do item aberto, clicar em Triar de outro card não abre a janela', view.count === 0 && view.storeItem === null && view.openModal === 'V-6', { count: view.count, store: view.storeItem, modal: view.openModal })
  await closeModal()
  await sleep(SETTLE_MS)
  await clickElement(`${cardLabel('V-5')}.querySelector('h3')`)
  await waitUntilTrue(async () => (await dialogView()).openModal === 'V-5', 'modal de V-5 pelo clique no corpo')
  verify('crit 5: clicar no corpo do card continua abrindo o modal do item (e não a janela do plano)', (await dialogView()).count === 0, await dialogView())
  await closeModal()

  // falhas: clique rápido duas vezes; troca de projeto com a janela aberta
  await evaluate(`(() => { const button = ${triarButton('V-5')}; button.click(); button.click() })()`)
  await sleep(SETTLE_MS)
  view = await dialogView()
  verify('falha: dois cliques seguidos em Triar → uma única janela, no item certo', view.count === 1 && view.storeItem === 'V-5', { count: view.count, store: view.storeItem })
  await closeWithEsc()
  await openByButton(triarButton('V-1'), 'Triar V-1 (troca de projeto)')
  await selectProject(projectB.id)
  await waitUntilTrue(async () => (await dialogView()).count === 0, 'janela fecha na troca de projeto')
  view = await dialogView()
  verify('falha: trocar de projeto com a janela aberta fecha a janela (item some) e limpa o estado', view.count === 0 && view.storeItem === null, { count: view.count, store: view.storeItem })
  await selectProject(projectA.id)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões do projeto A de volta')

  // crit 4: compacta sem botões (valor posto no estado da página, como na PB-1)
  const previousDensity = await evaluate(`(() => {
    let component = ${GRID}?.__vueParentComponent
    while (component && component.setupState?.density === undefined) component = component.parent
    if (!component) return null
    const before = component.setupState.density
    component.setupState.density = 'compacta'
    return before
  })()`)
  await sleep(SETTLE_MS)
  verify('crit 4: densidade compacta → card vazio sem nenhum botão (nem Triar nem elo)', previousDensity !== null && JSON.stringify(await actionsOf('V-1')) === '[]', { previousDensity, actions: await actionsOf('V-1') })
  await evaluate(`(() => {
    let component = ${GRID}?.__vueParentComponent
    while (component && component.setupState?.density === undefined) component = component.parent
    component.setupState.density = ${JSON.stringify(previousDensity)}
  })()`)
  await sleep(SETTLE_MS)
  verify('crit 1 (volta): densidade restaurada → botões de V-1 de volta', (await actionsOf('V-1')).length === 2, await actionsOf('V-1'))
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ PB-3

const PLAN_LINE_SELECTOR = 'p.whitespace-pre-wrap'
const LONG_PLAN_NAME = `Plano-com-nome-muito-longo-sem-espacos-${'x'.repeat(160)}`
const planLineOf = (id) =>
  evaluate(`(() => {
    const article = ${cardLabel(id)}
    if (!article) return { found: false }
    const line = article.querySelector(${JSON.stringify(PLAN_LINE_SELECTOR)})
    const box = article.getBoundingClientRect()
    const lineBox = line?.getBoundingClientRect()
    return { found: true, line: line ? line.textContent.trim() : null, inside: line ? lineBox.right <= box.right + 1 && lineBox.left >= box.left - 1 : null, overflow: article.scrollWidth > article.clientWidth + 1 }
  })()`)
const lineText = async (id) => (await planLineOf(id)).line

async function setDensity(value) {
  return evaluate(`(() => {
    let component = ${GRID}?.__vueParentComponent
    while (component && component.setupState?.density === undefined) component = component.parent
    if (!component) return null
    const before = component.setupState.density
    component.setupState.density = ${JSON.stringify(value)}
    return before
  })()`)
}

async function pb3() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA, projectB } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const bankPlan = 'Plano do banco'
  const longPlan = { state: 'vinculado', plan: { id: 'PLAN-LONGO', name: LONG_PLAN_NAME, meta: 'proposta aceita' }, agent: 'ember' }
  const seeded = [
    ['LK-1', {}, { state: 'vinculado', plan: { id: 'PLAN-A', name: 'Frete grátis', meta: 'proposta aceita' }, agent: 'ember' }],
    ['LK-2', { plan: bankPlan }, linkedPlan],
    ['LK-3', {}, longPlan],
    ['PR-1', {}, proposedPlan],
    ['PR-2', {}, { state: 'proposto', proposal: 'Proposta do Vexa', agent: 'vexa' }],
    ['PR-3', { plan: bankPlan }, { state: 'proposto', proposal: 'Sem agente' }],
    ['PR-4', {}, { state: 'proposto', proposal: 'Sem agente nem texto no banco' }],
    ['VZ-1', { plan: bankPlan }, null],
    ['VZ-2', {}, null],
    ['TR-1', { state: 'triagem', plan: bankPlan }, null],
    ['TR-2', { state: 'triagem' }, null],
    ['RQ-1', {}, null],
    ['RQ-2', {}, null],
    ['ERR-1', { plan: bankPlan }, null],
  ]
  const rejected = []
  for (const [id, extra, plan] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  await seedItem(projectB.id, item('XB-1', { plan: 'Plano do projeto B' }))
  await seedPlan(projectB.id, 'XB-1', { state: 'vinculado', plan: { id: 'PLAN-B', name: 'Plano B', meta: 'meta B' }, agent: 'vexa' })
  verify('semeadura: itens e planos aceitos', rejected.length === 0, rejected)
  const db = new DatabaseSync(kit.dbPath)
  try {
    db.exec(`UPDATE backlog_items SET tasks = '${BROKEN_JSON}' WHERE id = 'ERR-1'`)
  } finally {
    db.close()
  }
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')

  // crit 1, 2, 3 (semeados): linha por estado
  verify('crit 1: vinculado → "<nome do plano> · <meta>" ("Frete grátis · proposta aceita"); o plano é de outro id (PLAN-A ≠ LK-1)', (await lineText('LK-1')) === 'Frete grátis · proposta aceita', await planLineOf('LK-1'))
  verify('falha: item com plan no banco E plano em item_plans → vence item_plans ("Plano A · proposta aceita", não "Plano do banco")', (await lineText('LK-2')) === 'Plano A · proposta aceita', await planLineOf('LK-2'))
  verify('crit 2: proposto com agente Ember → "Ember · proposta"; com agente Vexa → "Vexa · proposta"', (await lineText('PR-1')) === 'Ember · proposta' && (await lineText('PR-2')) === 'Vexa · proposta', { ember: await lineText('PR-1'), vexa: await lineText('PR-2') })
  await screenshot('linhas-por-estado')

  // falhas: proposto sem agente salvo
  verify('falha: proposto SEM agente salvo cai em item.plan do banco ("Plano do banco"), nunca "undefined · proposta"', (await lineText('PR-3')) === bankPlan, await planLineOf('PR-3'))
  verify('falha: proposto sem agente e sem plan no banco → sem linha', (await lineText('PR-4')) === null, await planLineOf('PR-4'))

  // crit 4 e 5
  verify('crit 4: item vazio não mostra linha (mesmo com plan no banco: VZ-1) e vazio sem plan também não (VZ-2)', (await lineText('VZ-1')) === null && (await lineText('VZ-2')) === null, { vz1: await planLineOf('VZ-1'), vz2: await planLineOf('VZ-2') })
  verify('crit 5: triagem mostra o item.plan do banco ("Plano do banco"); triagem sem plan não mostra linha', (await lineText('TR-1')) === bankPlan && (await lineText('TR-2')) === null, { tr1: await lineText('TR-1'), tr2: await lineText('TR-2') })
  const err = await planLineOf('ERR-1')
  verify('falha: item com erro de leitura não ganha linha de plano', err.found && err.line === null && (await evaluate(`${cardLabel('ERR-1')}.innerText`)).includes('Erro ao ler este item'), err)

  // texto longo
  const long = await planLineOf('LK-3')
  verify('falha: nome de plano longo (200 caracteres sem espaço) quebra dentro do card, sem estourar', long.line === `${LONG_PLAN_NAME} · proposta aceita` && long.inside === true && long.overflow === false, { inside: long.inside, overflow: long.overflow, length: long.line?.length })
  await screenshot('linha-longa')

  // crit 3 e 7: gerando e proposto pelo fluxo real, sem recarregar
  fake.reset({ delayMs: 3000 })
  await openByButton(triarButton('RQ-1'), 'Triar RQ-1')
  await clickElement(planDialogButton('Pedir plano à'))
  await waitUntilTrue(async () => (await lineText('RQ-1')) !== null, 'linha de RQ-1 aparece', 10000)
  verify('crit 3 / crit 7: ao pedir pela janela a linha do card vira "Ember · escrevendo o plano…" na hora, sem recarregar', (await lineText('RQ-1')) === 'Ember · escrevendo o plano…', await planLineOf('RQ-1'))
  await waitUntilTrue(async () => (await lineText('RQ-1')) === 'Ember · proposta', 'linha vira "Ember · proposta"', LONG_WAIT_MS)
  verify('crit 7: a resposta do agente muda a linha para "Ember · proposta" sem recarregar (janela aberta)', (await lineText('RQ-1')) === 'Ember · proposta' && (await dialogView()).count === 1, { line: await lineText('RQ-1') })
  await clickElement(planDialogButton('Aceitar e vincular'))
  await sleep(SETTLE_MS)
  verify('crit 7: "Aceitar e vincular" → linha "Título RQ-1 · proposta aceita"', (await lineText('RQ-1')) === 'Título RQ-1 · proposta aceita', await planLineOf('RQ-1'))
  await closeWithEsc()

  // crit 7: vincular plano existente pela janela atualiza a linha
  fake.reset({})
  await openByButton(linkButton('RQ-2'), 'elo RQ-2')
  await clickElement(`(${PLAN_DIALOG}).querySelector('input[type="radio"][name="linked-plan"]')`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS)
  const linkedLine = await lineText('RQ-2')
  verify('crit 7: vincular pela janela atualiza a linha do card sem recarregar ("<nome do plano> · <meta>")', typeof linkedLine === 'string' && linkedLine.includes(' · ') && linkedLine.endsWith('proposta aceita'), linkedLine)
  await closeWithEsc()
  if ((await dialogView()).count === 1) await clickElement(`(${PLAN_DIALOG}).querySelector('header button')`)

  // gerando e cancelar
  fake.reset({ delayMs: 6000 })
  await evaluate(`(() => { void ${STORE('itemPlan')}.request('VZ-2', 'ember', 'rapido'); return 0 })()`)
  await waitUntilTrue(async () => (await lineText('VZ-2')) === 'Ember · escrevendo o plano…', 'VZ-2 gerando')
  await evaluate(`${STORE('itemPlan')}.cancel('VZ-2')`)
  await sleep(SETTLE_MS)
  verify('crit 3 (cancelado): cancelar a geração remove a linha "escrevendo o plano…" (volta a vazio, sem texto)', (await lineText('VZ-2')) === null, await planLineOf('VZ-2'))
  await waitIdle('resposta descartada do cancelado', LONG_WAIT_MS)
  verify('crit 3 (cancelado): a resposta descartada não traz a linha de volta', (await lineText('VZ-2')) === null, await planLineOf('VZ-2'))

  // desvincular remove a linha
  await openCard('LK-1')
  await clickElement(dialogButton('Desvincular'))
  await sleep(SETTLE_MS)
  await closeModal()
  verify('falha: desvincular remove a linha (volta a vazio, sem texto)', (await lineText('LK-1')) === null, await planLineOf('LK-1'))

  // crit 6: compacta
  const previous = await setDensity('compacta')
  await sleep(SETTLE_MS)
  const compact = await Promise.all(['LK-2', 'PR-1', 'PR-2', 'TR-1', 'RQ-1'].map(async (id) => [id, await lineText(id)]))
  verify('crit 6: densidade compacta nunca mostra a linha (vinculado, proposto, triagem com plan no banco)', previous !== null && compact.every(([, text]) => text === null), { previous, compact })
  await screenshot('compacta')
  await setDensity(previous)
  await sleep(SETTLE_MS)
  verify('crit 6 (volta): densidade normal restaura a linha ("Plano A · proposta aceita")', (await lineText('LK-2')) === 'Plano A · proposta aceita', await planLineOf('LK-2'))

  // troca de projeto
  await selectProject(projectB.id)
  await reloadBacklog(projectB.id)
  await waitUntilTrue(async () => (await allCards()).includes('XB-1'), 'cartões do projeto B')
  const onB = await allCards()
  verify('falha: trocar de projeto → só o item de B, com a linha de B ("Plano B · meta B"); nenhuma linha do projeto A', onB.length === 1 && (await lineText('XB-1')) === 'Plano B · meta B' && !onB.includes('LK-2'), { cards: onB, line: await lineText('XB-1') })
  await selectProject(projectA.id)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).includes('LK-2'), 'cartões do projeto A de volta')
  verify('falha: voltando ao projeto A a linha do item é a de A ("Plano A · proposta aceita")', (await lineText('LK-2')) === 'Plano A · proposta aceita' && (await lineText('PR-1')) === 'Ember · proposta', { lk2: await lineText('LK-2'), pr1: await lineText('PR-1') })
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ PB-4

const OLD_TAGS = ['bug', 'urgente', 'ui', 'backend', 'ideia', 'divida', 'cliente']
const OLD_TAG_LABELS = ['bug', 'urgente', 'interface', 'backend', 'ideia', 'dívida técnica', 'pedido de cliente']
const OLD_TAG_COLORS = ['danger', 'warn', 'feature-blue', 'feature-green', 'feature-purple', 'muted', 'client']
const OLD_TAG_TEXT_COLORS = ['danger', 'warn-text', 'feature-blue', 'feature-green', 'feature-purple', 'muted', 'client']
const ALL_FEATURES = 'todas'
const TAG_LIMIT = 24
const FREE_TAG_COLORS = ['feature-blue', 'feature-green', 'feature-purple', 'feature-orange', 'client', 'accent']
const STRANGE_TAG = 'XYZ  Estranha'
const freeColorOf = (tag) => FREE_TAG_COLORS[[...tag].reduce((sum, char) => sum + char.charCodeAt(0), 0) % FREE_TAG_COLORS.length]

const tagsOf = (id) => evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(id)})?.tags ?? null))`)
const headerPills = (id) =>
  evaluate(`(() => {
    const article = ${cardLabel(id)}
    if (!article) return null
    const header = article.querySelector('header')
    const pills = [...header.querySelectorAll(':scope > ul > li')].map((li) => ({ text: li.textContent.trim(), color: li.style.color }))
    const dots = [...header.querySelectorAll(':scope > div > ul > li')].map((li) => ({ title: li.title, color: li.style.backgroundColor, text: li.textContent.trim() }))
    const bodyLists = [...article.querySelectorAll(':scope > ul')].length
    const headerBox = header.getBoundingClientRect()
    const articleBox = article.getBoundingClientRect()
    const ul = header.querySelector(':scope > ul')
    return { pills, dots, bodyLists, headerLists: header.querySelectorAll('ul').length, overflow: article.scrollWidth > article.clientWidth + 1, ulRightGap: ul ? Math.round(articleBox.right - ul.getBoundingClientRect().right) : null, chipInHeader: header.querySelector(':scope > div > span.h-6') !== null, headerTop: Math.round(headerBox.top) }
  })()`)
const filterState = () =>
  evaluate(`(() => {
    const group = document.querySelector('div[role="group"][aria-label="Etiquetas"]')
    if (!group) return { exists: false, tags: [], pressed: [] }
    const buttons = [...group.querySelectorAll('button')]
    return { exists: true, tags: buttons.map((b) => b.textContent.trim()), pressed: buttons.filter((b) => b.getAttribute('aria-pressed') === 'true').map((b) => b.textContent.trim()), disabled: buttons.some((b) => b.disabled) }
  })()`)
const filterButton = (label) => `[...document.querySelector('div[role="group"][aria-label="Etiquetas"]').querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const visibleIds = () => allCards()
const openItem = async (id) => {
  await clickElement(`${cardLabel(id)}.querySelector('h3')`)
  await waitUntilTrue(() => evaluate(`${STORE('backlog')}.openId === ${JSON.stringify(id)} && Boolean(document.querySelector('[role="dialog"] section[aria-label="Etiquetas"]'))`), `modal de ${id}`)
  await sleep(SETTLE_MS)
}
const MODAL_TAGS = `document.querySelector('[role="dialog"] section[aria-label="Etiquetas"]')`
const modalPills = () => evaluate(`[...${MODAL_TAGS}.querySelectorAll(':scope > span')].map((s) => s.textContent.replace('×', '').trim())`)
const modalAddButton = `[...${MODAL_TAGS}.querySelectorAll('button')].find((b) => b.textContent.trim() === '+ etiqueta')`
const newTagInput = `document.querySelector('[role="dialog"] input[aria-label="Nova etiqueta"]')`
const suggestionLabels = () => evaluate(`[...document.querySelectorAll('[role="dialog"] section[aria-label="Etiquetas"] + div button')].map((b) => b.textContent.trim())`)
const modalFocusInside = () => evaluate(`Boolean(document.querySelector('[role="dialog"]')?.contains(document.activeElement))`)

async function typeTag(text) {
  await clickElement(newTagInput)
  await evaluate(`${newTagInput}.focus()`)
  await send('Input.insertText', { text })
  await sleep(120)
  await press('Enter')
  await sleep(SETTLE_MS)
}

async function pb4() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA, projectB } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const seeded = [
    ['E-1', {}], ['E-2', { tags: ['bug', 'ui'] }], ['E-3', { tags: ['bug', 'backend', 'minha etiqueta'] }], ['E-4', {}],
    ['E-5', { tags: [STRANGE_TAG] }], ['E-6', { tags: OLD_TAGS }], ['E-7', { tags: ['minha etiqueta'] }],
    ['E-8', { title: 'Título longo '.repeat(6), tags: ['bug', 'urgente', 'ui', 'backend', 'ideia', 'dívida técnica longa', 'pedido de cliente'] }],
    ['E-9', { feature: 'Feat X', tags: ['bug'] }], ['E-10', { feature: 'Feat Y', tags: ['bug'] }], ['E-11', { column: 'Ready', tags: ['pronta'] }],
    ['ERR-1', { tags: ['erro-tag'] }],
  ]
  const rejected = []
  for (const [id, extra] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
  }
  await seedItem(projectB.id, item('B-1', { tags: ['so-no-b'] }))
  await seedItem(projectB.id, item('B-2', { tags: ['ui'] }))
  verify('semeadura: itens aceitos (inclui etiqueta fora do padrão "XYZ  Estranha")', rejected.length === 0, rejected)
  const db = new DatabaseSync(kit.dbPath)
  try {
    db.exec(`UPDATE backlog_items SET tasks = '${BROKEN_JSON}' WHERE id = 'ERR-1'`)
  } finally {
    db.close()
  }
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')
  const backlogStore = STORE('backlog')

  // crit 4: as 7 antigas mantêm rótulo e cor; cabeçalho à direita
  let view = await headerPills('E-6')
  verify('crit 4: as 7 etiquetas antigas mantêm rótulo (interface, dívida técnica, pedido de cliente…) e cor do texto (danger, warn-text, feature-blue, feature-green, feature-purple, muted, client)', JSON.stringify(view.pills.map((p) => p.text)) === JSON.stringify(OLD_TAG_LABELS) && view.pills.every((pill, index) => pill.color === `var(--color-${OLD_TAG_TEXT_COLORS[index]})`), view.pills)
  verify('crit 2: card normal — etiquetas no CABEÇALHO (lista dentro do header, nenhuma lista no corpo), à direita (colada na borda do card)', view.headerLists === 1 && view.bodyLists === 0 && view.ulRightGap <= 20, { headerLists: view.headerLists, bodyLists: view.bodyLists, ulRightGap: view.ulRightGap })
  await screenshot('card-normal')
  view = await headerPills('E-5')
  verify('falha: etiqueta antiga fora do padrão no banco ("XYZ  Estranha") aparece como está, sem normalizar', view.pills.length === 1 && view.pills[0].text === STRANGE_TAG && (await tagsOf('E-5'))[0] === STRANGE_TAG, { pills: view.pills, store: await tagsOf('E-5') })

  // crit 1: criar etiqueta livre pelo modal
  await openItem('E-1')
  await clickElement(modalAddButton)
  await sleep(SETTLE_MS)
  const suggestions = await suggestionLabels()
  const required = ['+ bug', '+ urgente', '+ interface', '+ backend', '+ ideia', '+ dívida técnica', '+ pedido de cliente', '+ minha etiqueta', `+ ${STRANGE_TAG}`, '+ pronta']
  verify('crit 1: "+ etiqueta" abre as sugestões (as 7 padrão + as já usadas no projeto, sem repetir as do item) e o campo "Nova etiqueta"', required.every((label) => suggestions.includes(label)) && (await evaluate(`Boolean(${newTagInput})`)), { suggestions })
  await screenshot('modal-sugestoes')
  await typeTag('  Meu   Tema  X ')
  verify('crit 1: Enter cria "  Meu   Tema  X " como "meu tema x" (aparado, minúsculas, espaços repetidos), o campo limpa e o item grava', JSON.stringify(await tagsOf('E-1')) === '["meu tema x"]' && JSON.stringify(await modalPills()) === '["meu tema x"]' && (await evaluate(`${newTagInput}.value`)) === '', { store: await tagsOf('E-1'), pills: await modalPills(), input: await evaluate(`${newTagInput}.value`) })
  verify('falha: foco volta ao diálogo depois de adicionar', await modalFocusInside(), await evaluate('document.activeElement?.tagName'))
  await typeTag('MEU TEMA X')
  verify('crit 1: duplicata com outra caixa ("MEU TEMA X") não entra', JSON.stringify(await tagsOf('E-1')) === '["meu tema x"]', await tagsOf('E-1'))
  await typeTag('    ')
  await typeTag('')
  verify('crit 1: só espaços e vazio não entram', JSON.stringify(await tagsOf('E-1')) === '["meu tema x"]', await tagsOf('E-1'))
  const exact = 'a'.repeat(TAG_LIMIT)
  await typeTag(exact)
  verify(`crit 1: exatamente ${TAG_LIMIT} caracteres entra`, (await tagsOf('E-1')).includes(exact), await tagsOf('E-1'))
  await typeTag('b'.repeat(TAG_LIMIT + 1))
  const afterLong = await tagsOf('E-1')
  verify(`crit 1: 25 caracteres digitados — o campo limita a ${TAG_LIMIT} (maxlength) e nenhuma etiqueta passa de ${TAG_LIMIT}`, afterLong.every((tag) => tag.length <= TAG_LIMIT) && !afterLong.includes('b'.repeat(TAG_LIMIT + 1)), afterLong)
  await evaluate(`${backlogStore}.addTags('E-1', ['c'.repeat(${TAG_LIMIT + 1})])`)
  await sleep(SETTLE_MS)
  verify(`crit 1: 25 caracteres direto na store (addTags) são recusados`, !(await tagsOf('E-1')).some((tag) => tag.startsWith('c')), await tagsOf('E-1'))
  // lote com repetidas, vazias e caixas diferentes
  await evaluate(`${backlogStore}.addTags('E-1', ['Lote', 'lote', '  LOTE  ', '', '   ', 'Outro  Lote'])`)
  await sleep(SETTLE_MS)
  const batch = await tagsOf('E-1')
  verify('crit 1: addTags em lote normaliza, descarta vazias e repetidas ("lote", "outro lote" uma vez cada)', batch.filter((tag) => tag === 'lote').length === 1 && batch.includes('outro lote') && !batch.includes('') && batch.length === new Set(batch).size, batch)
  // sugestões sem as que o item já tem; sugestão cria
  const after = await suggestionLabels()
  await clickElement(`[...document.querySelectorAll('[role="dialog"] section[aria-label="Etiquetas"] + div button')].find((b) => b.textContent.trim() === '+ bug')`)
  await sleep(SETTLE_MS)
  verify('crit 1: clicar numa sugestão ("+ bug") adiciona e ela sai da lista de sugestões; sugestões nunca repetem as que o item já tem', (await tagsOf('E-1')).includes('bug') && !(await suggestionLabels()).includes('+ bug') && after.every((label) => !batch.includes(label.slice(2))), { tags: await tagsOf('E-1'), had: batch })
  // remover
  const beforeRemove = await tagsOf('E-1')
  await clickElement(`${MODAL_TAGS}.querySelector('button[aria-label="Remover bug"]')`)
  await sleep(SETTLE_MS)
  verify('crit 1: o "×" da pílula remove a etiqueta e o foco continua no diálogo', JSON.stringify(await tagsOf('E-1')) === JSON.stringify(beforeRemove.filter((tag) => tag !== 'bug')) && (await modalFocusInside()), { tags: await tagsOf('E-1') })
  await evaluate(`${backlogStore}.removeTag('E-1', 'nao-existe')`)
  verify('falha: removeTag de etiqueta que o item não tem não muda nada', JSON.stringify(await tagsOf('E-1')) === JSON.stringify(beforeRemove.filter((tag) => tag !== 'bug')), await tagsOf('E-1'))
  await closeModal()

  // crit 2: persiste depois de recarregar e reabrir o modal
  const beforeReload = await tagsOf('E-1')
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga')
  verify('crit 2: as etiquetas criadas persistem depois de recarregar do banco', JSON.stringify(await tagsOf('E-1')) === JSON.stringify(beforeReload), { antes: beforeReload, depois: await tagsOf('E-1') })
  view = await headerPills('E-1')
  verify('crit 2: a etiqueta criada aparece no cabeçalho do card ("meu tema x") com cor derivada do texto', view.pills.some((pill) => pill.text === 'meu tema x' && pill.color === `var(--color-${freeColorOf('meu tema x')})`), view.pills)
  await openItem('E-1')
  verify('crit 1 (reabrir): modal reaberto mostra as pílulas gravadas, com o painel de sugestões fechado e o campo vazio', JSON.stringify(await modalPills()) === JSON.stringify(beforeReload) && (await evaluate(`${newTagInput}`)) === null, { pills: await modalPills() })
  await clickElement(modalAddButton)
  await sleep(SETTLE_MS)
  await evaluate(`${newTagInput}.focus()`)
  await send('Input.insertText', { text: 'rascunho' })
  await closeModal()
  await openItem('E-1')
  await clickElement(modalAddButton)
  await sleep(SETTLE_MS)
  verify('falha: o texto digitado e não confirmado não sobra ao reabrir o modal (campo vazio)', (await evaluate(`${newTagInput}.value`)) === '', await evaluate(`${newTagInput}.value`))
  await closeModal()

  // crit 4: mesma etiqueta nova, mesma cor
  const sameA = (await headerPills('E-3')).pills.find((p) => p.text === 'minha etiqueta')
  const sameB = (await headerPills('E-7')).pills.find((p) => p.text === 'minha etiqueta')
  verify('falha: dois itens com a mesma etiqueta nova ("minha etiqueta") têm a mesma cor, derivada do texto', sameA && sameB && sameA.color === sameB.color && sameA.color === `var(--color-${freeColorOf('minha etiqueta')})`, { a: sameA, b: sameB })

  // texto longo e muitas etiquetas
  view = await headerPills('E-8')
  verify('falha: título longo com 7 etiquetas (uma longa) quebra dentro do card, sem estourar', view.overflow === false && view.pills.length === 7, { overflow: view.overflow, pills: view.pills.length })
  await screenshot('card-muitas-etiquetas')

  // filtro
  const allTags = [...new Set((await evaluate(`${backlogStore}.items.flatMap((entry) => entry.tags)`)))].sort((a, b) => a.localeCompare(b, 'pt-BR'))
  let filter = await filterState()
  verify('crit 3: o filtro lista EXATAMENTE as etiquetas presentes nos itens do projeto, em ordem alfabética pt-BR, habilitadas (rótulo do card: interface, dívida técnica…)', filter.exists && !filter.disabled && JSON.stringify(filter.tags) === JSON.stringify(allTags.map((tag) => ({ ui: 'interface', divida: 'dívida técnica', cliente: 'pedido de cliente' })[tag] ?? tag)), { filtro: filter.tags, esperado: allTags })
  await screenshot('filtro')
  await clickElement(filterButton('bug'))
  await sleep(SETTLE_MS)
  filter = await filterState()
  const withBug = await evaluate(`${backlogStore}.items.filter((entry) => entry.tags.includes('bug')).map((entry) => entry.id).sort()`)
  verify('crit 3: clicar em "bug" ativa (aria-pressed) e mostra só os itens com a etiqueta', JSON.stringify(filter.pressed) === '["bug"]' && JSON.stringify([...(await visibleIds())].sort()) === JSON.stringify(withBug), { pressed: filter.pressed, visiveis: await visibleIds(), esperado: withBug })
  await clickElement(filterButton('backend'))
  await sleep(SETTLE_MS)
  filter = await filterState()
  const withBackend = await evaluate(`${backlogStore}.items.filter((entry) => entry.tags.includes('backend')).map((entry) => entry.id).sort()`)
  verify('crit 3: alterna uma por vez — clicar em "backend" desliga "bug" e mostra só os de backend', JSON.stringify(filter.pressed) === '["backend"]' && JSON.stringify([...(await visibleIds())].sort()) === JSON.stringify(withBackend), { pressed: filter.pressed, visiveis: await visibleIds() })
  await clickElement(filterButton('backend'))
  await sleep(SETTLE_MS)
  filter = await filterState()
  verify('crit 3: clicar na ativa desliga o filtro e todos os itens voltam', filter.pressed.length === 0 && (await visibleIds()).length === seeded.length, { pressed: filter.pressed, visiveis: (await visibleIds()).length })
  // combina com o filtro de feature
  await evaluate(`(() => {
    let component = ${GRID}?.__vueParentComponent
    while (component && component.setupState?.featureFilter === undefined) component = component.parent
    component.setupState.featureFilter = 'Feat X'
  })()`)
  await clickElement(filterButton('bug'))
  await sleep(SETTLE_MS)
  verify('crit 3: combina com o filtro de feature (E lógico): feature "Feat X" + "bug" → só E-9 (E-10 é bug de outra feature)', JSON.stringify(await visibleIds()) === '["E-9"]', await visibleIds())
  await evaluate(`(() => { let component = ${GRID}?.__vueParentComponent; while (component && component.setupState?.featureFilter === undefined) component = component.parent; component.setupState.featureFilter = ${JSON.stringify(ALL_FEATURES)} })()`)
  await clickElement(filterButton('bug'))
  await sleep(SETTLE_MS)
  // a etiqueta some do projeto
  await clickElement(filterButton('pronta'))
  await sleep(SETTLE_MS)
  const onlyReady = await visibleIds()
  await evaluate(`${backlogStore}.removeTag('E-11', 'pronta')`)
  await sleep(SETTLE_MS)
  filter = await filterState()
  verify('crit 3: quando a etiqueta ativa deixa de existir nos itens ("pronta" removida do único item) o filtro zera, a etiqueta some da lista e todos os itens voltam', JSON.stringify(onlyReady) === '["E-11"]' && !filter.tags.includes('pronta') && filter.pressed.length === 0 && (await visibleIds()).length === seeded.length, { antes: onlyReady, filtro: filter.tags.includes('pronta'), pressed: filter.pressed, visiveis: (await visibleIds()).length })
  // trocar de projeto com etiqueta ativa
  await clickElement(filterButton('interface'))
  await sleep(SETTLE_MS)
  await selectProject(projectB.id)
  await reloadBacklog(projectB.id)
  await waitUntilTrue(async () => (await allCards()).includes('B-1'), 'projeto B')
  filter = await filterState()
  verify('crit 3: trocar de projeto com etiqueta ativa zera o filtro mesmo com a etiqueta ativa ("ui") também presente no projeto B, e lista só as etiquetas de B (ordenadas pela chave: "so-no-b" antes de "ui"/"interface")', filter.pressed.length === 0 && JSON.stringify(filter.tags) === '["so-no-b","interface"]' && (await visibleIds()).length === 2, { filtro: filter, visiveis: await visibleIds() })
  await evaluate(`${backlogStore}.removeTag('B-1', 'so-no-b'); ${backlogStore}.removeTag('B-2', 'ui')`)
  await sleep(SETTLE_MS)
  verify('crit 3: sem nenhuma etiqueta nos itens o grupo de filtro some', (await filterState()).exists === false, await filterState())
  await selectProject(projectA.id)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).includes('E-1'), 'projeto A de volta')
  verify('crit 3: voltando ao projeto A o filtro começa sem etiqueta ativa', (await filterState()).pressed.length === 0, await filterState())

  // crit 5: etiqueta não muda fluxo
  const before5 = JSON.stringify(await evaluate(`(() => { const e = ${backlogStore}.items.find((x) => x.id === 'E-4'); return { column: e.column ?? null, state: e.state, feature: e.feature ?? null } })()`))
  const columnBefore = await cardInfo('E-4')
  await evaluate(`${backlogStore}.addTags('E-4', ['bug', 'urgente'])`)
  await sleep(SETTLE_MS)
  const columnAfter = await cardInfo('E-4')
  const after5 = JSON.stringify(await evaluate(`(() => { const e = ${backlogStore}.items.find((x) => x.id === 'E-4'); return { column: e.column ?? null, state: e.state, feature: e.feature ?? null } })()`))
  verify('crit 5: etiquetar não muda coluna, estado, chip nem ação do card', before5 === after5 && columnBefore.column === columnAfter.column && JSON.stringify(footerChipAndButtons(columnBefore)) === JSON.stringify(footerChipAndButtons(columnAfter)), { antes: columnBefore.column, depois: columnAfter.column })

  // item com erro
  const errBefore = await tagsOf('ERR-1')
  await evaluate(`${backlogStore}.addTags('ERR-1', ['nova']); ${backlogStore}.removeTag('ERR-1', 'erro-tag')`)
  await sleep(SETTLE_MS)
  const errCard = await evaluate(`${cardLabel('ERR-1')}?.innerText ?? ''`)
  verify('falha: item com erro de leitura não edita etiquetas (addTags e removeTag são no-op) e não abre o modal', JSON.stringify(await tagsOf('ERR-1')) === JSON.stringify(errBefore) && errCard.includes('Erro ao ler este item'), { antes: errBefore, depois: await tagsOf('ERR-1') })

  // adição e remoção rápidas: a gravação segue a ordem
  await evaluate(`(() => { const b = ${backlogStore}; for (let i = 0; i < 6; i += 1) { b.addTags('E-2', ['rapida']); b.removeTag('E-2', 'rapida') } b.addTags('E-2', ['final']) })()`)
  await sleep(SETTLE_MS * 4)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga depois das rápidas')
  verify('falha: 6 ciclos rápidos de adicionar/remover e uma adição final gravam em ordem: o banco termina com ["bug","ui","final"]', JSON.stringify(await tagsOf('E-2')) === '["bug","ui","final"]', await tagsOf('E-2'))

  // compacta: pontos ao lado do chip; sem ul sem etiqueta
  const previousDensity = await setDensity('compacta')
  await sleep(SETTLE_MS)
  view = await headerPills('E-6')
  verify('crit 2: card compacto — 7 pontos ao lado do chip, no cabeçalho, com o rótulo no title; nenhuma pílula', view.pills.length === 0 && view.chipInHeader === true && JSON.stringify(view.dots.map((d) => d.title)) === JSON.stringify(OLD_TAG_LABELS) && view.dots.every((dot, index) => dot.color === `var(--color-${OLD_TAG_COLORS[index]})` && dot.text === ''), view)
  const emptyItem = await seedItem(projectA.id, item('E-12'))
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).includes('E-12'), 'E-12')
  const noTags = await headerPills('E-12')
  verify('crit 2: compacto sem etiqueta não renderiza o <ul> de pontos', emptyItem === null && noTags.dots.length === 0 && noTags.headerLists === 0, { emptyItem, noTags: { dots: noTags.dots.length, lists: noTags.headerLists } })
  await screenshot('card-compacto')
  await setDensity(previousDensity)
  await sleep(SETTLE_MS)
  verify('crit 2 (volta): densidade normal devolve as pílulas', (await headerPills('E-6')).pills.length === 7, (await headerPills('E-6')).pills.length)
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ PB-5

const OTHER = 'Outro…'
const LEADER_QUESTIONS_TITLE = 'Perguntas de Ember · triagem'
const SCRIPT_OK = (tag) => ({ context: `Contexto ${tag}`, files: [`src/${tag}.ts`, `src/${tag}.test.ts`], steps: [`Passo 1 ${tag}`, `Passo 2 ${tag}`], done: [`npm test ${tag}`, 'npm run lint'], limits: ['não mexer no banco', 'sem novas dependências'] })
const SCRIPT_INVALID = { context: '', files: [], steps: ['só um'], done: [], limits: [] }
const LONG_ANSWER = 'resposta muito longa '.repeat(40)
const EXPLANATION_START = 'Cada micro-tarefa vem com um roteiro fechado'

const modalDialog = `document.querySelector('[role="dialog"]')`
const modalText = () => evaluate(`${modalDialog}?.innerText.replace(/\\s+/g, ' ') ?? ''`)
const questionState = (index) =>
  evaluate(`(() => {
    const section = [...${modalDialog}.querySelectorAll('section')].find((s) => s.querySelector(':scope > h3')?.textContent.includes('Perguntas'))
    const block = section?.children[${index + 1}]
    if (!block) return null
    const chips = [...block.querySelectorAll('button')].map((b) => ({ label: b.textContent.trim(), pressed: b.getAttribute('aria-pressed') === 'true' }))
    const input = block.querySelector('input[aria-label="Sua resposta"]')
    return { chips, pressed: chips.filter((c) => c.pressed).map((c) => c.label), input: input ? { value: input.value, placeholder: input.placeholder } : null }
  })()`)
const storedAnswer = (itemId, questionId) => evaluate(`${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(itemId)}).questions.find((q) => q.id === ${JSON.stringify(questionId)}).selected ?? null`)
const questionChip = (index, label) => `[...${modalDialog}.querySelectorAll('section')].find((s) => s.querySelector(':scope > h3')?.textContent.includes('Perguntas')).children[${index + 1}].querySelectorAll('button')`
const clickQuestionChip = (index, label) => clickElement(`[...${questionChip(index)}].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`)
const answerInput = (index) => `[...${modalDialog}.querySelectorAll('section')].find((s) => s.querySelector(':scope > h3')?.textContent.includes('Perguntas')).children[${index + 1}].querySelector('input[aria-label="Sua resposta"]')`

async function typeAnswer(index, text, commit) {
  await clickElement(answerInput(index))
  await evaluate(`(() => { const el = ${answerInput(index)}; el.focus(); el.select() })()`)
  await press('Backspace')
  if (text !== '') await send('Input.insertText', { text })
  await sleep(120)
  if (commit === 'enter') await press('Enter')
  else if (commit === 'blur') await evaluate(`${answerInput(index)}.blur()`)
  await sleep(SETTLE_MS)
}

const microRows = () =>
  evaluate(`(() => {
    const section = [...${modalDialog}.querySelectorAll('section')].find((s) => s.querySelector('h3')?.textContent.trim() === 'Desdobramento')
    if (!section) return null
    const summary = section.querySelector(':scope > div > span')?.textContent.trim() ?? null
    const rows = [...section.querySelectorAll('button')].map((row) => {
      const portrait = row.querySelector('svg[role="img"]')
      const chip = row.querySelector('span.rounded-chip')
      const box = portrait?.getBoundingClientRect()
      return {
        text: row.innerText.replace(/\\s+/g, ' ').trim(),
        id: row.querySelector('span.font-mono')?.textContent.trim() ?? null,
        portrait: portrait?.getAttribute('aria-label') ?? null,
        portraitSize: box ? [Math.round(box.width), Math.round(box.height)] : null,
        portraitArt: portrait ? portrait.querySelector('g')?.innerHTML.length > 0 : false,
        chip: chip ? { text: chip.textContent.trim(), cls: chip.className } : null,
      }
    })
    const explanation = [...section.querySelectorAll(':scope > p')].map((p) => p.textContent.trim()).find((t) => t.startsWith(${JSON.stringify(EXPLANATION_START)})) ?? null
    return { summary, rows, explanation, scripts: [...section.querySelectorAll('b')].map((b) => b.textContent.trim()).filter((t) => t.startsWith('Roteiro para')) }
  })()`)

async function pb5() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason))); window.__consoleErrors = []; const original = console.error.bind(console); console.error = (...args) => { window.__consoleErrors.push(args.map(String).join(' ')); original(...args) }`)
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const questions = () => [
    { id: 'q1', text: 'Qual gateway?', options: ['Stripe', 'Pagar.me'] },
    { id: 'q2', text: 'Qual prazo?', options: ['1 semana', '2 semanas'] },
  ]
  const microTasks = [
    { id: 'MT-1', title: 'Validar CPF no formulário', who: 'vexa', model: 'haiku', status: 'feito', script: SCRIPT_OK('cpf'), returned: ['faltou validar o dígito verificador'], learned: ['usar a lib zod do projeto'] },
    { id: 'MT-2', title: 'Chamar a API do Pix', who: 'xyz-desconhecido', model: 'sonnet', status: 'em andamento', script: SCRIPT_OK('pix') },
    { id: 'MT-3', title: 'Roteiro inválido escondido', who: 'ember', model: 'haiku', status: 'proposta', script: SCRIPT_INVALID },
    { id: 'MT-4', title: 'Revisar o webhook', who: 'oracle', model: 'haiku', status: 'em revisão', script: SCRIPT_OK('hook'), returned: [], learned: [] },
    { id: 'MT-5', title: 'Pronta para rodar', who: 'bia', model: 'opus', status: 'ready', script: SCRIPT_OK('run') },
  ]
  const seeded = [
    ['F-1', { type: 'feature', feature: 'Pagamento via Pix', state: 'triagem', questions: questions(), title: 'Feature em triagem' }],
    ['F-3', { type: 'feature', feature: 'Painel administrativo', state: 'triagem', questions: questions(), title: 'Outra feature em triagem' }],
    ['F-2', { type: 'feature', feature: 'Pagamento via Pix', title: 'Feature desdobrada', micro: microTasks }],
    ['F-4', { type: 'feature', feature: 'Feature fora das quatro', title: 'Feature de cor padrão' }],
    ['T-1', { type: 'task', title: 'Tarefa sem feature' }],
    ['T-2', { type: 'task', feature: 'Checkout', title: 'Tarefa com feature' }],
    ['F-5', { type: 'feature', title: 'Feature sem nome de feature' }],
  ]
  const rejected = []
  for (const [id, extra] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
  }
  verify('semeadura: itens (features com perguntas e com 5 micro-tarefas, uma com roteiro inválido) aceitos', rejected.length === 0, rejected)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')
  const backlogStore = STORE('backlog')

  // crit 3: cabeçalho
  await openItem('F-1')
  const header = () => evaluate(`(() => { const h = ${modalDialog}.querySelector('header'); return { text: h.innerText.replace(/\\s+/g, ' ').trim(), badge: [...h.querySelectorAll('span')].some((s) => s.textContent.trim() === 'feature' && s.className.includes('rounded-chip')), dot: h.querySelector('span.size-2')?.style.backgroundColor ?? null, name: [...h.querySelectorAll('span.inline-flex')].map((s) => s.textContent.trim()).find((t) => t && !['feature'].includes(t) && t === t) ?? null } })()`)
  let head = await header()
  verify('crit 3: cabeçalho da feature mostra a marca "feature", o nome "Pagamento via Pix" e a bolinha na cor da feature (feature-blue)', head.badge && head.text.includes('F-1') && head.text.includes('feature') && head.text.includes('Pagamento via Pix') && head.dot === 'var(--color-feature-blue)', head)
  await screenshot('modal-feature-triagem')
  await closeModal()
  await openItem('F-4')
  head = await header()
  verify('crit 3: feature com nome fora das quatro usa a cor padrão (bolinha presente, nome mostrado)', head.badge && head.text.includes('Feature fora das quatro') && head.dot !== null, head)
  await closeModal()
  await openItem('T-1')
  head = await header()
  verify('falha: item que não é feature e sem feature → sem marca "feature" e sem bolinha', !head.badge && head.dot === null, head)
  await closeModal()
  await openItem('T-2')
  head = await header()
  verify('falha: tarefa com feature mostra o nome e a bolinha, mas não a marca "feature"', !head.badge && head.text.includes('Checkout') && head.dot !== null, head)
  await closeModal()
  await openItem('F-5')
  head = await header()
  verify('falha: feature sem nome de feature mostra só a marca (sem nome nem bolinha)', head.badge && head.dot === null, head)
  await closeModal()

  // crit 1: perguntas e "Outro…"
  await openItem('F-1')
  verify(`crit 1: o título das perguntas é "${LEADER_QUESTIONS_TITLE}" (o nome da líder vem do app, não fixo no texto)`, (await modalText()).includes(LEADER_QUESTIONS_TITLE) && !(await modalText()).includes('Perguntas da triagem'), (await modalText()).slice(0, 200))
  let q1 = await questionState(0)
  verify('crit 1: cada pergunta tem as opções e o chip "Outro…"; nenhum campo antes de escolher "Outro…"', JSON.stringify(q1.chips.map((c) => c.label)) === JSON.stringify(['Stripe', 'Pagar.me', OTHER]) && q1.input === null && q1.pressed.length === 0, q1)
  await clickQuestionChip(0, OTHER)
  await sleep(SETTLE_MS)
  q1 = await questionState(0)
  verify('crit 1: "Outro…" marca o chip, grava "Outro…" e abre o campo "Sua resposta" (placeholder "Escreva sua resposta para a Ember"), vazio', JSON.stringify(q1.pressed) === `["${OTHER}"]` && q1.input?.value === '' && q1.input.placeholder === 'Escreva sua resposta para a Ember' && (await storedAnswer('F-1', 'q1')) === OTHER, { q1, stored: await storedAnswer('F-1', 'q1') })
  await screenshot('modal-outro')
  await typeAnswer(0, 'Mercado Pago', 'enter')
  q1 = await questionState(0)
  verify('crit 1: digitar e confirmar com Enter grava o TEXTO em `selected`; o chip "Outro…" continua marcado e o campo mostra o texto', (await storedAnswer('F-1', 'q1')) === 'Mercado Pago' && JSON.stringify(q1.pressed) === `["${OTHER}"]` && q1.input?.value === 'Mercado Pago', { stored: await storedAnswer('F-1', 'q1'), q1 })
  // texto vazio / só espaços não grava
  await typeAnswer(0, '    ', 'enter')
  verify('crit 1: texto só com espaços não grava (selected continua "Mercado Pago")', (await storedAnswer('F-1', 'q1')) === 'Mercado Pago', await storedAnswer('F-1', 'q1'))
  await typeAnswer(0, '', 'blur')
  verify('falha: apagar o texto e sair do campo não limpa a resposta (comportamento aceito pela nota: continua "Mercado Pago")', (await storedAnswer('F-1', 'q1')) === 'Mercado Pago', await storedAnswer('F-1', 'q1'))
  // confirmar saindo do campo (blur)
  await typeAnswer(0, 'Adyen', 'blur')
  verify('crit 1: sair do campo (blur/change) também grava ("Adyen")', (await storedAnswer('F-1', 'q1')) === 'Adyen', await storedAnswer('F-1', 'q1'))
  // texto 1 caractere
  await typeAnswer(0, 'x', 'enter')
  verify('falha: texto de 1 caractere grava', (await storedAnswer('F-1', 'q1')) === 'x', await storedAnswer('F-1', 'q1'))
  // texto longo
  await typeAnswer(0, LONG_ANSWER, 'enter')
  const overflow = await evaluate(`(() => { const d = ${modalDialog}; return { scrollW: d.scrollWidth, clientW: d.clientWidth } })()`)
  verify('falha: texto de 800 caracteres grava inteiro e o modal não ganha rolagem horizontal', (await storedAnswer('F-1', 'q1')) === LONG_ANSWER.trim() && overflow.scrollW <= overflow.clientW + 1, { length: (await storedAnswer('F-1', 'q1'))?.length, overflow })
  // igual a uma opção
  await typeAnswer(0, 'Stripe', 'enter')
  q1 = await questionState(0)
  verify('crit 1: texto igual a uma opção ("Stripe") vira essa opção: o campo some e o chip "Stripe" marca', (await storedAnswer('F-1', 'q1')) === 'Stripe' && q1.input === null && JSON.stringify(q1.pressed) === '["Stripe"]', { stored: await storedAnswer('F-1', 'q1'), q1 })
  // duas perguntas, cada uma com o seu campo; clicar em Outro duas vezes
  await clickQuestionChip(0, OTHER)
  await sleep(SETTLE_MS)
  await typeAnswer(0, 'Resposta da pergunta 1', 'enter')
  await clickQuestionChip(1, OTHER)
  await sleep(SETTLE_MS)
  await typeAnswer(1, 'Resposta da pergunta 2', 'enter')
  const both = [await questionState(0), await questionState(1)]
  verify('falha: duas perguntas na mesma feature, cada uma com o seu campo e a sua resposta', both[0].input?.value === 'Resposta da pergunta 1' && both[1].input?.value === 'Resposta da pergunta 2' && (await storedAnswer('F-1', 'q1')) === 'Resposta da pergunta 1' && (await storedAnswer('F-1', 'q2')) === 'Resposta da pergunta 2', { q1: both[0].input, q2: both[1].input })
  // "foo" em Outro, confirmar, clicar em Outro de novo: o campo ganha o foco e o texto continua (campo e banco); recarregar o app mantém
  await typeAnswer(1, 'foo', 'enter')
  verify('reteste: "foo" confirmado em Outro grava o texto', (await storedAnswer('F-1', 'q2')) === 'foo', await storedAnswer('F-1', 'q2'))
  await clickQuestionChip(1, OTHER)
  await sleep(SETTLE_MS)
  const twice = await questionState(1)
  const focusOnField = await evaluate(`document.activeElement === ${answerInput(1)}`)
  verify('reteste: clicar em "Outro…" de novo leva o foco ao campo, o texto "foo" continua no campo e no banco (não vira "Outro…") e o chip segue marcado', focusOnField && twice.input?.value === 'foo' && (await storedAnswer('F-1', 'q2')) === 'foo' && JSON.stringify(twice.pressed) === `["${OTHER}"]`, { focusOnField, input: twice.input?.value, stored: await storedAnswer('F-1', 'q2'), pressed: twice.pressed })
  await closeModal()
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga do banco (foo)')
  verify('reteste: recarregar do banco mantém "foo" gravado', (await storedAnswer('F-1', 'q2')) === 'foo', await storedAnswer('F-1', 'q2'))
  const errorsBeforeReload = await evaluate('[...(window.__errs ?? []), ...(window.__consoleErrors ?? [])]')
  await send('Page.reload')
  await sleep(1500)
  await cdp.waitForAppMount()
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason))); window.__consoleErrors = []; const original = console.error.bind(console); console.error = (...args) => { window.__consoleErrors.push(args.map(String).join(' ')); original(...args) }`)
  await openBacklog()
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões depois de recarregar o app')
  await openItem('F-1')
  const afterAppReload = await questionState(1)
  verify('reteste: recarregar o APP (reload da página) mantém "foo" no campo, com o chip "Outro…" marcado', afterAppReload.input?.value === 'foo' && JSON.stringify(afterAppReload.pressed) === `["${OTHER}"]` && (await storedAnswer('F-1', 'q2')) === 'foo', { input: afterAppReload.input?.value, pressed: afterAppReload.pressed, stored: await storedAnswer('F-1', 'q2') })
  await typeAnswer(1, 'Resposta final 2', 'enter')
  // persistência: reabrir e recarregar do banco
  await closeModal()
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga')
  await openItem('F-1')
  const reopened = [await questionState(0), await questionState(1)]
  verify('crit 1: reabrir e recarregar do banco mostra os textos nos campos e o chip "Outro…" marcado nas duas perguntas', reopened[0].input?.value === 'Resposta da pergunta 1' && reopened[1].input?.value === 'Resposta final 2' && reopened.every((q) => JSON.stringify(q.pressed) === `["${OTHER}"]`), reopened.map((q) => ({ input: q.input?.value, pressed: q.pressed })))
  // rascunho descartado ao abrir outro item
  await evaluate(`${answerInput(0)}.focus()`)
  await send('Input.insertText', { text: ' rascunho não confirmado' })
  await sleep(150)
  const draftShown = await evaluate(`${answerInput(0)}.value`)
  await evaluate(`${backlogStore}.open('F-3')`)
  await sleep(SETTLE_MS)
  await evaluate(`${backlogStore}.open('F-1')`)
  await sleep(SETTLE_MS)
  const afterDraft = await questionState(0)
  verify('crit 1 / falha: o rascunho digitado e não confirmado é descartado ao abrir outro item (volta ao texto gravado) e nada foi gravado', draftShown.includes('rascunho') && afterDraft.input?.value === 'Resposta da pergunta 1' && (await storedAnswer('F-1', 'q1')) === 'Resposta da pergunta 1', { draftShown, depois: afterDraft.input?.value })
  // Esc e Tab no campo
  await evaluate(`${answerInput(0)}.focus()`)
  for (let step = 0; step < 14; step += 1) await pressTab()
  verify('falha: Tab repetido a partir do campo "Sua resposta" não escapa do diálogo', await evaluate(`${modalDialog}.contains(document.activeElement)`), await evaluate('document.activeElement?.tagName'))
  await evaluate(`${answerInput(0)}.focus()`)
  await press('Escape')
  await sleep(SETTLE_MS)
  verify('falha: Esc dentro do campo fecha o modal', (await evaluate(`${backlogStore}.openId`)) === null, await evaluate(`${backlogStore}.openId`))

  // crit 2: desdobramento
  await openItem('F-2')
  let micro = await microRows()
  verify('crit 2: o resumo do desdobramento é "4 micro-tarefas · 1 feitas" (5 micro-tarefas semeadas, o roteiro inválido MT-3 fica de fora; MT-1 é a única feita)', micro?.summary === '4 micro-tarefas · 1 feitas', micro?.summary)
  verify('falha: a micro-tarefa com roteiro inválido (MT-3) continua escondida; as visíveis são MT-1, MT-2, MT-4 e MT-5', micro && !micro.rows.some((row) => row.id === 'MT-3') && micro.rows.map((row) => row.id).join() === 'MT-1,MT-2,MT-4,MT-5', micro?.rows.map((row) => row.id))
  await screenshot('modal-desdobramento')
  const rowOf = (id) => micro.rows.find((row) => row.id === id)
  verify('crit 2: cada linha mostra id (mono), título, retrato de 20 px do executor, modelo e chip de status', micro.rows.every((row) => row.id && row.portrait?.startsWith('Avatar de ') && row.portraitSize?.join() === '20,20' && row.portraitArt && row.chip?.text) && rowOf('MT-1').text.includes('Validar CPF no formulário') && rowOf('MT-1').text.includes('haiku') && rowOf('MT-1').portrait === 'Avatar de Vexa', micro.rows.map((row) => ({ id: row.id, portrait: row.portrait, size: row.portraitSize, chip: row.chip?.text })))
  const chipKind = (row) => (row.chip.cls.includes('text-ok') ? 'trabalhando' : row.chip.cls.includes('text-warn-text') ? 'precisa de você' : row.chip.cls.includes('text-accent') ? 'lote' : 'outro')
  verify('crit 2: o chip de status é colorido pelo status (feito→ok; em revisão→warn; em andamento e ready→accent)', chipKind(rowOf('MT-1')) === 'trabalhando' && chipKind(rowOf('MT-4')) === 'precisa de você' && chipKind(rowOf('MT-2')) === 'lote' && chipKind(rowOf('MT-5')) === 'lote' && rowOf('MT-1').chip.text === 'feito' && rowOf('MT-4').chip.text === 'em revisão', micro.rows.map((row) => [row.id, row.chip.text, chipKind(row)]))
  verify('falha: executor desconhecido ("xyz-desconhecido") mostra um avatar válido (arte não vazia) sem erro', rowOf('MT-2').portrait === 'Avatar de Xyz-desconhecido' && rowOf('MT-2').portraitArt === true, { portrait: rowOf('MT-2').portrait, art: rowOf('MT-2').portraitArt })
  verify('crit 2: o texto explicativo fecha a seção ("Cada micro-tarefa vem com um roteiro fechado… quem decide é a Ember…")', micro.explanation?.includes('quem decide é a Ember') && micro.explanation.includes('a Ember detalha o roteiro'), micro.explanation?.slice(0, 120))
  // roteiro expandido (primeira micro-tarefa aberta)
  const script = () =>
    evaluate(`(() => {
      const scripts = [...${modalDialog}.querySelectorAll('section')].filter((s) => s.querySelector('h3')?.textContent.trim() === 'Desdobramento')[0]
      const blocks = [...scripts.querySelectorAll('div.rounded-control-lg.bg-surface-2')]
      return blocks.map((block) => ({
        title: block.querySelector('b')?.textContent.trim(),
        tag: [...block.querySelectorAll(':scope > p > span')].map((s) => s.textContent.trim()),
        returned: [...block.querySelectorAll('h5')].map((h) => h.textContent.trim()),
        returnedLines: [...(([...block.querySelectorAll('h5')].find((h) => h.textContent.startsWith('Voltou'))?.parentElement)?.querySelectorAll('p') ?? [])].map((p) => p.textContent.trim()),
        learnedLines: [...(([...block.querySelectorAll('h5')].find((h) => h.textContent.startsWith('Já nasce'))?.parentElement)?.querySelectorAll('p') ?? [])].map((p) => p.textContent.trim()),
        files: [...block.querySelectorAll('code')].map((c) => c.textContent.trim()),
        closing: [...block.querySelectorAll(':scope > p')].at(-1)?.textContent.trim(),
        v2: [...block.querySelectorAll('span.rounded-chip')].some((s) => s.textContent.includes('v2')),
      }))
    })()`)
  let blocks = await script()
  verify('crit 2: o roteiro da MT-1 (aberto) tem o título "Roteiro para o haiku", o selo "v2 · mais detalhado" e os blocos "Voltou da revisão · a Ember acrescentou" ("+ faltou validar o dígito verificador") e "Já nasce com · aprendido da memória" ("usar a lib zod do projeto")', blocks.length === 1 && blocks[0].title === 'Roteiro para o haiku' && blocks[0].v2 && blocks[0].returned.includes('Voltou da revisão · a Ember acrescentou') && blocks[0].returnedLines.includes('+ faltou validar o dígito verificador') && blocks[0].returned.includes('Já nasce com · aprendido da memória') && blocks[0].learnedLines.includes('usar a lib zod do projeto'), blocks)
  verify('crit 2: arquivos em <code> e a frase final da líder ("Se algo fugir do roteiro, ele para e devolve para a Ember em vez de improvisar.")', blocks[0].files.includes('src/cpf.ts') && blocks[0].files.includes('src/cpf.test.ts') && blocks[0].closing === 'Se algo fugir do roteiro, ele para e devolve para a Ember em vez de improvisar.', { files: blocks[0].files, closing: blocks[0].closing })
  await screenshot('modal-roteiro')
  // sem returned/learned: sem blocos e sem selo
  await clickElement(`[...${modalDialog}.querySelectorAll('section button')].find((b) => b.textContent.includes('MT-2'))`)
  await sleep(SETTLE_MS)
  blocks = await script()
  const noExtras = blocks.find((block) => block.title === 'Roteiro para o sonnet')
  verify('falha: roteiro sem `returned` e `learned` (MT-2) não mostra o selo "v2" nem os blocos "Voltou da revisão" e "Já nasce com"', noExtras && !noExtras.v2 && !noExtras.returned.some((t) => t.startsWith('Voltou') || t.startsWith('Já nasce')), noExtras)
  await clickElement(`[...${modalDialog}.querySelectorAll('section button')].find((b) => b.textContent.includes('MT-4'))`)
  await sleep(SETTLE_MS)
  blocks = await script()
  const emptyLists = blocks.find((block) => block.title === 'Roteiro para o haiku' && block.files.includes('src/hook.ts'))
  verify('falha: `returned` e `learned` vazios ([]) também não mostram selo nem blocos (MT-4)', emptyLists && !emptyLists.v2 && !emptyLists.returned.some((t) => t.startsWith('Voltou') || t.startsWith('Já nasce')), emptyLists)

  // crit 4: rodapé
  const footer = () => evaluate(`[...${modalDialog}.querySelectorAll('footer button')].map((b) => b.textContent.trim())`)
  const footerLabels = await footer()
  verify('crit 4: o rodapé tem "Abrir conversas" e não tem "Ver replay"', footerLabels.includes('Abrir conversas') && !footerLabels.includes('Ver replay') && !(await modalText()).includes('Ver replay'), footerLabels)
  await clickElement(`[...${modalDialog}.querySelectorAll('footer button')].find((b) => b.textContent.trim() === 'Abrir conversas')`)
  await sleep(SETTLE_MS)
  verify('crit 4: "Abrir conversas" fecha o modal e abre a página Conversas; sem diálogo preso na tela', (await evaluate(`${backlogStore}.openId`)) === null && (await currentPage()) === 'work-hub' && (await evaluate(`Boolean(${modalDialog})`)) === false, { openId: await evaluate(`${backlogStore}.openId`), page: await currentPage() })
  verify('falha: depois de "Abrir conversas" o foco não fica preso (nenhum elemento focado dentro de diálogo; Tab navega a página)', await evaluate(`!document.activeElement?.closest('[role="dialog"]')`), await focusedDescription())
  await openBacklog()

  // crit 5: console
  const consoleErrors = [...errorsBeforeReload, ...(await evaluate('[...(window.__errs ?? []), ...(window.__consoleErrors ?? [])]'))]
  verify('crit 5: nenhum erro de console (console.error) nem exceção não tratada durante a fase (inclui antes e depois de recarregar o app)', consoleErrors.length === 0, consoleErrors.slice(0, 3))
}

// ------------------------------------------------------------------ PB-6

const MODAL_WIDTH_PX = 860
const NARROW_VIEWPORT = { width: 700, height: 900, deviceScaleFactor: 1, mobile: false }
const MAIN_TITLES = ['Descrição', 'Perguntas de Ember · triagem', 'Desdobramento', 'Critérios de aceite', 'Atividade']
const ASIDE_TITLES = ['Detalhes', 'Plano', 'Vínculos']
const MANY_CRITERIA = 40
const REGIONS = ['topo', 'principal', 'aside', 'rodape']

const frame = () =>
  evaluate(`(() => {
    const dialog = document.querySelector('[role="dialog"]')
    if (!dialog) return null
    const [top, body, footer] = [...dialog.children]
    const [main, aside] = body ? [...body.children] : []
    const box = (el) => { const r = el.getBoundingClientRect(); return { top: Math.round(r.top), bottom: Math.round(r.bottom), left: Math.round(r.left), right: Math.round(r.right), width: Math.round(r.width), height: Math.round(r.height) } }
    const titles = (el) => [...el.querySelectorAll('h3')].map((h) => h.textContent.trim())
    const probe = document.createElement('div'); probe.style.backgroundColor = 'var(--color-bg)'; document.body.append(probe)
    const bgToken = getComputedStyle(probe).backgroundColor; probe.remove()
    const bodyStyle = getComputedStyle(body)
    return {
      children: dialog.children.length,
      dialog: box(dialog), top: box(top), body: box(body), footer: box(footer), main: box(main), aside: box(aside),
      tags: [top.tagName, body.tagName, footer.tagName, main.tagName, aside.tagName],
      overflowDialog: getComputedStyle(dialog).overflow,
      dialogScrolls: dialog.scrollHeight > dialog.clientHeight + 1,
      columns: bodyStyle.gridTemplateColumns.split(' ').length,
      columnWidths: bodyStyle.gridTemplateColumns.split(' ').map((w) => parseFloat(w)),
      bodyScrolls: body.scrollHeight > body.clientHeight + 1,
      bodyOverflowY: bodyStyle.overflowY,
      mainTitles: titles(main), asideTitles: titles(aside), footerTitles: titles(footer),
      topHasHeader: Boolean(top.querySelector('header')), topHasTags: Boolean(top.querySelector('section[aria-label="Etiquetas"]')),
      topBorder: getComputedStyle(top).borderBottomWidth, footerBorder: getComputedStyle(footer).borderTopWidth, mainBorderRight: getComputedStyle(main).borderRightWidth,
      asideBg: getComputedStyle(aside).backgroundColor, bgToken,
      runButtons: dialog.querySelectorAll('[data-testid="run-item"]').length, runInFooter: Boolean(footer.querySelector('[data-testid="run-item"]')),
      footerLabels: [...footer.querySelectorAll('button')].map((b) => b.textContent.trim()),
      moveHeading: (() => { const h = [...dialog.querySelectorAll('h3')].find((x) => x.textContent.trim() === 'Mover para'); return h ? { tag: h.tagName, inFooter: footer.contains(h), siblingButtons: [...h.parentElement.querySelectorAll('button')].map((b) => b.textContent.trim()) } : null })(),
      viewport: { w: window.innerWidth, h: window.innerHeight },
      asideOverflowX: aside.scrollWidth > aside.clientWidth + 1, mainOverflowX: main.scrollWidth > main.clientWidth + 1,
    }
  })()`)

const scrollBodyToEnd = () => evaluate(`(() => { const body = document.querySelector('[role="dialog"]').children[1]; body.scrollTop = body.scrollHeight; return body.scrollTop })()`)
const scrollBodyTop = () => evaluate(`(() => { const body = document.querySelector('[role="dialog"]').children[1]; body.scrollTop = 0; return body.scrollTop })()`)

async function tabRegions(count) {
  const seen = []
  for (let step = 0; step < count; step += 1) {
    await pressTab()
    seen.push(await evaluate(`(() => {
      const dialog = document.querySelector('[role="dialog"]')
      const a = document.activeElement
      if (!dialog.contains(a)) return 'fora'
      const [top, body, footer] = [...dialog.children]
      const [main, aside] = [...body.children]
      if (top.contains(a)) return 'topo'
      if (main.contains(a)) return 'principal'
      if (aside.contains(a)) return 'aside'
      if (footer.contains(a)) return 'rodape'
      return 'dialogo'
    })()`))
  }
  return seen
}

async function pb6() {
  fake.reset({})
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const criteria = Array.from({ length: MANY_CRITERIA }, (_, index) => ({ id: `c${index}`, text: `Critério de aceite número ${index + 1} com texto razoável para ocupar linha`, done: index % 3 === 0 }))
  const microTasks = [
    { id: 'MT-1', title: 'Validar CPF', who: 'vexa', model: 'haiku', status: 'feito', script: SCRIPT_OK('cpf'), returned: ['faltou o dígito'], learned: ['usar zod'] },
    { id: 'MT-2', title: 'Chamar a API', who: 'ember', model: 'sonnet', status: 'em andamento', script: SCRIPT_OK('pix') },
  ]
  const seeded = [
    ['FULL', { type: 'feature', feature: 'Pagamento via Pix', state: 'triagem', title: 'Feature completa', description: 'Descrição da feature completa.', tags: ['bug', 'ui'], questions: [{ id: 'q1', text: 'Qual gateway?', options: ['Stripe', 'Pagar.me'] }], micro: microTasks, criteria: criteria.slice(0, 4), activity: [{ id: 'a1', text: 'Criado', at: 'hoje' }], links: [{ id: 'l1', label: 'PR #1' }] }],
    ['EMPTY', { title: 'Item vazio' }],
    ['BIG', { type: 'feature', feature: 'Checkout', title: 'Item grande', description: 'Texto longo da descrição. '.repeat(40), criteria, activity: Array.from({ length: 12 }, (_, index) => ({ id: `a${index}`, text: `Atividade ${index + 1}`, at: 'hoje' })), links: [{ id: 'l1', label: 'PR #1' }] }],
    ['LONGO', { title: `Título muito longo ${'palavra '.repeat(30)}fim`, tags: ['bug'] }],
    ['PROP', { title: 'Com proposta de plano' }],
    ['RUN', { title: 'Item para rodar' }],
  ]
  const rejected = []
  for (const [id, extra] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
  }
  await seedPlan(projectA.id, 'PROP', proposedPlan)
  await seedPlan(projectA.id, 'RUN', linkedPlan)
  verify('semeadura: itens (completo, vazio, grande, título longo, com proposta, para rodar) aceitos', rejected.length === 0, rejected)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')

  // crit 1: moldura, topo, corpo em duas colunas, rodapé
  await openItem('FULL')
  let f = await frame()
  verify(`crit 1: o modal tem ${MODAL_WIDTH_PX} px de largura (janela de ${f.viewport.w} px) com overflow-hidden e sem rolagem própria`, f.dialog.width === MODAL_WIDTH_PX && f.overflowDialog === 'hidden' && f.dialogScrolls === false, { width: f.dialog.width, overflow: f.overflowDialog, scrolls: f.dialogScrolls })
  verify('crit 1: o diálogo tem 3 partes — topo (div), corpo (grade com 2 colunas: principal div e aside) e rodapé (footer)', f.children === 3 && JSON.stringify(f.tags) === JSON.stringify(['DIV', 'DIV', 'FOOTER', 'DIV', 'ASIDE']), f.tags)
  verify('crit 1: o topo tem o cabeçalho e a seção "Etiquetas", com borda embaixo; o rodapé tem borda em cima; a coluna principal tem borda lateral', f.topHasHeader && f.topHasTags && f.topBorder === '1px' && f.footerBorder === '1px' && f.mainBorderRight === '1px', { topBorder: f.topBorder, footerBorder: f.footerBorder, mainBorderRight: f.mainBorderRight })
  const [colA, colB] = f.columnWidths
  verify('crit 1: o corpo tem duas colunas na proporção 1,5fr : 1fr', f.columns === 2 && Math.abs(colA / colB - 1.5) < 0.05, f.columnWidths)
  verify('crit 1: a coluna principal tem Descrição, Perguntas de Ember · triagem, Desdobramento, Critérios de aceite e Atividade, nessa ordem', JSON.stringify(f.mainTitles) === JSON.stringify(MAIN_TITLES), f.mainTitles)
  verify('crit 1: o aside tem Detalhes, Plano e Vínculos, nessa ordem, com fundo bg-bg', JSON.stringify(f.asideTitles) === JSON.stringify(ASIDE_TITLES) && f.asideBg === f.bgToken, { titles: f.asideTitles, bg: f.asideBg, token: f.bgToken })
  verify('crit 1: o rodapé tem o "Mover para" (h3 no mesmo div dos chips Ready e Done), "Abrir conversas" e o botão principal "Rodar"/ação do estado (data-testid="run-item" único, dentro do rodapé)', f.moveHeading?.tag === 'H3' && f.moveHeading.inFooter && JSON.stringify(f.moveHeading.siblingButtons) === '["Ready","Done"]' && f.runButtons === 1 && f.runInFooter && f.footerLabels.includes('Abrir conversas'), { move: f.moveHeading, labels: f.footerLabels, run: f.runButtons })
  verify('crit 1: os botões ficam à direita dos chips (Abrir conversas e principal à direita de "Mover para")', await evaluate(`(() => { const footer = document.querySelector('[role="dialog"]').children[2]; const chips = [...footer.querySelectorAll('button')]; const move = chips[0].getBoundingClientRect(); const conv = chips.find((b) => b.textContent.trim() === 'Abrir conversas').getBoundingClientRect(); const run = footer.querySelector('[data-testid="run-item"]').getBoundingClientRect(); return conv.left > move.right && run.left > conv.right && Math.abs(run.top - conv.top) < 8 })()`), f.footerLabels)
  verify('crit 1: o aside estica até o fim do corpo (mesma altura da coluna principal)', Math.abs(f.aside.height - f.main.height) <= 1, { aside: f.aside.height, main: f.main.height })
  await screenshot('modal-completo')
  await closeModal()

  // item vazio
  await openItem('EMPTY')
  f = await frame()
  verify('falha: item sem descrição, perguntas e micro-tarefas — coluna principal sem seções, aside com Detalhes e Plano, e o fundo do aside continua até o fim do corpo', f.mainTitles.length === 0 && JSON.stringify(f.asideTitles) === JSON.stringify(['Detalhes', 'Plano']) && Math.abs(f.aside.height - f.main.height) <= 1 && Math.abs(f.aside.bottom - f.body.bottom) <= 1, { main: f.mainTitles, aside: f.asideTitles, asideH: f.aside.height, mainH: f.main.height, asideBottom: f.aside.bottom, bodyBottom: f.body.bottom })
  await screenshot('modal-vazio')
  await closeModal()

  // crit 3: rolagem interna com topo e rodapé fixos
  await openItem('BIG')
  f = await frame()
  const before = { top: f.top, footer: f.footer }
  verify('crit 3: item grande — o corpo rola por dentro (overflow-y auto) e o diálogo cabe na janela sem rolagem própria', f.bodyScrolls === true && f.bodyOverflowY === 'auto' && f.dialogScrolls === false && f.dialog.bottom <= f.viewport.h && f.dialog.top >= 0, { bodyScrolls: f.bodyScrolls, overflowY: f.bodyOverflowY, dialog: f.dialog, vh: f.viewport.h })
  await scrollBodyToEnd()
  await sleep(150)
  const scrolled = await frame()
  const scrollTop = await evaluate(`document.querySelector('[role="dialog"]').children[1].scrollTop`)
  verify('crit 3: com o corpo rolado até o fim o topo e o rodapé não se mexem e continuam visíveis', scrollTop > 0 && scrolled.top.top === before.top.top && scrolled.top.bottom === before.top.bottom && scrolled.footer.top === before.footer.top && scrolled.footer.bottom === before.footer.bottom && scrolled.footer.bottom <= scrolled.viewport.h, { scrollTop, topAntes: before.top, topDepois: scrolled.top, rodapeAntes: before.footer, rodapeDepois: scrolled.footer })
  await screenshot('modal-rolagem')
  await scrollBodyTop()
  await closeModal()

  // título longo
  await openItem('LONGO')
  f = await frame()
  const titleBox = await evaluate(`(() => { const h = document.querySelector('[role="dialog"] h2'); const r = h.getBoundingClientRect(); const d = document.querySelector('[role="dialog"]').getBoundingClientRect(); return { lines: Math.round(r.height / (parseFloat(getComputedStyle(h).fontSize) * 1.2)), inside: r.right <= d.right && r.left >= d.left } })()`)
  verify('falha: título muito longo quebra em linhas dentro do cabeçalho, sem estourar o modal e sem rolagem horizontal', titleBox.inside && titleBox.lines >= 2 && !f.mainOverflowX && !f.asideOverflowX && f.dialog.width === MODAL_WIDTH_PX, { titleBox, mainOverflowX: f.mainOverflowX })
  await closeModal()

  // painel de sugestões de etiqueta aberto empurra o corpo
  await openItem('FULL')
  const closedPanel = await frame()
  await clickElement(modalAddButton)
  await sleep(SETTLE_MS)
  const openPanel = await frame()
  verify('falha: o painel de sugestões de etiqueta (aberto) cresce o topo e empurra o corpo para baixo, sem sobrepor e sem estourar o diálogo', openPanel.top.height > closedPanel.top.height && openPanel.body.top >= openPanel.top.bottom && openPanel.dialog.bottom <= openPanel.viewport.h, { topFechado: closedPanel.top.height, topAberto: openPanel.top.height, bodyTop: openPanel.body.top, topBottom: openPanel.top.bottom })
  await screenshot('modal-sugestoes-abertas')
  // Esc dentro de "Nova etiqueta" e de "Sua resposta"
  await evaluate(`${newTagInput}.focus()`)
  await press('Escape')
  await sleep(SETTLE_MS)
  verify('falha: Esc dentro do campo "Nova etiqueta" fecha o modal', (await evaluate(`${STORE('backlog')}.openId`)) === null, await evaluate(`${STORE('backlog')}.openId`))
  await openItem('FULL')
  await clickQuestionChip(0, OTHER)
  await sleep(SETTLE_MS)
  await evaluate(`${answerInput(0)}.focus()`)
  await press('Escape')
  await sleep(SETTLE_MS)
  verify('falha: Esc dentro do campo "Sua resposta" fecha o modal', (await evaluate(`${STORE('backlog')}.openId`)) === null, await evaluate(`${STORE('backlog')}.openId`))

  // crit 4: foco preso, ordem de Tab, clique fora
  await evaluate(`(() => { const origin = document.createElement('button'); origin.id = 'e2e-origem'; origin.textContent = 'origem'; document.body.append(origin); origin.focus(); ${STORE('backlog')}.open('FULL') })()`)
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="dialog"]'))`), 'modal de FULL')
  await sleep(SETTLE_MS)
  await evaluate(`document.querySelector('[role="dialog"]').focus()`)
  const sequence = await tabRegions(40)
  const order = sequence.filter((region, index) => index === 0 || region !== sequence[index - 1])
  const rank = (region) => REGIONS.indexOf(region)
  const monotonic = order.slice(0, REGIONS.length).every((region, index) => index === 0 || rank(region) > rank(order[index - 1]))
  verify('crit 4: Tab percorre topo → coluna principal → aside → rodapé nessa ordem, 40 vezes sem sair do diálogo (volta ao topo depois do rodapé)', !sequence.includes('fora') && monotonic && REGIONS.every((region) => order.includes(region)) && order.indexOf('topo', 1) > order.indexOf('rodape'), { order })
  await evaluate(`(() => { const first = document.querySelector('[role="dialog"]').querySelector('button'); first.focus() })()`)
  await pressTab(true)
  verify('crit 4: Shift+Tab no primeiro botão vai ao último botão habilitado (dentro do diálogo, no rodapé)', await evaluate(`(() => { const d = document.querySelector('[role="dialog"]'); const list = [...d.querySelectorAll('button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex="-1"])')]; return document.activeElement === list.at(-1) && d.children[2].contains(document.activeElement) })()`), await focusedDescription())
  await evaluate(`document.querySelector('[role="dialog"]').focus()`)
  await closeWithEsc()
  verify('crit 4: Esc fecha o modal e devolve o foco a quem o abriu (o botão focado antes de abrir)', (await evaluate(`${STORE('backlog')}.openId`)) === null && (await evaluate(`document.activeElement?.id`)) === 'e2e-origem', await focusedDescription())
  await evaluate(`document.getElementById('e2e-origem').remove()`)
  await openItem('FULL')
  await clickOutside()
  verify('crit 4: clique fora (no fundo) fecha o modal', (await evaluate(`${STORE('backlog')}.openId`)) === null, await evaluate(`${STORE('backlog')}.openId`))

  // aside estreito: PlanPanel com proposta
  await openItem('PROP')
  f = await frame()
  const planBox = await evaluate(`(() => { const aside = document.querySelector('[role="dialog"]').children[1].children[1]; const a = aside.getBoundingClientRect(); return { text: aside.innerText.replace(/\\s+/g, ' '), buttons: [...aside.querySelectorAll('button')].map((b) => { const r = b.getBoundingClientRect(); return { text: b.textContent.trim(), inside: r.left >= a.left - 1 && r.right <= a.right + 1 } }) } })()`)
  verify('falha: PlanPanel com proposta dentro do aside (Aceitar e vincular, Descartar) cabe na coluna sem estourar', planBox.text.includes('Proposta de Ember') && planBox.buttons.length >= 2 && planBox.buttons.every((b) => b.inside) && !f.asideOverflowX, { buttons: planBox.buttons, overflowX: f.asideOverflowX })
  await screenshot('modal-proposta')
  await closeModal()
  await openItem('EMPTY')
  await clickElement(`[...document.querySelector('[role="dialog"]').children[1].children[1].querySelectorAll('button')].find((b) => b.textContent.trim() === 'Pedir a um agente')`)
  fake.reset({ delayMs: 2500 })
  await clickElement(`[...document.querySelector('[role="dialog"]').children[1].children[1].querySelectorAll('button')].find((b) => b.textContent.trim().startsWith('Pedir plano à'))`)
  await waitUntilTrue(async () => (await modalText()).includes('escrevendo o plano'), 'PlanPanel gerando no aside', 10000)
  f = await frame()
  verify('crit 5: o Plano continua funcionando dentro do aside — "Pedir plano à Ember" leva a "escrevendo o plano" sem estourar a coluna', !f.asideOverflowX, { overflowX: f.asideOverflowX })
  await waitUntilTrue(async () => (await modalText()).includes('Proposta de Ember'), 'proposta no aside', LONG_WAIT_MS)
  await closeModal()
  fake.reset({})

  // crit 5: Rodar presente e único; chips desabilitados em execução
  fake.reset({ delayMs: 5000 })
  await openItem('RUN')
  f = await frame()
  const runBefore = await evaluate(`(() => { const b = document.querySelector('[data-testid="run-item"]'); return { text: b.textContent.trim(), disabled: b.disabled } })()`)
  verify('crit 5: o botão "Rodar" (data-testid="run-item") é único, está no rodapé e habilitado para item com plano vinculado', f.runButtons === 1 && f.runInFooter && runBefore.disabled === false, { runButtons: f.runButtons, runBefore })
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
  await waitUntilTrue(() => evaluate(`${STORE('runItem')}.isRunning('RUN')`), 'RUN em execução', 15000)
  f = await frame()
  const chips = await evaluate(`[...document.querySelector('[role="dialog"]').children[2].querySelectorAll('button')].filter((b) => ['Ready', 'Done'].includes(b.textContent.trim())).map((b) => ({ text: b.textContent.trim(), disabled: b.disabled }))`)
  verify('falha: item em execução — os chips de "Mover para" ficam desabilitados e o botão principal também', chips.length === 2 && chips.every((chip) => chip.disabled) && (await evaluate(`document.querySelector('[data-testid="run-item"]').disabled`)) === true, chips)
  await closeModal()
  await waitIdle('execução do RUN termina', LONG_WAIT_MS)
  fake.reset({})

  // crit 2: janela estreita (abaixo de md)
  await openItem('FULL')
  await send('Emulation.setDeviceMetricsOverride', NARROW_VIEWPORT)
  await sleep(600)
  f = await frame()
  verify(`crit 2: janela de ${NARROW_VIEWPORT.width} px (abaixo de md) — uma coluna só, a principal e depois o aside, sem borda lateral`, f.columns === 1 && f.aside.top >= f.main.bottom - 1 && f.mainBorderRight === '0px' && f.dialog.width <= NARROW_VIEWPORT.width, { columns: f.columns, asideTop: f.aside.top, mainBottom: f.main.bottom, border: f.mainBorderRight, width: f.dialog.width, viewport: f.viewport })
  verify('crit 2/3: na janela estreita o topo e o rodapé seguem visíveis dentro da janela e o corpo rola por dentro', f.footer.bottom <= f.viewport.h && f.top.top >= 0 && f.dialogScrolls === false, { footer: f.footer, viewport: f.viewport })
  await screenshot('modal-estreito')
  await send('Emulation.clearDeviceMetricsOverride')
  await sleep(600)
  f = await frame()
  verify('crit 2 (volta): ao alargar a janela voltam as duas colunas e os 860 px', f.columns === 2 && f.dialog.width === MODAL_WIDTH_PX && f.mainBorderRight === '1px', { columns: f.columns, width: f.dialog.width })
  await closeModal()
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ fases

// ------------------------------------------------------------------ PB-8

const PB8_ITEMS = ['A1', 'A2', 'A3', 'A3B', 'A4', 'A5', 'Q1', 'Q2', 'Q3', 'Q4', 'Q5']
const PB8_REPLY_DELAY_MS = 1500
const PB8_SLOW_DELAY_MS = 3000
const DECISION_WINDOW_MS = 8000
const ANSWER_BUTTON = 'Responder'
const PENDING_QUESTION_TEXT = 'Há uma pergunta esperando você no painel de Decisões.'
const NO_REPLY_ERROR = 'O agente terminou sem mandar um plano.'
const FINAL_1 = '#plano-pronto\n#estimativa ~2 h\n#lote 1|Banco|migração|criar tabela; índice\n#lote 2|Tela|ligar|formulário\n#risco Migração em produção\n#etiquetas Backend, urgente, backend\nResumo livre do agente'
const FINAL_2 = '#plano-pronto\n#estimativa ~3 h\n#lote Banco|migração|criar tabela\n#lote 2|Serviço|api|rota POST\n#lote 3|Tela|ligar|formulário\n#risco Dados antigos\n#etiquetas ui'
const FINAL_3 = '#plano-pronto\n#estimativa ~4 h\n#lote 1|Tudo junto|um lote|fazer tudo\n#risco Prazo'
const FINAL_Q = '#plano-pronto\n#estimativa ~1 h\n#lote 1|Implementar|com o banco escolhido|codar\n#etiquetas backend'
const questionReply = (title, detail, options) => `Antes de propor preciso saber.\n#decisao pergunta|${title}|${detail}|${options}`
const decisionEvent = (id, itemId, projectId, extra = {}) => ({ type: 'decision', id, agent: 'ember', kind: 'pergunta', title: `Pergunta ${id}`, detail: 'detalhe', options: ['sim', 'não'], projectId, itemId, ...extra })

const planOfItem = (id) => evaluate(`JSON.parse(JSON.stringify(${STORE('itemPlan')}.planOf(${JSON.stringify(id)})))`)
const itemOf = (id) => evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(id)}) ?? null))`)
const pendingDecisions = () => evaluate(`JSON.parse(JSON.stringify(${STORE('decisions')}.pending))`)
const decisionPanelOpen = () => evaluate(`${STORE('decisions')}.open`)
const calls = () => fake.agentCalls()
const USER_REQUEST_MARK = 'Pedido do usuário: '
const callMessage = (index) => { const message = calls()[index]?.message ?? ''; const at = message.lastIndexOf(USER_REQUEST_MARK); return at === -1 ? message : message.slice(at + USER_REQUEST_MARK.length) }
const panelCard = (title) => `[...document.querySelectorAll('[data-testid^="decision-card-"]')].find((c) => c.innerText.includes(${JSON.stringify(title)}))`
const panelButton = (title, label) => `[...(${panelCard(title)}).querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const planDialogText = async () => (await dialogView()).text ?? ''
const dialogHas = async (...texts) => { const text = await planDialogText(); return texts.every((t) => text.includes(t)) }
const waitPlanState = (id, state, timeoutMs = 40000) => waitUntilTrue(async () => (await planOfItem(id)).state === state, `${id} em ${state}`, timeoutMs)

async function requestPlanFor(id) {
  await openByButton(triarButton(id), `Triar ${id}`)
  await clickElement(planDialogButton('Pedir plano'))
  await sleep(SETTLE_MS)
}

async function closePlanDialog() {
  await evaluate(`${STORE('itemPlan')}.closeDialog()`)
  await waitUntilTrue(async () => (await dialogView()).count === 0, 'janela do plano fechada')
}

async function openPlanDialogOf(id) {
  await evaluate(`${STORE('itemPlan')}.openDialog(${JSON.stringify(id)}, 'pedir')`)
  await waitUntilTrue(async () => (await dialogView()).count === 1, `janela do plano de ${id}`)
  await sleep(SETTLE_MS)
}

async function waitAgentsQuiet(description = 'agentes sem enviar nem pensar', timeoutMs = 60000) {
  await waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && !['sending', 'thinking'].includes(snap.states.ember) && !['sending', 'thinking'].includes(snap.states.vexa) && !snap.checking }, description, timeoutMs)
}

async function waitFlowIdle(description = 'agentes ociosos', timeoutMs = 60000) {
  await waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && snap.states.ember === 'idle' && snap.states.vexa === 'idle' && !snap.checking }, description, timeoutMs)
}

async function pb8() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const rejected = []
  for (const id of PB8_ITEMS) {
    const failure = await seedItem(projectA.id, item(id, { title: `Título ${id}` }))
    if (failure) rejected.push(failure)
  }
  verify('semeadura: itens da PB-8 aceitos', rejected.length === 0, rejected)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === PB8_ITEMS.length, 'cartões semeados')

  // ============ PARTE A ============
  // crit 1, 4 e 7: pesquisa com marcadores, revisão e aceitar com etiquetas sugeridas
  fake.reset({ script: [FINAL_1], delayMs: PB8_SLOW_DELAY_MS })
  await requestPlanFor('A1')
  await waitPlanState('A1', 'gerando')
  let info = await cardInfo('A1')
  const writing = await planDialogText()
  const states = await teamSnapshot()
  verify('A crit 1: Triar → "Pedir plano à Ember": item "escrevendo" (chip do card, janela e agente trabalhando)', chipOf(info) === 'escrevendo' && writing.includes('Ember está escrevendo o plano') && states.states.ember !== 'idle', { chip: chipOf(info), dialog: writing.slice(0, 80), ember: states.states.ember })
  await screenshot('a1-escrevendo')
  await waitPlanState('A1', 'proposto')
  await waitFlowIdle()
  const prompt = callMessage(0)
  verify('A crit 1: o pedido é o prompt de pesquisa com marcadores (item, pesquisa, profundidade completa, #decisao pergunta e #plano-pronto)', ['Triagem do item "Título A1"', 'Pesquise o código relevante', 'Faça uma pesquisa completa', '#decisao pergunta|', '#plano-pronto', '#etiquetas'].every((part) => prompt.includes(part)) && !prompt.includes('Escreva um plano'), prompt.slice(-520))
  const review = await planDialogText()
  verify('A crit 4: revisão "Ember propôs 2 lotes · ~2 h" com os lotes numerados pela ordem (número inicial ignorado)', review.includes('Ember propôs 2 lotes · ~2 h') && review.includes('1. Banco · migração') && review.includes('criar tabela; índice') && review.includes('2. Tela · ligar') && review.includes('formulário'), review.slice(0, 260))
  verify('A crit 4: "Risco: Migração em produção", "Etiquetas sugeridas", resumo livre e os botões Aceitar e vincular, Ajustar, Descartar', review.includes('Risco: Migração em produção') && review.includes('Etiquetas sugeridas') && review.includes('Resumo livre do agente') && ['Aceitar e vincular', 'Ajustar', 'Descartar'].every((label) => review.includes(label)), review)
  await screenshot('a1-revisao')
  await clickElement(planDialogButton('Aceitar e vincular'))
  await sleep(SETTLE_MS * 2)
  const accepted = await planOfItem('A1')
  const acceptedItem = await itemOf('A1')
  info = await cardInfo('A1')
  verify('A crit 7: Aceitar e vincular grava o plano (vinculado, meta "proposta aceita") e o card mostra "ready" (PB-9)', accepted.state === 'vinculado' && accepted.plan?.meta === 'proposta aceita' && chipOf(info) === 'ready', { state: accepted.state, meta: accepted.plan?.meta, chip: chipOf(info) })
  verify('A crit 7 (D12): as etiquetas sugeridas entram no item, normalizadas e sem duplicata ("Backend" e "backend" viram uma)', acceptedItem.tags.length === 2 && acceptedItem.tags.includes('backend') && acceptedItem.tags.includes('urgente'), acceptedItem.tags)
  verify('A (pedido do Maestro, entregue pela PB-9): Aceitar e vincular leva o card a Ready', info.column === 'Ready', { column: info.column })
  await closePlanDialog()

  // crit 5: Ajustar (vazio não envia, duas vezes seguidas, mesmo agente)
  fake.reset({ script: [FINAL_1, FINAL_2, FINAL_3], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('A2')
  await waitPlanState('A2', 'proposto')
  await waitFlowIdle()
  await clickElement(planDialogButton('Ajustar'))
  await sleep(SETTLE_MS)
  const emptyDisabled = await evaluate(`(${planDialogButton('Enviar ajuste')}).disabled`)
  await clickElement(planDialogButton('Enviar ajuste')).catch(() => {})
  await sleep(SETTLE_MS * 2)
  verify('A crit 5: Ajustar vazio — "Enviar ajuste" desabilitado e nada é enviado (1 chamada ao agente)', emptyDisabled === true && calls().length === 1 && (await planOfItem('A2')).state === 'proposto', { disabled: emptyDisabled, calls: calls().length })
  await clickElement(`(${PLAN_DIALOG}).querySelector('textarea')`)
  await send('Input.insertText', { text: 'Divida em três lotes' })
  await sleep(SETTLE_MS)
  await clickElement(planDialogButton('Enviar ajuste'))
  await waitPlanState('A2', 'gerando', 8000)
  verify('A crit 5: Enviar ajuste → o item volta a "escrevendo" (card e janela) até a nova proposta', chipOf(await cardInfo('A2')) === 'escrevendo' && (await planDialogText()).includes('Ember está escrevendo o plano'), { chip: chipOf(await cardInfo('A2')) })
  await waitPlanState('A2', 'proposto')
  await waitFlowIdle()
  const adjust1 = callMessage(1)
  verify('A crit 5: o ajuste vai ao MESMO agente com a instrução e o plano atual (1ª proposta) e a nova proposta tem 3 lotes', calls()[1]?.role?.includes('Ember') !== false && adjust1.includes('Ajuste o plano do item "Título A2" conforme o pedido do usuário: Divida em três lotes') && adjust1.includes('Plano atual:') && adjust1.includes('#lote 1|Banco|migração|criar tabela; índice') && (await planDialogText()).includes('Ember propôs 3 lotes · ~3 h'), { adjust: adjust1.slice(0, 200), dialog: (await planDialogText()).slice(0, 80) })
  await clickElement(planDialogButton('Ajustar'))
  await sleep(SETTLE_MS)
  await clickElement(`(${PLAN_DIALOG}).querySelector('textarea')`)
  await send('Input.insertText', { text: 'Só um lote' })
  await sleep(SETTLE_MS)
  await clickElement(planDialogButton('Enviar ajuste'))
  await waitPlanState('A2', 'gerando', 8000)
  await waitPlanState('A2', 'proposto')
  await waitFlowIdle()
  const adjust2 = callMessage(2)
  verify('A crit 5: Ajustar duas vezes seguidas — o 2º ajuste leva o plano ATUAL (3 lotes), não o primeiro, e vira "propôs 1 lote"', adjust2.includes('conforme o pedido do usuário: Só um lote') && adjust2.includes('#lote 3|Tela|ligar|formulário') && !adjust2.includes('#lote 1|Banco|migração|criar tabela; índice') && (await planDialogText()).includes('Ember propôs 1 lote · ~4 h'), { adjust: adjust2.slice(0, 160), dialog: (await planDialogText()).slice(0, 80) })
  await closePlanDialog()

  // crit 6: sem marcadores, só #plano-pronto sem lotes, sem mensagem, erro do agente
  fake.reset({ script: ['Faça assim: crie a tabela e ligue a tela.'], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('A3')
  await waitPlanState('A3', 'proposto')
  await waitFlowIdle()
  const raw = await planDialogText()
  const rawPlan = await planOfItem('A3')
  verify('A crit 6: resposta sem marcadores e sem pergunta pendente → ao fim do envio a última mensagem vira proposta em texto cru', raw.includes('Proposta de Ember') && raw.includes('Faça assim: crie a tabela e ligue a tela.') && !raw.includes('propôs') && rawPlan.proposal === 'Faça assim: crie a tabela e ligue a tela.', { dialog: raw.slice(0, 160), proposal: rawPlan.proposal })
  await closePlanDialog()
  fake.reset({ script: ['#plano-pronto\nSó o resumo, sem lotes'], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('A3B')
  await waitPlanState('A3B', 'proposto')
  await waitFlowIdle()
  const noLots = await planDialogText()
  verify('A falha: só #plano-pronto sem lotes → vira proposta e é mostrada crua ("Proposta de Ember", sem "propôs")', noLots.includes('Proposta de Ember') && noLots.includes('Só o resumo, sem lotes') && !noLots.includes('propôs'), noLots.slice(0, 200))
  await closePlanDialog()
  fake.reset({ script: [''], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('A4')
  await waitUntilTrue(async () => { const p = await planOfItem('A4'); return p.state === 'vazio' && p.error !== undefined }, 'A4 volta a vazio com erro', 40000)
  verify(`A crit 6: sem nenhuma mensagem do agente → item volta a "não triado" com o erro "${NO_REPLY_ERROR}"`, (await planOfItem('A4')).error === NO_REPLY_ERROR && (await planDialogText()).includes(NO_REPLY_ERROR), { plan: await planOfItem('A4') })
  await closePlanDialog()
  await waitFlowIdle()
  fake.reset({ fail: { match: 'Título A5', text: 'falha simulada do agente' } })
  await requestPlanFor('A5')
  await waitUntilTrue(async () => { const p = await planOfItem('A5'); return p.state === 'vazio' && p.error !== undefined }, 'A5 volta a vazio com o erro do agente', 40000)
  verify('A falha: erro do agente → volta a "não triado" com o erro visível na janela', (await planOfItem('A5')).error.includes('falha simulada do agente') && (await planDialogText()).includes('falha simulada do agente'), await planOfItem('A5'))
  await closePlanDialog()
  await waitFlowIdle()

  // ============ PARTE B ============
  const Q_FIRST = questionReply('Qual banco usar?', 'Postgres ou SQLite', 'postgres;sqlite')

  // Q1: pergunta durante a pesquisa (critério 2) e resposta pelo item (critério 3)
  fake.reset({ script: [Q_FIRST, FINAL_Q], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('Q1')
  await waitUntilTrue(async () => (await pendingDecisions()).some((decision) => decision.itemId === 'Q1'), 'decisão da pesquisa de Q1 no painel', 40000)
  await waitAgentsQuiet('envio da pesquisa de Q1 termina')
  await sleep(SETTLE_MS * 4)
  const pending = (await pendingDecisions()).find((decision) => decision.itemId === 'Q1')
  verify('B crit 2: a pergunta do agente chega ao painel de Decisões com o id do item e do projeto', pending !== undefined && pending.title === 'Qual banco usar?' && pending.projectId === projectA.id && JSON.stringify(pending.options) === JSON.stringify(['postgres', 'sqlite']), pending)
  let plan = await planOfItem('Q1')
  verify('B crit 2: o envio terminou com a decisão pendente e o item CONTINUA "escrevendo" (não virou proposta)', plan.state === 'gerando' && plan.error === undefined, { state: plan.state, interim: plan.interim?.slice(0, 40) })
  let q1 = await itemOf('Q1')
  const question = q1.questions[0]
  verify('B crit 2: a decisão vira pergunta do item (id dec-…, "Qual banco usar? — Postgres ou SQLite", opções postgres e sqlite, sem resposta)', q1.questions.length === 1 && question.id.startsWith('dec-') && question.text === 'Qual banco usar? — Postgres ou SQLite' && JSON.stringify(question.options) === JSON.stringify(['postgres', 'sqlite']) && question.selected === undefined, q1.questions)
  verify('B crit 2: no card, "Ember · 1 pergunta para você"', (await lineText('Q1')) === 'Ember · 1 pergunta para você', await lineText('Q1'))
  const panelMsg = await planDialogText()
  verify('B crit 2: o painel do plano mostra "Há uma pergunta esperando você" com o botão "Responder" (sem "Usar a última resposta")', panelMsg.includes(PENDING_QUESTION_TEXT) && panelMsg.includes('Responder') && !panelMsg.includes('Usar a última resposta como proposta'), panelMsg.slice(0, 220))
  await clickElement(planDialogButton('Responder'))
  await sleep(SETTLE_MS)
  verify('B crit 2: "Responder" abre o painel de Decisões', (await decisionPanelOpen()) === true && (await evaluate(`Boolean(${panelCard('Qual banco usar?')})`)) === true, await decisionPanelOpen())
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await closePlanDialog()
  await openCard('Q1')
  const modalQ = await modalText()
  const chips0 = await questionState(0)
  verify('B crit 2: o modal do item mostra "Perguntas de Ember · triagem" com a pergunta e as opções (+ Outro…)', modalQ.includes(LEADER_QUESTIONS_TITLE) && modalQ.includes('Qual banco usar? — Postgres ou SQLite') && JSON.stringify(chips0.chips.map((c) => c.label)) === JSON.stringify(['postgres', 'sqlite', OTHER]), { chips: chips0.chips.map((c) => c.label) })
  await screenshot('q1-modal-pergunta')
  await clickQuestionChip(0, 'postgres')
  await sleep(SETTLE_MS * 2)
  const afterAnswer = await pendingDecisions()
  q1 = await itemOf('Q1')
  verify('B crit 3: responder no item grava a resposta e a decisão SOME do painel (resolvida com janela de desfazer)', q1.questions[0].selected === 'postgres' && !afterAnswer.some((decision) => decision.itemId === 'Q1'), { selected: q1.questions[0].selected, pending: afterAnswer.length })
  await clickQuestionChip(0, 'sqlite')
  await sleep(SETTLE_MS * 2)
  q1 = await itemOf('Q1')
  verify('B falha: responder de novo a pergunta já respondida não faz nada (continua postgres)', q1.questions[0].selected === 'postgres', q1.questions[0].selected)
  await closeModal()
  const callsBefore = calls().length
  await waitUntilTrue(async () => calls().length > callsBefore, 'a resposta chega ao agente depois da janela de desfazer', DECISION_WINDOW_MS + 15000)
  verify('B crit 3: a resposta do item chega ao MESMO agente (2ª chamada leva "postgres")', callMessage(1).includes('postgres'), callMessage(1).slice(-160))
  await waitPlanState('Q1', 'proposto', 40000)
  await waitFlowIdle()
  verify('B crit 4: depois da resposta o agente conclui e o item vira revisão ("Ember propôs 1 lote · ~1 h")', (await planDialogText()).includes('Ember propôs 1 lote · ~1 h') || (await evaluate(`${STORE('itemPlan')}.planOf('Q1').proposal.includes('#plano-pronto')`)) === true, (await planOfItem('Q1')).state)
  await closePlanDialog().catch(() => {})

  // Q2: responder no painel preenche a resposta no item
  fake.reset({ script: [Q_FIRST, FINAL_Q], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('Q2')
  await waitUntilTrue(async () => (await pendingDecisions()).some((decision) => decision.itemId === 'Q2'), 'decisão da pesquisa de Q2', 40000)
  await waitAgentsQuiet('envio de Q2 termina')
  await closePlanDialog()
  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await sleep(SETTLE_MS)
  await clickElement(panelButton('Qual banco usar?', 'sqlite'))
  await clickElement(panelButton('Qual banco usar?', ANSWER_BUTTON))
  await sleep(SETTLE_MS * 3)
  const q2 = await itemOf('Q2')
  verify('B crit 3: responder no painel preenche a resposta da pergunta no item (sqlite)', q2.questions.length === 1 && q2.questions[0].selected === 'sqlite', q2.questions)
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await waitPlanState('Q2', 'proposto', DECISION_WINDOW_MS + 30000)
  verify('B crit 3: a resposta dada no painel também continua a pesquisa (2ª chamada leva "sqlite") até a proposta', callMessage(1).includes('sqlite'), callMessage(1).slice(-120))
  await waitFlowIdle()

  // Q3: desfazer no painel limpa a resposta do item (e não duplica pergunta)
  verify('diagnóstico: card de Q3 antes de pedir o plano', true, { info: await cardInfo('Q3'), actions: await actionsOf('Q3'), plan: await planOfItem('Q3'), column: await itemColumn('Q3') })
  fake.reset({ script: [Q_FIRST, FINAL_Q], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('Q3')
  await waitUntilTrue(async () => (await pendingDecisions()).some((decision) => decision.itemId === 'Q3'), 'decisão da pesquisa de Q3', 40000)
  await waitAgentsQuiet('envio de Q3 termina')
  await closePlanDialog()
  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await sleep(SETTLE_MS)
  await clickElement(panelButton('Qual banco usar?', 'postgres'))
  await clickElement(panelButton('Qual banco usar?', ANSWER_BUTTON))
  await sleep(SETTLE_MS * 3)
  verify('B crit 3 (preparo): resposta pelo painel aparece no item antes do desfazer', (await itemOf('Q3')).questions[0].selected === 'postgres', (await itemOf('Q3')).questions)
  await clickElement(`[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim() === 'Desfazer')`)
  await sleep(SETTLE_MS * 3)
  const q3 = await itemOf('Q3')
  verify('B crit 3: desfazer no painel LIMPA a resposta do item, a decisão volta a pendente e a pergunta não duplica', q3.questions.length === 1 && q3.questions[0].selected === undefined && (await pendingDecisions()).some((decision) => decision.itemId === 'Q3'), { questions: q3.questions.map((q) => q.selected ?? null), pending: (await pendingDecisions()).map((d) => d.itemId) })
  await sleep(DECISION_WINDOW_MS + 1500)
  verify('B crit 3: o desfeito nunca chegou ao agente (só a 1ª chamada) e o item segue "escrevendo"', calls().length === 1 && (await planOfItem('Q3')).state === 'gerando', { calls: calls().length, state: (await planOfItem('Q3')).state })
  await evaluate(`${STORE('decisions')}.setOpen(false)`)
  await openCard('Q3')
  await clickQuestionChip(0, 'sqlite')
  await closeModal()
  await waitPlanState('Q3', 'proposto', DECISION_WINDOW_MS + 30000)
  await waitFlowIdle()

  // Q4: cancelar com pergunta pendente
  fake.reset({ script: [Q_FIRST, FINAL_Q], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('Q4')
  await waitUntilTrue(async () => (await pendingDecisions()).some((decision) => decision.itemId === 'Q4'), 'decisão da pesquisa de Q4', 40000)
  await waitAgentsQuiet('envio de Q4 termina')
  await clickElement(planDialogButton('Cancelar'))
  await sleep(SETTLE_MS * 2)
  verify('B falha: cancelar com a pergunta pendente → item volta a "não triado" (card)', chipOf(await cardInfo('Q4')) === 'não triado', footerChipAndButtons(await cardInfo('Q4')))
  await closePlanDialog()
  await evaluate(`${STORE('backlog')}.open('Q4')`)
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="dialog"]'))`), 'modal de Q4')
  verify('B falha (diagnóstico): depois de cancelar, a pergunta continua no item e no modal', true, { questions: (await itemOf('Q4')).questions, pending: (await pendingDecisions()).map((d) => d.itemId), modal: (await modalText()).slice(0, 300) })
  await clickQuestionChip(0, 'postgres')
  await closeModal()
  await waitUntilTrue(async () => calls().length > 1, 'resposta de Q4 chega ao agente', DECISION_WINDOW_MS + 15000)
  await waitFlowIdle('fim da resposta de Q4', 60000)
  await sleep(SETTLE_MS * 2)
  verify('B falha: a resposta final que chega depois do cancelamento é descartada (continua "não triado", sem proposta)', (await planOfItem('Q4')).state === 'vazio' && chipOf(await cardInfo('Q4')) === 'não triado', await planOfItem('Q4'))

  // Q5: contador N pergunta(s), evento repetido, sem opções, sem itemId, item inexistente
  fake.reset({ script: [Q_FIRST, FINAL_Q], delayMs: PB8_REPLY_DELAY_MS })
  await requestPlanFor('Q5')
  await waitUntilTrue(async () => (await pendingDecisions()).some((decision) => decision.itemId === 'Q5'), 'decisão da pesquisa de Q5', 40000)
  await waitAgentsQuiet('envio de Q5 termina')
  await closePlanDialog()
  verify('B crit 2 (contador): 1 pergunta → "Ember · 1 pergunta para você" (singular)', (await lineText('Q5')) === 'Ember · 1 pergunta para você', await lineText('Q5'))
  const feed = (event) => evaluate(`${STORE('decisions')}.apply(${JSON.stringify(event)})`)
  await feed(decisionEvent(9101, 'Q5', projectA.id, { title: 'Segunda pergunta', options: ['sim', 'não'] }))
  await feed(decisionEvent(9101, 'Q5', projectA.id, { title: 'Segunda pergunta', options: ['sim', 'não'] }))
  await feed(decisionEvent(9102, 'Q5', projectA.id, { title: 'Sem opções', options: [] }))
  await feed(decisionEvent(9103, null, projectA.id, { title: 'Só no painel' }))
  await feed(decisionEvent(9104, 'NAO-EXISTE', projectA.id, { title: 'Item inexistente' }))
  await sleep(SETTLE_MS * 3)
  const q5 = await itemOf('Q5')
  verify('B crit 2 (contador): evento repetido não duplica; 3 perguntas abertas → "Ember · 3 perguntas para você" (plural)', q5.questions.length === 3 && (await lineText('Q5')) === 'Ember · 3 perguntas para você', { count: q5.questions.length, line: await lineText('Q5') })
  verify('B falha: decisão sem itemId e de item inexistente ficam só no painel (não viram pergunta)', !q5.questions.some((q) => q.text.startsWith('Só no painel') || q.text.startsWith('Item inexistente')) && (await pendingDecisions()).some((decision) => decision.id === 9103), q5.questions.map((q) => q.text))
  await openCard('Q5')
  const noOptions = await evaluate(`(() => { const section = [...${modalDialog}.querySelectorAll('section')].find((s) => s.querySelector(':scope > h3')?.textContent.includes('Perguntas')); const block = section.children[3]; return { text: block.innerText.replace(/\\s+/g, ' ').trim(), chips: [...block.querySelectorAll('button')].map((b) => b.textContent.trim()) } })()`)
  verify('B falha: pergunta sem opções mostra só "Outro…"', JSON.stringify(noOptions.chips) === JSON.stringify([OTHER]) && noOptions.text.includes('Sem opções'), noOptions)
  await screenshot('q5-modal-tres-perguntas')
  await closeModal()
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function pb8Reabre() {
  const list = (await invoke('list_projects')).ok
  const project = list.find((entry) => entry.name === PROJECT_A)
  await selectProject(project.id)
  await openBacklog()
  await waitUntilTrue(async () => (await allCards()).length >= PB8_ITEMS.length, 'itens depois de reabrir')
  await sleep(SETTLE_MS * 4)
  const q5 = await itemOf('Q5')
  const q1 = await itemOf('Q1')
  verify('B crit 8: reiniciar o app remove as perguntas sem resposta e sem decisão viva (Q5: 3 → 0)', q5.questions.filter((q) => q.id.startsWith('dec-')).length === 0 && q5.questions.length === 0, q5.questions)
  verify('B crit 8: pergunta respondida fica como histórico (Q1 mantém a resposta "postgres")', q1.questions.length === 1 && q1.questions[0].selected === 'postgres', q1.questions)
  const feed = (event) => evaluate(`${STORE('decisions')}.apply(${JSON.stringify(event)})`)
  await feed(decisionEvent(9201, 'Q1', project.id, { title: 'Segunda pergunta depois da resposta', options: ['a', 'b'] }))
  await sleep(SETTLE_MS * 3)
  const after = await itemOf('Q1')
  verify('B crit 8: uma segunda pergunta depois da resposta cai no MESMO item (2 perguntas, a respondida fica)', after.questions.length === 2 && after.questions[0].selected === 'postgres' && after.questions[1].text.startsWith('Segunda pergunta depois da resposta') && after.questions[1].selected === undefined, after.questions.map((q) => ({ id: q.id.slice(0, 4), selected: q.selected ?? null })))
  const a1 = await planOfItem('A1')
  verify('A crit 7: o plano aceito de A1 sobrevive ao reinício (vinculado) e as etiquetas sugeridas continuam no item', a1.state === 'vinculado' && (await itemOf('A1')).tags.includes('backend'), { state: a1.state, tags: (await itemOf('A1')).tags })
  await screenshot('reabre')
}

// ------------------------------------------------------------------ PB-9

const INICIAR_TITLE = 'Iniciar com o agente do plano'
const READY_HINT = 'Ready só recebe item com plano revisado'
const UNREVIEWED_HINT = 'Plano ainda não revisado; ele só vai para Ready depois da revisão.'
const OTHER_META_PLAN = { id: 'PLAN-X', name: 'Plano X', meta: 'rascunho' }
const REVIEWED_LINKED = { state: 'vinculado', plan: PLAN, agent: 'ember' }
const OTHER_LINKED = { state: 'vinculado', plan: OTHER_META_PLAN, agent: 'ember' }
const PB9_FLOW_DELAY_MS = 4000
const OPENING_PREFIX = 'Execute o item'

const iniciarButton = (id) => cardButton(id, `button[title="${INICIAR_TITLE}"]`)
const hasIniciar = (id) => evaluate(`Boolean(${iniciarButton(id)})`)
const itemColumn = async (id) => (await itemOf(id))?.column ?? 'Backlog'
const modalChipState = (label) =>
  evaluate(`(() => {
    const chip = [...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})
    return chip ? { disabled: chip.disabled || chip.getAttribute('aria-disabled') === 'true' } : null
  })()`)
const modalMainLabel = () => evaluate(`document.querySelector('[data-testid="run-item"]')?.textContent.trim() ?? null`)
const modalButtonLabels = () => evaluate(`[...document.querySelectorAll('[role="dialog"] button')].map((b) => b.textContent.trim())`)
const openItemModal = async (id) => {
  await waitUntilTrue(() => evaluate(`${STORE('backlog')}.items.some((entry) => entry.id === ${JSON.stringify(id)})`), `item ${id} carregado no backlog`)
  for (let attempt = 0; attempt < 4; attempt += 1) {
    await evaluate(`${STORE('backlog')}.open(${JSON.stringify(id)})`)
    const opened = await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="dialog"]'))`), `modal de ${id}`, 3000).catch(() => null)
    if (opened) break
  }
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="dialog"]'))`), `modal de ${id}`)
  await sleep(SETTLE_MS)
}
const runCalls = () => fake.agentCalls().filter((call) => call.message.includes(OPENING_PREFIX))

async function pb9() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  fake.reset({})
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const seeded = [
    ['AC1', {}, { state: 'proposto', proposal: '#plano-pronto\n#estimativa ~1 h\n#lote 1|Banco|m|criar\n#etiquetas ui', agent: 'ember' }],
    ['SRC', {}, REVIEWED_LINKED],
    ['VL2', {}, null],
    ['OTH', {}, OTHER_LINKED],
    ['VL3', {}, null],
    ['DN1', { column: 'Done' }, { state: 'proposto', proposal: 'Proposta em Done', agent: 'ember' }],
    ['RD0', { column: 'Ready' }, null],
    ['UN1', { column: 'Ready' }, REVIEWED_LINKED],
    ['UN2', { column: 'In review' }, REVIEWED_LINKED],
    ['MV0', {}, null],
    ['MV1', {}, { state: 'proposto', proposal: 'Ainda é proposta', agent: 'ember' }],
    ['MV2', {}, REVIEWED_LINKED],
    ['IN1', { column: 'Ready' }, REVIEWED_LINKED],
    ['IN2', { column: 'Ready' }, REVIEWED_LINKED],
    ['DG1', { column: 'Ready' }, REVIEWED_LINKED],
    ['DG2', { column: 'Ready' }, REVIEWED_LINKED],
    ['DG3', { column: 'Ready' }, REVIEWED_LINKED],
    ['DG4', { column: 'Ready' }, REVIEWED_LINKED],
    ['FL1', { column: 'Ready' }, REVIEWED_LINKED],
    ['BLK', { column: 'Ready' }, REVIEWED_LINKED],
  ]
  const rejected = []
  for (const [id, extra, plan] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  verify('semeadura: itens e planos da PB-9 aceitos', rejected.length === 0, rejected)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')

  // crit 1: Aceitar e vincular leva Backlog → Ready; o card em Ready mostra "Iniciar"
  await openByButton(revisarButton('AC1'), 'Revisar AC1')
  await clickElement(planDialogButton('Aceitar e vincular'))
  await sleep(SETTLE_MS * 3)
  let info = await cardInfo('AC1')
  const ac1 = await itemOf('AC1')
  verify('crit 1: "Aceitar e vincular" leva o item de Backlog a Ready (coluna do card e do item) e o chip vira "ready"', info.column === 'Ready' && ac1.column === 'Ready' && chipOf(info) === 'ready', { card: info.column, item: ac1.column, chip: chipOf(info) })
  verify('crit 1: o card em Ready mostra "Iniciar" (e nenhum "Rodar")', (await hasIniciar('AC1')) === true && !(await evaluate(`(${cardLabel('AC1')}).innerText.includes('Rodar')`)), (await actionsOf('AC1')))
  verify('crit 1 (D12): as etiquetas sugeridas continuam entrando ao aceitar (tag ui)', (await itemOf('AC1')).tags.includes('ui'), (await itemOf('AC1')).tags)
  await closePlanDialog()
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga depois de aceitar')
  verify('crit 1: a coluna Ready foi gravada (recarregar do banco mantém AC1 em Ready)', (await itemColumn('AC1')) === 'Ready' && (await planOfItem('AC1')).state === 'vinculado', { column: await itemColumn('AC1'), plan: (await planOfItem('AC1')).state })
  await screenshot('aceitar-ready')

  // item em Done não se move ao aceitar
  await openPlanDialog('DN1')
  await clickElement(planDialogButton('Aceitar e vincular'))
  await sleep(SETTLE_MS * 3)
  verify('crit 6: aceitar o plano de um item em Done NÃO o move (continua em Done, plano vinculado)', (await itemColumn('DN1')) === 'Done' && (await planOfItem('DN1')).state === 'vinculado', { column: await itemColumn('DN1') })
  await closePlanDialog()

  // crit 2: vincular plano existente revisado leva a Ready; outra meta fica em Backlog com a dica
  await openByButton(linkButton('VL2'), 'Vincular VL2')
  await clickElement(`[...(${PLAN_DIALOG}).querySelectorAll('label')].find((l) => l.innerText.includes('Plano A'))`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS * 3)
  verify('crit 2: vincular um plano revisado ("proposta aceita") leva o item a Ready e o card mostra "Iniciar"', (await itemColumn('VL2')) === 'Ready' && (await hasIniciar('VL2')) === true, { column: await itemColumn('VL2') })
  await closePlanDialog()
  await openByButton(linkButton('VL3'), 'Vincular VL3')
  const listText = await planDialogText()
  await clickElement(`[...(${PLAN_DIALOG}).querySelectorAll('label')].find((l) => l.innerText.includes('Plano X'))`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS * 3)
  const vl3 = await planDialogText()
  verify('crit 2: vincular plano com OUTRA meta ("rascunho") deixa o item em Backlog, vinculado, com a dica "Plano ainda não revisado…"', (await itemColumn('VL3')) === 'Backlog' && (await planOfItem('VL3')).state === 'vinculado' && vl3.includes(UNREVIEWED_HINT) && listText.includes('Plano X') && listText.includes('rascunho'), { column: await itemColumn('VL3'), dica: vl3.includes(UNREVIEWED_HINT) })
  await closePlanDialog()
  const oth = await planDialogOf('OTH')
  verify('crit 2: item semeado com plano de outra meta (via save_item_plan) mostra a mesma dica e continua em Backlog', (await itemColumn('OTH')) === 'Backlog' && oth.includes(UNREVIEWED_HINT), { column: await itemColumn('OTH') })
  await closePlanDialog()
  info = await cardInfo('OTH')
  verify('crit 2: o card do plano não revisado em Backlog NÃO tem "Iniciar"', !(await hasIniciar('OTH')) && info.column === 'Backlog', await actionsOf('OTH'))

  // crit 3: Desvincular
  await openPlanDialog('UN1')
  await clickElement(planDialogButton('Desvincular'))
  await sleep(SETTLE_MS * 3)
  info = await cardInfo('UN1')
  verify('crit 3: "Desvincular" em Ready volta o item a Backlog (chip "não triado", com Triar)', (await itemColumn('UN1')) === 'Backlog' && chipOf(info) === 'não triado' && info.column === 'Backlog', { column: await itemColumn('UN1'), chip: chipOf(info) })
  await closePlanDialog()
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga depois de desvincular')
  verify('crit 3: a volta a Backlog foi gravada (recarregar do banco)', (await itemColumn('UN1')) === 'Backlog' && (await planOfItem('UN1')).state === 'vazio', { column: await itemColumn('UN1') })
  const un2 = await planDialogOf('UN2')
  verify('crit 3: em In review o botão "Desvincular" não aparece', !un2.includes('Desvincular') && (await itemColumn('UN2')) === 'In review', { column: await itemColumn('UN2') })
  await closePlanDialog()
  // vincular e desvincular em seguida
  await openByButton(linkButton('UN1'), 'Vincular UN1')
  await clickElement(`[...(${PLAN_DIALOG}).querySelectorAll('label')].find((l) => l.innerText.includes('Plano A'))`)
  await clickElement(planDialogButton('Vincular plano'))
  await sleep(SETTLE_MS)
  await clickElement(planDialogButton('Desvincular'))
  await sleep(SETTLE_MS * 4)
  verify('falha: vincular e desvincular em seguida termina em Backlog sem plano (coluna e plano em ordem)', (await itemColumn('UN1')) === 'Backlog' && (await planOfItem('UN1')).state === 'vazio', { column: await itemColumn('UN1'), plan: (await planOfItem('UN1')).state })
  await closePlanDialog()

  // crit 4: chip Ready do "Mover para"
  for (const [id, label] of [['MV0', 'vazio'], ['MV1', 'proposto']]) {
    await openItemModal(id)
    const chip = await modalChipState('Ready')
    const text = await modalText()
    verify(`crit 4: item ${label} sem plano revisado → chip "Ready" DESABILITADO e a dica "${READY_HINT}"`, chip?.disabled === true && text.includes(READY_HINT), { chip, hint: text.includes(READY_HINT) })
    await closeModal()
  }
  await openItemModal('MV2')
  const mv2 = await modalChipState('Ready')
  const mv2Text = await modalText()
  verify('crit 4: item com plano revisado em Backlog → chip "Ready" habilitado e sem a dica', mv2?.disabled === false && !mv2Text.includes(READY_HINT), { chip: mv2 })
  await clickElement(`[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Ready')`)
  await sleep(SETTLE_MS * 3)
  verify('crit 4: clicar no chip habilitado move o item a Ready', (await itemColumn('MV2')) === 'Ready', { column: await itemColumn('MV2') })
  await closeModal()
  await openItemModal('RD0')
  const rd0 = await modalText()
  verify('crit 6: item que já estava em Ready (sem plano) continua em Ready, sem "Iniciar" no card e sem migração', (await itemColumn('RD0')) === 'Ready' && !(await hasIniciar('RD0')) && !rd0.includes('Delegar a'), { column: await itemColumn('RD0') })
  await closeModal()

  // crit 5: Iniciar no card e no modal (sem "Rodar"), Delegar a outro agente
  fake.reset({ delayMs: PB9_FLOW_DELAY_MS })
  await clickElement(iniciarButton('IN1'))
  await waitUntilTrue(async () => (await itemColumn('IN1')) === 'In progress', 'Iniciar do card move para In progress', 20000)
  await waitUntilTrue(() => runCalls().length >= 1, 'chamada ao CLI do Iniciar do card', 60000)
  let call = runCalls()[0]
  verify('crit 5: "Iniciar" no CARD roda com o agente do plano (Ember) e o pedido é "Execute o item …"', call.role.startsWith('You are Ember') && call.message.includes('Execute o item "Título IN1"'), { role: call.role.slice(0, 30), msg: call.message.slice(-120) })
  await waitUntilTrue(async () => (await itemColumn('IN1')) === 'In review', 'IN1 termina em In review', 90000)
  verify('crit 5: ao terminar o item vai a In review (54)', (await itemColumn('IN1')) === 'In review', await itemColumn('IN1'))
  await waitIdle('Iniciar do card termina', 90000)

  fake.reset({ delayMs: PB9_FLOW_DELAY_MS })
  await openItemModal('IN2')
  const labels = await modalButtonLabels()
  verify('crit 5: no modal o botão principal diz "Iniciar" (não "Rodar") e há o rótulo "Delegar a" com só o outro agente (Vexa)', (await modalMainLabel()) === 'Iniciar' && !labels.includes('Rodar') && (await modalText()).includes('Delegar a') && labels.includes('Vexa') && !labels.includes('Ember'), { main: await modalMainLabel(), labels })
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
  await waitUntilTrue(() => runCalls().length >= 1, 'chamada do Iniciar do modal', 60000)
  call = runCalls()[0]
  verify('crit 5: "Iniciar" no MODAL roda com o agente do plano (Ember)', call.role.startsWith('You are Ember') && call.message.includes('Execute o item "Título IN2"'), { role: call.role.slice(0, 30) })
  await closeModal()
  await waitIdle('Iniciar do modal termina', 90000)

  fake.reset({ delayMs: PB9_FLOW_DELAY_MS })
  await openItemModal('DG1')
  await clickElement(`[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Vexa')`)
  await waitUntilTrue(() => runCalls().length >= 1, 'chamada do Delegar a Vexa', 60000)
  call = runCalls()[0]
  verify('crit 5: "Delegar a Vexa" roda o item com o Vexa (papel "Frontend Developer"), não com o agente do plano', call.role.startsWith('You are Vexa') && call.message.includes('Execute o item "Título DG1"'), { role: call.role.slice(0, 30) })
  await closeModal()
  await waitIdle('Delegar a Vexa termina', 90000)

  // duplo clique em Delegar: o segundo é bloqueado por canRun
  fake.reset({ delayMs: PB9_FLOW_DELAY_MS })
  await openItemModal('DG2')
  await evaluate(`(() => { const chip = [...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Vexa'); chip.click(); chip.click() })()`)
  await waitUntilTrue(() => runCalls().length >= 1, 'chamada do Delegar (duplo clique)', 60000)
  await sleep(SETTLE_MS * 4)
  verify('falha: duplo clique em "Delegar a Vexa" envia um só pedido (o segundo é bloqueado)', runCalls().length === 1, runCalls().length)
  await closeModal()
  await waitIdle('duplo clique termina', 90000)

  // delegar com o Vexa pausado: o pedido espera e roda ao retomar
  fake.reset({})
  await evaluate(`${STORE('agentControl')}.pause('vexa')`)
  await waitUntilTrue(() => evaluate(`${STORE('agentControl')}.isPaused('vexa')`), 'Vexa pausado')
  await openItemModal('DG3')
  await clickElement(`[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Vexa')`)
  await sleep(SETTLE_MS * 6)
  verify('crit 5: delegar a um agente PAUSADO — o item vai a In progress e o pedido espera (nada chegou ao CLI)', (await itemColumn('DG3')) === 'In progress' && runCalls().length === 0, { column: await itemColumn('DG3'), calls: runCalls().length })
  await closeModal()
  await evaluate(`${STORE('agentControl')}.resume('vexa')`)
  await waitUntilTrue(() => runCalls().length >= 1, 'pedido delegado roda ao retomar', 60000)
  await waitUntilTrue(async () => (await itemColumn('DG3')) === 'In review', 'DG3 termina', 90000)
  verify('crit 5: ao retomar o Vexa o pedido roda com o Vexa e o item termina em In review', runCalls()[0].role.startsWith('You are Vexa') && (await itemColumn('DG3')) === 'In review', { role: runCalls()[0].role.slice(0, 20) })
  await waitIdle('pausado termina', 90000)

  // delegar com o Vexa ocupado (fila da 54)
  fake.reset({ delayMs: 8000 })
  await evaluate(`${STORE('team')}.send('pb9 voo do vexa', 'vexa')`)
  await waitUntilTrue(async () => (await teamSnapshot()).states.vexa === 'thinking', 'Vexa ocupado', 30000)
  await openItemModal('DG4')
  await clickElement(`[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Vexa')`)
  await waitUntilTrue(async () => (await itemColumn('DG4')) === 'In progress', 'DG4 em In progress', 20000)
  await closeModal()
  await waitUntilTrue(async () => (await itemColumn('DG4')) === 'In review', 'DG4 termina depois da fila do Vexa', 120000)
  verify('crit 5: delegar com o Vexa ocupado → o item espera na fila dele, roda depois e termina em In review (a 54 não regrediu)', runCalls().some((c) => c.role.startsWith('You are Vexa')) && (await itemColumn('DG4')) === 'In review', { calls: runCalls().length, column: await itemColumn('DG4') })
  await waitIdle('ocupado termina', 120000)

  // crit 6: falha devolve a Ready
  fake.reset({ fail: { match: 'Execute o item "Título FL1"', text: 'falha injetada no Iniciar' } })
  await clickElement(iniciarButton('FL1'))
  await waitUntilTrue(async () => (await itemColumn('FL1')) === 'Ready' && runCalls().length === 0 && (await evaluate(`${STORE('runItem')}.isRunning('FL1')`)) === false, 'FL1 volta a Ready depois da falha', 40000)
  await sleep(SETTLE_MS * 3)
  info = await cardInfo('FL1')
  verify('crit 6: falha do agente devolve o item a Ready (54) e o card volta a mostrar "Iniciar"', (await itemColumn('FL1')) === 'Ready' && (await hasIniciar('FL1')) === true, { column: await itemColumn('FL1') })
  await waitIdle('falha termina')

  // card "Iniciar" com o modal aberto: openId bloqueia
  fake.reset({})
  await openItemModal('BLK')
  await evaluate(`${iniciarButton('BLK')}.click()`)
  await sleep(SETTLE_MS * 4)
  verify('falha: "Iniciar" do card com o modal aberto não roda (openId bloqueia) — item continua em Ready e nada vai ao CLI', (await itemColumn('BLK')) === 'Ready' && runCalls().length === 0, { column: await itemColumn('BLK'), calls: runCalls().length })
  await closeModal()
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function openPlanDialog(id) {
  await evaluate(`${STORE('itemPlan')}.openDialog(${JSON.stringify(id)}, 'pedir')`)
  await waitUntilTrue(async () => (await dialogView()).count === 1, `janela do plano de ${id}`)
  await sleep(SETTLE_MS)
}

async function planDialogOf(id) {
  await openPlanDialog(id)
  return planDialogText()
}

// ------------------------------------------------------------------ LAYOUT (cards do backlog e barra de ação)

const LAYOUT_WIDTHS = [900, 1024, 1280]
const LAYOUT_HEIGHT = 891
const COLUMN_TITLES = ['Backlog', 'Ready', 'In progress', 'In review', 'Done']
const CHIP_HEIGHT_PX = 24
const SUBPIXEL_PX = 1
const DONE_HOLD_MS = 15000
const DONE_TOLERANCE_MS = 3000
const REST_LABEL = 'Tudo em dia · nada rodando'
const DONE_LABEL = 'Pedido concluído · tudo certo'
const WORKING_LABEL = 'Ember trabalhando · um agente'
const ERROR_LABEL = 'Algo quebrou · o último pedido falhou'
const NEEDS_LABEL = 'Precisa de você'
const COLLAPSE_SAMPLE_MS = 700
const LONG_TITLE = 'Implementar o fechamento mensal com conciliação bancária automática e exportação para o sistema contábil sem perder lançamentos'
const LONG_WORD_TITLE = 'Refatoração_do_módulo_de_conciliação_bancária_automática_com_exportação_contábil_integrada'
const ALL_TAGS = ['bug', 'urgente', 'ui', 'backend', 'ideia', 'divida', 'cliente']
const mouse = async (type, x, y) => send('Input.dispatchMouseEvent', { type, x, y, button: 'none' })

const setViewport = (width) => send('Emulation.setDeviceMetricsOverride', { width, height: LAYOUT_HEIGHT, deviceScaleFactor: 1, mobile: false })
const clearViewport = () => send('Emulation.clearDeviceMetricsOverride')

const pageMetrics = () =>
  evaluate(`(() => {
    const doc = document.scrollingElement
    const grid = document.querySelector('[role="list"][aria-label="Colunas do backlog"]')
    const chain = []
    for (let el = grid; el && el !== document.body; el = el.parentElement) {
      if (el.scrollWidth > el.clientWidth + ${SUBPIXEL_PX}) chain.push({ tag: el.tagName, cls: String(el.className).slice(0, 60), scrollWidth: el.scrollWidth, clientWidth: el.clientWidth })
    }
    const beyond = [...document.querySelectorAll('body *')].filter((el) => el.getBoundingClientRect().right > window.innerWidth + ${SUBPIXEL_PX} && getComputedStyle(el).position !== 'fixed').slice(0, 5).map((el) => String(el.tagName) + '.' + String(el.className).slice(0, 40))
    const sections = ${JSON.stringify(COLUMN_TITLES)}.map((name) => {
      const section = document.querySelector('section[aria-label="' + name + '"]')
      const r = section?.getBoundingClientRect()
      return section ? { name, left: Math.round(r.left), right: Math.round(r.right), width: Math.round(r.width) } : { name, missing: true }
    })
    return { innerWidth: window.innerWidth, docScrollWidth: doc.scrollWidth, docClientWidth: doc.clientWidth, overflowChain: chain, beyond, sections, hasHorizontalScrollbar: doc.scrollWidth > doc.clientWidth + ${SUBPIXEL_PX} }
  })()`)

const cardMetrics = () =>
  evaluate(`(() => [...document.querySelectorAll('article')].map((a) => {
    const r = a.getBoundingClientRect()
    const title = a.querySelector('h3')
    const tr = title?.getBoundingClientRect()
    const chip = [...a.querySelectorAll('footer span.rounded-chip')].at(-1)
    const cr = chip?.getBoundingClientRect()
    const tags = [...a.querySelectorAll('ul li')].map((li) => ({ right: li.getBoundingClientRect().right, clipped: li.scrollWidth > li.clientWidth + ${SUBPIXEL_PX} }))
    return {
      id: a.querySelector('header span')?.textContent.trim(),
      column: a.closest('section[aria-label]')?.getAttribute('aria-label'),
      width: Math.round(r.width * 10) / 10,
      titleVisible: Boolean(title) && tr.height > 0 && tr.right <= r.right + ${SUBPIXEL_PX} && title.scrollWidth <= title.clientWidth + ${SUBPIXEL_PX},
      titleText: title?.textContent.trim().slice(0, 24),
      tagCount: tags.length,
      tagsInside: tags.every((t) => t.right <= r.right + ${SUBPIXEL_PX} && !t.clipped),
      chipText: chip?.textContent.trim() ?? null,
      chipClipped: chip ? chip.scrollWidth > chip.clientWidth + ${SUBPIXEL_PX} : null,
      chipWrapped: chip ? chip.getClientRects().length > 1 || cr.height > ${CHIP_HEIGHT_PX} + ${SUBPIXEL_PX} : null,
      chipInside: chip ? cr.right <= r.right + ${SUBPIXEL_PX} && cr.left >= r.left - ${SUBPIXEL_PX} : null,
      authorShown: a.innerText.includes('Kayke'),
      cardOverflow: a.scrollWidth > a.clientWidth + ${SUBPIXEL_PX},
    }
  }))()`)

async function layoutPart1(projectA) {
  const tagsAll = ALL_TAGS
  const defs = [
    ['LB-1', { title: LONG_TITLE, tags: tagsAll, feature: 'Pagamento via Pix', type: 'feature', description: 'Descrição longa do item para conferir o corte em duas linhas dentro do card estreito sem quebrar o layout da coluna', parent: 'Épico de fechamento financeiro mensal' }, null],
    ['LB-2', { title: LONG_WORD_TITLE, tags: ['bug', 'urgente'], state: 'triagem' }, null],
    ['LB-3', { title: 'Item com proposta', tags: ['ui'] }, { state: 'proposto', proposal: 'Proposta do agente com texto relativamente longo para a linha do plano', agent: 'ember' }],
    ['LB-4', { title: 'Item com plano não revisado', tags: ['ideia', 'divida', 'cliente'] }, { state: 'vinculado', plan: { id: 'PLAN-L', name: 'Plano muito longo de conciliação bancária', meta: 'rascunho' }, agent: 'ember' }],
    ['LR-1', { title: LONG_TITLE, column: 'Ready', tags: tagsAll }, { state: 'vinculado', plan: PLAN, agent: 'ember' }],
    ['LR-2', { title: 'Ready sem plano', column: 'Ready', tags: ['backend'] }, null],
    ['LV-1', { title: LONG_TITLE, column: 'In review', tags: ['bug', 'ui', 'backend'] }, null],
    ['LD-1', { title: LONG_WORD_TITLE, column: 'Done', tags: tagsAll, type: 'feature', feature: 'Checkout' }, null],
  ]
  const rejected = []
  for (const [id, extra, plan] of defs) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === defs.length, 'cartões semeados')
  const ip = await seedItem(projectA.id, item('LP-1', { title: LONG_TITLE, column: 'In progress', tags: ['urgente', 'ui'] }))
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === defs.length + 1, 'cartão em andamento semeado')
  verify('semeadura: itens com título longo, palavra longa, 7 etiquetas, descrição, pai e plano em todas as colunas aceitos', rejected.length === 0 && ip === null, { rejected, ip })

  const summary = []
  for (const width of LAYOUT_WIDTHS) {
    await setViewport(width)
    await sleep(SETTLE_MS * 3)
    await openBacklog()
    const page = await pageMetrics()
    const cards = await cardMetrics()
    const widths = cards.map((card) => card.width)
    const minWidth = Math.min(...widths)
    summary.push({ width, minCard: minWidth, maxCard: Math.max(...widths), column: Math.min(...page.sections.map((s) => s.width ?? Infinity)) })
    verify(`PARTE 1 · ${width}px: a página não tem barra de rolagem horizontal (documento e cadeia da grade sem estouro, nada além da janela)`, page.hasHorizontalScrollbar === false && page.overflowChain.length === 0 && page.beyond.length === 0, { doc: [page.docScrollWidth, page.docClientWidth], chain: page.overflowChain, beyond: page.beyond })
    verify(`PARTE 1 · ${width}px: as cinco colunas aparecem inteiras dentro da janela`, page.sections.length === 5 && page.sections.every((s) => !s.missing && s.left >= 0 && s.right <= page.innerWidth && s.width > 0), page.sections)
    verify(`PARTE 1 · ${width}px: cada card mostra título inteiro (sem estouro), etiquetas dentro do card e o estado`, cards.length === defs.length + 1 && cards.every((c) => c.titleVisible && c.tagsInside && c.chipText !== null && !c.cardOverflow), cards.filter((c) => !(c.titleVisible && c.tagsInside && c.chipText !== null && !c.cardOverflow)).map((c) => ({ id: c.id, title: c.titleVisible, tags: c.tagsInside, chip: c.chipText, overflow: c.cardOverflow })))
    verify(`PARTE 1 · ${width}px: o chip do estado não corta nem quebra e fica dentro do card (menor card ${minWidth}px)`, cards.every((c) => c.chipClipped === false && c.chipWrapped === false && c.chipInside === true), cards.filter((c) => c.chipClipped || c.chipWrapped || !c.chipInside).map((c) => ({ id: c.id, chip: c.chipText, clipped: c.chipClipped, wrapped: c.chipWrapped, inside: c.chipInside, width: c.width })))
    verify(`PARTE 1 · ${width}px: o autor saiu da densidade normal (nenhum card mostra "Kayke" nem iniciais no rodapé)`, cards.every((c) => !c.authorShown), cards.filter((c) => c.authorShown).map((c) => c.id))
    await screenshot(`backlog-${width}`)
  }
  await clearViewport()
  verify('PARTE 1 · medidas: largura mínima do card por largura da janela', true, summary)
  writeFileSync(join(OUT_DIR, 'layout-medidas-cards.json'), JSON.stringify(summary, null, 2))
  return summary
}

const barState = () =>
  evaluate(`(() => {
    const form = document.querySelector('form')
    const label = form.querySelector('span[title]')
    const cs = getComputedStyle(label)
    const store = ${STORE('teamStatus')}
    return {
      status: store.status,
      text: label.textContent.trim(),
      title: label.getAttribute('title'),
      truncated: label.scrollWidth > label.clientWidth + ${SUBPIXEL_PX},
      textOverflow: cs.textOverflow,
      pill: Math.round(form.getBoundingClientRect().width),
      labelWidth: label.clientWidth,
      scrollWidth: label.scrollWidth,
      checkIcon: Boolean(document.querySelector('[data-testid="decisions-button"] svg')),
      count: document.querySelector('[data-testid="decisions-count"]')?.textContent.trim() ?? null,
    }
  })()`)

async function parkMouse() {
  await mouse('mouseMoved', 6, 6)
  await evaluate('document.activeElement?.blur()')
  await sleep(SETTLE_MS * 2)
}

async function sampleCollapse(from) {
  await evaluate(`(() => {
    const form = document.querySelector('form')
    const label = form.querySelector('span[title]')
    window.__sampler = () => {
      window.__frames = []
      const start = performance.now()
      const tick = () => {
        const t = performance.now() - start
        const cs = getComputedStyle(label)
        window.__frames.push({ t: Math.round(t), truncated: label.scrollWidth > label.clientWidth + ${SUBPIXEL_PX}, ellipsis: cs.textOverflow === 'ellipsis', overflow: cs.overflow, pill: Math.round(form.getBoundingClientRect().width), labelWidth: label.clientWidth, scrollWidth: label.scrollWidth })
        if (t < ${COLLAPSE_SAMPLE_MS}) requestAnimationFrame(tick)
      }
      requestAnimationFrame(tick)
    }
  })()`)
  const box = await evaluate(`(() => { const r = document.querySelector('form').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })()`)
  await mouse('mouseMoved', box.x, box.y)
  await sleep(SETTLE_MS * 3)
  const expandedState = await barState()
  await evaluate('window.__sampler()')
  await mouse('mouseMoved', 6, 6)
  const shots = []
  for (let index = 0; index < 2; index += 1) {
    const { data } = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: LAYOUT_HEIGHT - 190, width: 1280, height: 190, scale: 1 } })
    writeFileSync(join(OUT_DIR, `LAYOUT-barra-saida-${from}-${index}.png`), Buffer.from(data, 'base64'))
    shots.push(index)
  }
  await sleep(COLLAPSE_SAMPLE_MS)
  const frames = await evaluate('window.__frames')
  const settled = await barState()
  return { expandedState, frames, settled, shots: shots.length }
}

async function layoutPart2(projectA) {
  await setViewport(1280)
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS * 2)
  await parkMouse()
  fake.reset({})

  // texto curto: sem corte e com tooltip, nas três larguras (estado em repouso)
  for (const width of LAYOUT_WIDTHS) {
    await setViewport(width)
    await sleep(SETTLE_MS * 3)
    await parkMouse()
    const rest = await barState()
    verify(`PARTE 2 · ${width}px, repouso: o texto curto "${REST_LABEL}" não é cortado com "…" e o tooltip (title) traz o texto completo`, rest.status === 'rest' && rest.text === REST_LABEL && rest.title === REST_LABEL && rest.truncated === false, rest)
  }
  await setViewport(1280)
  await sleep(SETTLE_MS * 3)
  await parkMouse()

  // check só em pedido concluído
  let state = await barState()
  verify('PARTE 2 · "Tudo em dia" (repouso) NÃO mostra o check verde', state.status === 'rest' && state.checkIcon === false, state)
  fake.reset({ delayMs: 4000 })
  await evaluate(`${STORE('team')}.send('pb layout um', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'working', 'barra em working', 20000)
  await parkMouse()
  state = await barState()
  verify('PARTE 2 · trabalhando: sem check, texto sem corte e com tooltip completo', state.checkIcon === false && state.text === WORKING_LABEL && state.title === WORKING_LABEL && state.truncated === false, state)
  await waitUntilTrue(async () => (await barState()).status === 'done', 'barra em done', 60000)
  const firstDoneAt = Date.now()
  await parkMouse()
  state = await barState()
  verify('PARTE 2 · pedido concluído: o check verde aparece (barra sem hover), texto sem corte e tooltip completo', state.checkIcon === true && state.text === DONE_LABEL && state.title === DONE_LABEL && state.truncated === false, state)
  await screenshot('barra-concluido')

  // volta ao normal depois de DONE_HOLD_MS de inatividade
  await waitUntilTrue(async () => (await barState()).status === 'rest', 'barra volta a rest', DONE_HOLD_MS + 10000)
  const restAfter = Date.now() - firstDoneAt
  state = await barState()
  verify(`PARTE 2 · inatividade: depois de ~${DONE_HOLD_MS / 1000}s o estado volta a "Tudo em dia" e o check some`, Math.abs(restAfter - DONE_HOLD_MS) <= DONE_TOLERANCE_MS && state.checkIcon === false && state.text === REST_LABEL, { restAfterMs: restAfter, state })

  // mudar de estado: concluído → trabalhando → concluído de novo reinicia a contagem (não herda o timer antigo)
  fake.reset({ delayMs: 3000 })
  await evaluate(`${STORE('team')}.send('pb layout dois', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'working', 'working (2)', 20000)
  await waitUntilTrue(async () => (await barState()).status === 'done', 'done (2)', 60000)
  const secondDoneAt = Date.now()
  fake.reset({ delayMs: 6000 })
  await sleep(4000)
  await evaluate(`${STORE('team')}.send('pb layout tres', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'working', 'working (3) durante o done', 20000)
  state = await barState()
  verify('PARTE 2 · mudar de estado: concluído → trabalhando troca o texto e some com o check na hora', state.status === 'working' && state.checkIcon === false && state.text === WORKING_LABEL, state)
  await waitUntilTrue(async () => (await barState()).status === 'done', 'done (3)', 60000)
  const thirdDoneAt = Date.now()
  await waitUntilTrue(async () => (await barState()).status === 'rest', 'rest depois do done (3)', DONE_HOLD_MS + 10000)
  const restAfterThird = Date.now() - thirdDoneAt
  verify(`PARTE 2 · o novo "concluído" reinicia a contagem: volta a repouso ~${DONE_HOLD_MS / 1000}s depois do SEU término (não do anterior)`, Math.abs(restAfterThird - DONE_HOLD_MS) <= DONE_TOLERANCE_MS && Date.now() - secondDoneAt > restAfterThird, { restAfterMs: restAfterThird })

  // erro e "precisa de você": sem check, texto sem corte
  fake.reset({ fail: { match: 'pb layout erro', text: 'falha simulada' } })
  await evaluate(`${STORE('team')}.send('pb layout erro', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'error', 'barra em error', 40000)
  await parkMouse()
  state = await barState()
  verify('PARTE 2 · erro: sem check, texto longo ("Algo quebrou · o último pedido falhou") sem "…" e com tooltip completo', state.checkIcon === false && state.text === ERROR_LABEL && state.title === ERROR_LABEL && state.truncated === false, state)
  const errorFrames = await sampleCollapse('erro')
  const errorEllipsis = errorFrames.frames.filter((frame) => frame.truncated && frame.ellipsis)
  verify(`PARTE 2 · saída do hover (erro, texto longo): nenhum dos ${errorFrames.frames.length} quadros mostra "…" antes de ajustar`, errorFrames.frames.length > 5 && errorEllipsis.length === 0, { ellipsisFrames: errorEllipsis.slice(0, 3), total: errorFrames.frames.length })
  writeFileSync(join(OUT_DIR, 'layout-quadros-saida-erro.json'), JSON.stringify(errorFrames, null, 2))
  await waitFlowQuiet()
  fake.reset({})
  await evaluate(`${STORE('team')}.send('pb layout ok', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'done', 'done depois do erro', 60000)
  await parkMouse()

  // saída do hover nos estados concluído e repouso
  const doneFrames = await sampleCollapse('concluido')
  const doneEllipsis = doneFrames.frames.filter((frame) => frame.truncated && frame.ellipsis)
  verify(`PARTE 2 · saída do hover (concluído): nenhum dos ${doneFrames.frames.length} quadros mostra "…" antes de ajustar`, doneFrames.frames.length > 5 && doneEllipsis.length === 0, { ellipsisFrames: doneEllipsis.slice(0, 3), total: doneFrames.frames.length })
  verify('PARTE 2 · saída do hover (concluído): depois de assentar, o texto cabe inteiro (sem corte) e o check volta', doneFrames.settled.truncated === false && doneFrames.settled.checkIcon === true, doneFrames.settled)
  writeFileSync(join(OUT_DIR, 'layout-quadros-saida-concluido.json'), JSON.stringify(doneFrames, null, 2))
  await waitUntilTrue(async () => (await barState()).status === 'rest', 'rest para o hover', DONE_HOLD_MS + 10000)
  await parkMouse()
  const restFrames = await sampleCollapse('repouso')
  const restEllipsis = restFrames.frames.filter((frame) => frame.truncated && frame.ellipsis)
  verify(`PARTE 2 · saída do hover (repouso): nenhum dos ${restFrames.frames.length} quadros mostra "…" antes de ajustar`, restFrames.frames.length > 5 && restEllipsis.length === 0, { ellipsisFrames: restEllipsis.slice(0, 3), total: restFrames.frames.length })
  const widths = restFrames.frames.map((frame) => frame.pill)
  verify('PARTE 2 · quadros registrados: a pílula encolhe de forma contínua ao sair do hover (largura inicial > final) e o texto fica sem corte no fim', widths[0] > widths.at(-1) && restFrames.settled.truncated === false, { first: widths[0], last: widths.at(-1), frames: restFrames.frames.length })
  writeFileSync(join(OUT_DIR, 'layout-quadros-saida-repouso.json'), JSON.stringify(restFrames, null, 2))

  // precisa de você
  await evaluate(`${STORE('decisions')}.apply({ type: 'decision', id: 9901, agent: 'ember', kind: 'aprovacao', title: 'Aprovar layout', detail: '', options: [], projectId: ${projectA.id}, itemId: null })`)
  await waitUntilTrue(async () => (await barState()).status === 'needs-you', 'barra em needs-you', 15000)
  await parkMouse()
  state = await barState()
  verify('PARTE 2 · precisa de você: o contador de decisões aparece no lugar do check, texto sem corte e com tooltip', state.checkIcon === false && state.count === '1' && state.text === NEEDS_LABEL && state.title === NEEDS_LABEL && state.truncated === false, state)
  await evaluate(`${STORE('decisions')}.pending = []`)
  await clearViewport()
}

async function waitFlowQuiet() {
  await waitUntilTrue(async () => { const snap = await teamSnapshot(); return snap.queue.length === 0 && !['sending', 'thinking'].includes(snap.states.ember) && !['sending', 'thinking'].includes(snap.states.vexa) }, 'agentes quietos', 60000)
}

async function layout() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await send('Page.enable')
  await openBacklog()
  await layoutPart1(projectA)
  await layoutPart2(projectA)
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

// ------------------------------------------------------------------ CORRECOES (barra, balão, Iniciar, "Outro…", histórico de respostas)

const TRAILING_GAP_PX = 3
const MANY_ANSWERS = 205
const ANSWER_LOG_LIMIT = 200
const OTHER_DRAFT_ESC = 'rascunho confirmado com Esc'
const OTHER_DRAFT_CLOSE = 'rascunho confirmado com Fechar'
const OTHER_DRAFT_OVERLAY = 'rascunho confirmado clicando fora'
const OTHER_QUESTIONS = () => [
  { id: 'o1', text: 'Primeira pergunta?', options: ['Sim', 'Não'] },
  { id: 'o2', text: 'Segunda pergunta?', options: ['Sim', 'Não'] },
  { id: 'o3', text: 'Terceira pergunta?', options: ['Sim', 'Não'] },
]

// Vão à direita da pílula: espaço entre o último filho visível e a borda interna da pílula.
const pillGap = () =>
  evaluate(`(() => {
    const form = document.querySelector('form')
    const box = form.getBoundingClientRect()
    const style = getComputedStyle(form)
    const visible = [...form.children].filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden' })
    const last = visible.at(-1)
    const lastBox = last.getBoundingClientRect()
    const first = visible[0].getBoundingClientRect()
    return {
      pill: Math.round(box.width),
      leftGap: Math.round((first.left - box.left - parseFloat(style.paddingLeft)) * 10) / 10,
      rightGap: Math.round((box.right - parseFloat(style.paddingRight) - lastBox.right) * 10) / 10,
      lastTag: last.tagName + '.' + String(last.className).slice(0, 40),
      decisionsButton: Boolean(document.querySelector('[data-testid="decisions-button"]')),
      children: visible.map((el) => el.tagName + ':' + Math.round(el.getBoundingClientRect().width)),
    }
  })()`)

const runButtonState = () => evaluate(`(() => { const b = document.querySelector('[data-testid="run-item"]'); return b ? { text: b.textContent.trim(), disabled: b.disabled || b.getAttribute('aria-disabled') === 'true' } : null })()`)
const delegateChips = () => evaluate(`[...document.querySelectorAll('[role="dialog"] button')].filter((b) => ['Vexa', 'Ember'].includes(b.textContent.trim())).map((b) => ({ text: b.textContent.trim(), disabled: b.disabled || b.getAttribute('aria-disabled') === 'true' }))`)

async function pickOther(index, text) {
  await clickQuestionChip(index, OTHER)
  await sleep(SETTLE_MS)
  await clickElement(answerInput(index))
  await evaluate(`${answerInput(index)}.focus()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}

async function correcoes() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message) + ' @ ' + String(e.filename).split('/').slice(-2).join('/') + ':' + e.lineno + ' | ' + String(e.error?.stack).split('\\n').slice(0, 5).join(' / '))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason) + ' | ' + String(e.reason?.stack).split('\\n').slice(0, 5).join(' / ')))`)
  fake.reset({})
  const { projectA } = await setupProjects()
  await selectProject(projectA.id)
  await openBacklog()
  const seeded = [
    ['IN-U', { column: 'Backlog' }, { state: 'vinculado', plan: OTHER_META_PLAN, agent: 'ember' }],
    ['IN-R', { column: 'Backlog' }, REVIEWED_LINKED],
    ['RD-U', { column: 'Ready' }, OTHER_LINKED],
    ['RD-R', { column: 'Ready' }, REVIEWED_LINKED],
    ['OT-1', { questions: OTHER_QUESTIONS() }, null],
    ['MANY', {}, null],
  ]
  const rejected = []
  for (const [id, extra, plan] of seeded) {
    const failure = await seedItem(projectA.id, item(id, extra))
    if (failure) rejected.push(failure)
    if (plan) await seedPlan(projectA.id, id, plan)
  }
  verify('semeadura: itens das correções aceitos', rejected.length === 0, rejected)
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'cartões semeados')

  // ===== 1) pílula minimizada sem vão à direita
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS * 2)
  await parkMouse()
  let gap = await pillGap()
  verify('1) repouso minimizado: o botão de decisões não existe e não há vão à direita da pílula (vão ≤ 3 px)', gap.decisionsButton === false && gap.rightGap <= TRAILING_GAP_PX, gap)
  await screenshot('pilula-repouso')
  fake.reset({ delayMs: 4000 })
  await evaluate(`${STORE('team')}.send('pb correcoes trabalhando', 'ember')`)
  await waitUntilTrue(async () => (await barState()).status === 'working', 'barra em working', 20000)
  await parkMouse()
  gap = await pillGap()
  verify('1) trabalhando minimizado: sem botão de decisões e sem vão à direita', gap.decisionsButton === false && gap.rightGap <= TRAILING_GAP_PX, gap)
  await waitUntilTrue(async () => (await barState()).status === 'done', 'barra em done', 60000)
  await parkMouse()
  gap = await pillGap()
  verify('1) concluído minimizado: o botão com o check aparece e a pílula o acompanha sem vão', gap.decisionsButton === true && gap.rightGap <= TRAILING_GAP_PX, gap)
  await waitUntilTrue(async () => (await barState()).status === 'rest', 'barra volta a rest', 25000)
  await mouse('mouseMoved', 6, 6)
  await evaluate('document.activeElement?.blur()')
  const restStart = Date.now()
  const restGap = await waitUntilTrue(async () => { const g = await pillGap(); return !g.decisionsButton ? g : false }, 'botão some no repouso', 6000).catch(() => null)
  gap = restGap ?? (await pillGap())
  verify('1) depois do concluído, de volta ao repouso: o botão some e o vão não reaparece', gap.decisionsButton === false && gap.rightGap <= TRAILING_GAP_PX, { collapseMs: Date.now() - restStart, gap })
  await evaluate(`${STORE('decisions')}.apply({ type: 'decision', id: 9801, agent: 'ember', kind: 'aprovacao', title: 'Aprovar correções', detail: '', options: [], projectId: ${projectA.id}, itemId: null })`)
  await waitUntilTrue(async () => (await barState()).status === 'needs-you', 'needs-you', 15000)
  await parkMouse()
  gap = await pillGap()
  verify('1) com decisão pendente minimizada: o botão com o contador aparece sem vão', gap.decisionsButton === true && gap.rightGap <= TRAILING_GAP_PX, gap)
  await evaluate(`${STORE('decisions')}.pending = []`)
  await sleep(SETTLE_MS * 2)
  await parkMouse()
  const box = await evaluate(`(() => { const r = document.querySelector('form').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })()`)
  const hoverStart = Date.now()
  await mouse('mouseMoved', box.x, box.y)
  const hovered = await waitUntilTrue(async () => { const g = await pillGap(); return g.decisionsButton ? g : false }, 'botão de decisões no hover', 6000).catch(() => null)
  const hoverMs = Date.now() - hoverStart
  gap = hovered ?? (await pillGap())
  verify('1) com o mouse sobre a pílula (expandida) o botão de decisões aparece', gap.decisionsButton === true, { hoverMs, gap })
  const leaveStart = Date.now()
  await mouse('mouseMoved', 6, 6)
  await evaluate('document.activeElement?.blur()')
  const left = await waitUntilTrue(async () => { const g = await pillGap(); return !g.decisionsButton ? g : false }, 'botão some depois do hover', 6000).catch(() => null)
  const leaveMs = Date.now() - leaveStart
  gap = left ?? (await pillGap())
  verify('1) ao sair do hover a pílula volta sem vão e sem o botão', gap.decisionsButton === false && gap.rightGap <= TRAILING_GAP_PX, { leaveMs, gap })

  // ===== 2) balão "Mandado para X" não aparece com a aba Conversas aberta
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS * 2)
  await clearBalloons()
  fake.reset({ delayMs: 2500 })
  const queueBefore = (await teamSnapshot()).queue.length
  await composerSend('@vexa pb correcoes na aba conversas')
  await waitUntilTrue(async () => fakeSaw('pb correcoes na aba conversas') || (await teamSnapshot()).states.vexa !== 'idle', 'pedido da aba Conversas foi aceito', 30000)
  await sleep(SETTLE_MS * 4)
  let view = await balloonView()
  verify('2) aba Conversas aberta: o pedido pela barra é aceito e NÃO mostra balão "Mandado para X" (atual e fila de balões vazios)', view.id === null && view.queued.length === 0 && view.dom === null && (await currentPage()) === 'work-hub', { id: view.id, queued: view.queued, page: await currentPage(), queueBefore })
  verify('2) o pedido aparece na própria conversa (feed do time)', (await evaluate(`${STORE('team')}.feed.some((e) => e.type === 'message' && e.from === 'user' && e.text.includes('pb correcoes na aba conversas'))`)) === true, 'feed')
  await waitFlowQuiet()
  await goTo('backlog')
  await sleep(SETTLE_MS * 2)
  fake.reset({})
  view = await sendAndWaitBalloon('@vexa pb correcoes fora de conversas')
  verify('2) fora da aba Conversas (backlog): o balão "Mandado para Vexa" aparece', view.title === 'Mandado para Vexa' && view.kind === 'request', { title: view.title, text: view.text, page: await currentPage() })
  await clearBalloons()
  await waitFlowQuiet()
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await clearBalloons()
  fake.reset({})
  await evaluate(`${STORE('agentControl')}.pause('vexa')`)
  await composerSend('@vexa pb correcoes pausado em conversas')
  await sleep(SETTLE_MS * 6)
  view = await balloonView()
  verify('2) aba Conversas, agente pausado (pedido fica na fila): também sem balão', view.id === null && view.queued.length === 0, { id: view.id, queued: view.queued.length, queue: (await teamSnapshot()).queue.length })
  await evaluate(`${STORE('agentControl')}.resume('vexa')`)
  await waitFlowQuiet()

  // ===== 3) Iniciar só com plano revisado
  await openBacklog()
  await openItemModal('IN-U')
  let run = await runButtonState()
  verify('3) Backlog, plano vinculado NÃO revisado (meta "rascunho"): o botão "Iniciar" do modal fica desabilitado', run?.text === 'Iniciar' && run.disabled === true, run)
  await closeModal()
  await openItemModal('IN-R')
  run = await runButtonState()
  verify('3) Backlog, plano revisado ("proposta aceita"): o botão "Iniciar" fica ativo', run?.text === 'Iniciar' && run.disabled === false, run)
  await closeModal()
  await openItemModal('RD-U')
  run = await runButtonState()
  const chips = await delegateChips()
  verify('3) Ready com plano não revisado: "Iniciar" e os chips "Delegar a" ficam desabilitados', run?.disabled === true && chips.length > 0 && chips.every((chip) => chip.disabled), { run, chips })
  await closeModal()
  fake.reset({})
  await clickElement(iniciarButton('RD-U'))
  await sleep(SETTLE_MS * 6)
  verify('3) Iniciar do CARD em Ready com plano não revisado não roda (continua em Ready, nada vai ao CLI)', (await itemColumn('RD-U')) === 'Ready' && runCalls().length === 0, { column: await itemColumn('RD-U'), calls: runCalls().length })
  fake.reset({ delayMs: 3000 })
  await clickElement(iniciarButton('RD-R'))
  await waitUntilTrue(async () => (await itemColumn('RD-R')) === 'In progress', 'Iniciar do card com plano revisado', 20000)
  verify('3) Iniciar do card em Ready com plano revisado roda normalmente (vai a In progress)', (await itemColumn('RD-R')) === 'In progress', await itemColumn('RD-R'))
  await waitIdle('Iniciar revisado termina', 90000)

  // ===== 4) "Outro…" mantido ao fechar com Esc, Fechar e clique fora
  await openItemModal('OT-1')
  await pickOther(0, OTHER_DRAFT_ESC)
  await press('Escape')
  await waitUntilTrue(() => evaluate(`!document.querySelector('[role="dialog"]')`), 'modal fechado com Esc')
  await sleep(SETTLE_MS * 2)
  verify('4) texto de "Outro…" digitado e fechado com Esc é SALVO na resposta da pergunta', (await storedAnswer('OT-1', 'o1')) === OTHER_DRAFT_ESC, await storedAnswer('OT-1', 'o1'))
  await openItemModal('OT-1')
  let q = await questionState(0)
  verify('4) ao reabrir, o chip "Outro…" está marcado e o campo mostra o texto digitado (Esc)', q.pressed.includes(OTHER) && q.input?.value === OTHER_DRAFT_ESC, q)
  await pickOther(1, OTHER_DRAFT_CLOSE)
  await clickElement(`[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.getAttribute('aria-label') === 'Fechar')`)
  await waitUntilTrue(() => evaluate(`!document.querySelector('[role="dialog"]')`), 'modal fechado com Fechar')
  await sleep(SETTLE_MS * 2)
  verify('4) texto de "Outro…" digitado e fechado com o botão Fechar é SALVO', (await storedAnswer('OT-1', 'o2')) === OTHER_DRAFT_CLOSE, await storedAnswer('OT-1', 'o2'))
  await openItemModal('OT-1')
  q = await questionState(1)
  verify('4) ao reabrir, "Outro…" marcado e o campo mostra o texto (Fechar); a resposta anterior (Esc) continua', q.pressed.includes(OTHER) && q.input?.value === OTHER_DRAFT_CLOSE && (await questionState(0)).input?.value === OTHER_DRAFT_ESC, { q1: q.input?.value, q0: (await questionState(0)).input?.value })
  await pickOther(2, OTHER_DRAFT_OVERLAY)
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 6, y: 6, button: 'left', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 6, y: 6, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS * 3)
  verify('4) clicar fora do modal (fundo) também salva o texto de "Outro…"', (await storedAnswer('OT-1', 'o3')) === OTHER_DRAFT_OVERLAY, { stored: await storedAnswer('OT-1', 'o3'), open: await evaluate(`Boolean(document.querySelector('[role="dialog"]'))`) })
  if (await evaluate(`Boolean(document.querySelector('[role="dialog"]'))`)) await closeModal()
  await reloadBacklog(projectA.id)
  await waitUntilTrue(async () => (await allCards()).length === seeded.length, 'recarga depois do Outro')
  verify('4) as três respostas "Outro…" foram gravadas no banco (sobrevivem a recarregar)', (await storedAnswer('OT-1', 'o1')) === OTHER_DRAFT_ESC && (await storedAnswer('OT-1', 'o2')) === OTHER_DRAFT_CLOSE && (await storedAnswer('OT-1', 'o3')) === OTHER_DRAFT_OVERLAY, [await storedAnswer('OT-1', 'o1'), await storedAnswer('OT-1', 'o2'), await storedAnswer('OT-1', 'o3')])
  await openItemModal('OT-1')
  await clickQuestionChip(0, OTHER)
  await sleep(SETTLE_MS)
  await clickElement(answerInput(0))
  await evaluate(`${answerInput(0)}.select()`)
  await press('Backspace')
  await send('Input.insertText', { text: '   ' })
  await press('Escape')
  await sleep(SETTLE_MS * 3)
  verify('4) só espaços digitados em "Outro…" e Esc não apagam nem sobrescrevem a resposta já salva', (await storedAnswer('OT-1', 'o1')) === OTHER_DRAFT_ESC, await storedAnswer('OT-1', 'o1'))
  if (await evaluate(`Boolean(document.querySelector('[role="dialog"]'))`)) await closeModal()

  // ===== 5) mais de 200 respostas: a mais recente chega ao item
  const run5 = await evaluate(`(async () => {
    const decisions = ${STORE('decisions')}
    const wait = () => new Promise((resolve) => setTimeout(resolve, 0))
    for (let i = 1; i <= ${MANY_ANSWERS}; i += 1) {
      decisions.apply({ type: 'decision', id: 20000 + i, agent: 'ember', kind: 'pergunta', title: 'Pergunta ' + i, detail: '', options: ['x'], projectId: ${projectA.id}, itemId: 'MANY' })
      await wait(); await wait()
      decisions.answer(20000 + i, 'resp-' + i, 'msg ' + i)
      await wait(); await wait()
    }
    await new Promise((resolve) => setTimeout(resolve, 600))
    const item = ${STORE('backlog')}.items.find((entry) => entry.id === 'MANY')
    const questions = item.questions ?? []
    const selected = questions.map((q) => q.selected ?? null)
    const result = { logLength: decisions.answerLog.length, total: decisions.answerLogTotal, questions: questions.length, answered: selected.filter(Boolean).length, last: selected.at(-1), first: selected[0], missing: selected.map((s, i) => (s === null ? i + 1 : null)).filter(Boolean).slice(0, 10) }
    decisions.stop()
    return result
  })()`)
  verify(`5) o histórico de respostas é limitado a ${ANSWER_LOG_LIMIT} entradas (total contado: ${MANY_ANSWERS})`, run5.logLength === ANSWER_LOG_LIMIT && run5.total === MANY_ANSWERS, run5)
  verify(`5) responder ${MANY_ANSWERS} perguntas: a resposta MAIS RECENTE ("resp-${MANY_ANSWERS}") chega ao item e nenhuma resposta é perdida`, run5.questions === MANY_ANSWERS && run5.answered === MANY_ANSWERS && run5.last === `resp-${MANY_ANSWERS}` && run5.first === 'resp-1', run5)
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

const RUN = { 'PB-1': pb1, 'PB-1-reabre': pb1Reabre, 'PB-7': pb7, 'PB-7-reteste': pb7Reteste, 'PB-7-complemento': pb7Complemento, 'PB-7-offline': pb7Offline, 'PB-7-semprojeto': pb7SemProjeto, 'PB-11': pb11, 'PB-2': pb2, 'PB-3': pb3, 'PB-4': pb4, 'PB-5': pb5, 'PB-6': pb6, 'PB-8': pb8, 'PB-8-reabre': pb8Reabre, 'PB-9': pb9, LAYOUT: layout, CORRECOES: correcoes }
const PRE = { 'PB-1': resetDataDir, 'PB-1-reabre': () => {}, 'PB-7': resetDataDir, 'PB-7-reteste': resetDataDir, 'PB-7-complemento': resetDataDir, 'PB-7-offline': resetDataDir, 'PB-7-semprojeto': resetDataDir, 'PB-11': resetDataDir, 'PB-2': resetDataDir, 'PB-3': resetDataDir, 'PB-4': resetDataDir, 'PB-5': resetDataDir, 'PB-6': resetDataDir, 'PB-8': resetDataDir, 'PB-8-reabre': () => {}, 'PB-9': resetDataDir, LAYOUT: resetDataDir, CORRECOES: resetDataDir }

const POST = {
  'PB-1'() {
    const db = new DatabaseSync(kit.dbPath)
    try {
      db.exec(`UPDATE backlog_items SET tasks = '${BROKEN_JSON}' WHERE id = '${BROKEN_ID}'`)
      const row = db.prepare('SELECT tasks FROM backlog_items WHERE id = ?').get(BROKEN_ID)
      kit.check('PB-1 (preparo): linha ERR-1 adulterada no banco com JSON inválido', row.tasks === BROKEN_JSON, row)
    } finally {
      db.close()
    }
  },
  'PB-8-reabre'() {
    const roots = existsSync(FIXTURE_FILE) ? JSON.parse(readFileSync(FIXTURE_FILE, 'utf8')).roots : []
    for (const root of roots) rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
  },
  'PB-1-reabre'() {
    const roots = existsSync(FIXTURE_FILE) ? JSON.parse(readFileSync(FIXTURE_FILE, 'utf8')).roots : []
    for (const root of roots) rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') PRE[PHASE]?.()
else if (MODE === 'post') POST[PHASE]?.()
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
