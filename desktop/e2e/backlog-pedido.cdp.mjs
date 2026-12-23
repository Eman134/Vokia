// E2E da Etapa BP-2: diálogo "Novo pedido" na página Backlog. Uso (via backlog-pedido-rodar.sh): node e2e/backlog-pedido.cdp.mjs <pre|run|report> <fase>
// App Tauri real com o CLI falso. O item criado pela UI é lido de volta do banco por invoke('list_backlog').
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-backlog-pedido'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-bp2'
const POLL_MS = 250
const SETTLE_MS = 400
const WAIT_MS = 15000
const PROJECT_SYMBOL = 'folder'
const NEW_REQUEST_LABEL = 'Novo pedido'
const CANCEL_LABEL = 'Cancelar'
const ORIGIN_USER = 'usuario'
const ESCAPE = { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }
const ENTER = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' }
const TURN_LABEL = '+ virar pedido'
const TITLE_MAX_CHARS = 80
const MESSAGE_YEAR = 2026
const MESSAGE_MONTH = 10
const MESSAGE_DAY = 5
const MESSAGE_HOUR = 9
const MESSAGE_MINUTE = 7
const EXPECTED_STAMP = '05/11 09:07'
const OUTSIDE_POINT = { x: 4, y: 4 }
const GRID = `document.querySelector('[role="list"][aria-label="Colunas do backlog"]')`
const DIALOG = `document.querySelector('[data-testid="new-request-dialog"]')`
const TITLE_FIELD = `document.querySelector('[data-testid="new-request-title"]')`
const DESCRIPTION_FIELD = `document.querySelector('[data-testid="new-request-description"]')`
const SUBMIT = `document.querySelector('[data-testid="new-request-submit"]')`
const NEW_REQUEST_BUTTON = `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(NEW_REQUEST_LABEL)})`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-backlog-pedido.md',
  title: 'Etapa BP-2 · Diálogo Novo pedido',
  scriptName: 'backlog-pedido.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/backlog-pedido-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const item = (id, extra = {}) => ({ id, title: `Título ${id}`, type: 'task', state: 'vazio', tags: [], who: 'voce', by: 'Kayke', origin: ORIGIN_USER, questions: [], micro: [], criteria: [], activity: [], links: [], column: 'Backlog', ...extra })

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

const key = async (spec) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...spec })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...spec })
  await sleep(SETTLE_MS)
}
const typeText = async (text) => {
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
}
const dialogOpen = () => evaluate(`${DIALOG} !== null`)
const focusedTestId = () => evaluate(`document.activeElement?.getAttribute('data-testid') ?? null`)
const focusOnNewRequestButton = () => evaluate(`document.activeElement === (${NEW_REQUEST_BUTTON})`)
const backlogColumnTitles = () => evaluate(`[...document.querySelectorAll('section[aria-label="Backlog"] article')].map((a) => a.innerText)`)
const storedItems = async (projectId) => (await invoke('list_backlog', { projectId })).ok?.items ?? []

async function openDialog() {
  await clickElement(NEW_REQUEST_BUTTON)
  await waitUntilTrue(dialogOpen, 'diálogo Novo pedido aberto')
  await sleep(SETTLE_MS)
}

async function createProject() {
  const root = mkdtempSync(join(tmpdir(), 'vokia-e2e-bp2-'))
  const created = await invoke('create_project', { input: { name: 'Projeto BP2', symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: root } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  await invoke('select_project', { id: created.ok.id })
  await evaluate(`${STORE('projects')}.load()`)
  return created.ok.id
}

async function seedItems(projectId) {
  for (const entry of [item('SEED-1', { title: 'Primeiro existente' }), item('SEED-2', { title: 'Segundo existente' })]) {
    const saved = await invoke('save_backlog_item', { projectId, item: entry })
    if (saved.err !== undefined) throw new Error(`save_backlog_item falhou: ${JSON.stringify(saved.err)}`)
  }
}

const RUN = {
  async novo() {
    const projectId = await createProject()
    await seedItems(projectId)
    await evaluate(`${STORE('navigation')}.goTo('backlog')`)
    await waitUntilTrue(() => evaluate(`Boolean(${GRID})`), 'página do backlog montada')
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 2, 'dois itens semeados na coluna Backlog')

    await openDialog()
    check('abrir: "+ Novo pedido" abre o diálogo com o foco no campo Título', (await focusedTestId()) === 'new-request-title', await focusedTestId())
    check('abrir: diálogo é modal e rotulado "Novo pedido"', (await evaluate(`({ modal: ${DIALOG}.getAttribute('aria-modal'), label: document.getElementById(${DIALOG}.getAttribute('aria-labelledby'))?.textContent.trim() })`)).label === 'Novo pedido')

    check('vazio: "Criar pedido" começa desabilitado', (await evaluate(`${SUBMIT}.disabled`)) === true)
    await typeText('   ')
    check('vazio: só espaços mantém "Criar pedido" desabilitado', (await evaluate(`${SUBMIT}.disabled`)) === true)
    await key(ENTER)
    check('vazio: Enter com título em branco não cria nada e o diálogo continua aberto', (await dialogOpen()) && (await storedItems(projectId)).length === 2 && (await backlogColumnTitles()).length === 2, { stored: (await storedItems(projectId)).length })

    await key(ESCAPE)
    check('Esc: fecha o diálogo sem criar item', !(await dialogOpen()) && (await storedItems(projectId)).length === 2)
    check('Esc: o foco volta ao botão "+ Novo pedido"', await focusOnNewRequestButton())

    await openDialog()
    check('reabrir: o título volta vazio depois de cancelar', (await evaluate(`${TITLE_FIELD}.value`)) === '')
    await typeText('rascunho descartado')

    await send('Input.dispatchMouseEvent', { type: 'mousePressed', ...OUTSIDE_POINT, button: 'left', clickCount: 1 })
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...OUTSIDE_POINT, button: 'left', clickCount: 1 })
    await sleep(SETTLE_MS)
    check('clique fora: fecha o diálogo sem criar item', !(await dialogOpen()) && (await storedItems(projectId)).length === 2)
    check('clique fora: o foco volta ao botão "+ Novo pedido"', await focusOnNewRequestButton())

    await openDialog()
    check('reabrir: o rascunho do clique fora não vaza para o próximo diálogo', (await evaluate(`${TITLE_FIELD}.value`)) === '')
    await clickElement(`[...${DIALOG}.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(CANCEL_LABEL)})`)
    await sleep(SETTLE_MS)
    check('Cancelar: fecha o diálogo e o foco volta ao botão "+ Novo pedido"', !(await dialogOpen()) && (await focusOnNewRequestButton()))

    await openDialog()
    await typeText('  Pedido criado pelo E2E  ')
    await clickElement(DESCRIPTION_FIELD)
    await typeText('Descrição do pedido E2E')
    check('criar: com título preenchido "Criar pedido" habilita', (await evaluate(`${SUBMIT}.disabled`)) === false)
    await clickElement(SUBMIT)
    await waitUntilTrue(async () => !(await dialogOpen()), 'diálogo fechado após criar')
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 3, 'terceiro item na coluna Backlog')
    const titles = await backlogColumnTitles()
    check('criar: o novo item aparece no fim da coluna Backlog, depois dos dois existentes', titles[0].includes('Primeiro existente') && titles[1].includes('Segundo existente') && titles[2].includes('Pedido criado pelo E2E'), titles)
    const createdItem = (await storedItems(projectId)).find((entry) => entry.title === 'Pedido criado pelo E2E')
    check('criar: gravado no banco com título aparado, descrição e origem "usuario"', createdItem !== undefined && createdItem.description === 'Descrição do pedido E2E' && createdItem.origin === ORIGIN_USER, createdItem)
    check('criar: o foco volta ao botão "+ Novo pedido"', await focusOnNewRequestButton())

    await openDialog()
    await typeText('Segundo pedido por Enter')
    await key(ENTER)
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 4, 'quarto item na coluna Backlog')
    const afterEnter = await backlogColumnTitles()
    check('criar com Enter: o item vai para o fim, depois do criado antes', afterEnter[3].includes('Segundo pedido por Enter') && afterEnter[2].includes('Pedido criado pelo E2E'), afterEnter)
    check('criar com Enter: diálogo fechado e foco no botão', !(await dialogOpen()) && (await focusOnNewRequestButton()))

    await evaluate(`${STORE('backlog')}.load(${projectId})`)
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 4, 'recarga do banco com 4 itens')
    const reloaded = await backlogColumnTitles()
    check('recarregar: a ordem dos quatro itens se mantém', reloaded[2].includes('Pedido criado pelo E2E') && reloaded[3].includes('Segundo pedido por Enter'), reloaded)
  },

  async virar() {
    const projectId = await createProject()
    await seedItems(projectId)
    const longLine = `${'Linha longa '.repeat(10)}fim`
    const expectedTitle = `${[...longLine].slice(0, TITLE_MAX_CHARS - 1).join('').trimEnd()}…`
    const longText = `${longLine}
Segunda linha com detalhes

Terceiro parágrafo`
    const shortText = 'Criar a tela de login\nCom e-mail e senha'
    const messageTime = new Date(MESSAGE_YEAR, MESSAGE_MONTH, MESSAGE_DAY, MESSAGE_HOUR, MESSAGE_MINUTE).getTime()
    const push = (text, time, project) =>
      evaluate(`${STORE('feed')}.feed.push({ type: 'message', from: 'ember', to: 'user', text: ${JSON.stringify(text)}, time: ${time}, projectId: ${project} })`)
    await push(longText, messageTime, projectId)
    await push(shortText, messageTime + 60000, projectId)
    await push('Mensagem sem projeto', messageTime + 120000, 'null')
    await evaluate(`${STORE('navigation')}.openConversation()`)
    await waitUntilTrue(() => evaluate(`document.body.innerText.includes('Mensagem sem projeto')`), 'mensagens no feed')
    const turnButton = (marker) => `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(TURN_LABEL)} && b.closest('div.min-w-0')?.innerText.includes(${JSON.stringify(marker)}))`

    check('sem projeto: "+ virar pedido" da mensagem sem projeto está desabilitado', (await evaluate(`${turnButton('Mensagem sem projeto')}.disabled`)) === true)
    check('com projeto: "+ virar pedido" da mensagem com projeto está habilitado', (await evaluate(`${turnButton('Segunda linha com detalhes')}.disabled`)) === false)

    await clickElement(turnButton('Segunda linha com detalhes'))
    await waitUntilTrue(dialogOpen, 'diálogo aberto pelo + virar pedido')
    await sleep(SETTLE_MS)
    check('virar: título = primeira linha cortada em 80 caracteres com reticências', (await evaluate(`${TITLE_FIELD}.value`)) === expectedTitle && [...expectedTitle].length === TITLE_MAX_CHARS, await evaluate(`${TITLE_FIELD}.value`))
    check('virar: descrição = texto inteiro da mensagem', (await evaluate(`${DESCRIPTION_FIELD}.value`)) === longText, await evaluate(`${DESCRIPTION_FIELD}.value`))
    check('virar: o foco vai ao título', (await focusedTestId()) === 'new-request-title')
    await clickElement(SUBMIT)
    await waitUntilTrue(async () => !(await dialogOpen()), 'diálogo fechado após criar')
    check('virar: o foco volta ao botão "+ virar pedido" de origem', (await evaluate(`document.activeElement?.textContent.trim()`)) === TURN_LABEL)

    await clickElement(turnButton('Com e-mail e senha'))
    await waitUntilTrue(dialogOpen, 'segundo diálogo')
    await sleep(SETTLE_MS)
    check('virar: primeira linha curta vira o título sem reticências', (await evaluate(`${TITLE_FIELD}.value`)) === 'Criar a tela de login', await evaluate(`${TITLE_FIELD}.value`))
    await key(ESCAPE)
    check('virar: Esc cancela sem criar o segundo item', !(await dialogOpen()) && (await storedItems(projectId)).length === 3)

    const fromConversation = (await storedItems(projectId)).find((entry) => entry.title === expectedTitle)
    const expectedLabel = `Conversa · Ember · ${EXPECTED_STAMP}`
    check('criar: gravado com origem "conversa", descrição inteira e o link "Conversa · autor · dd/mm hh:mm"', fromConversation?.origin === 'conversa' && fromConversation.description === longText && fromConversation.links?.length === 1 && fromConversation.links[0].label === expectedLabel, fromConversation)

    await evaluate(`${STORE('navigation')}.goTo('backlog')`)
    await waitUntilTrue(() => evaluate(`Boolean(${GRID})`), 'página do backlog montada')
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 3, 'três itens na coluna Backlog')
    const titles = await backlogColumnTitles()
    check('criar: o item aparece no fim da coluna Backlog', titles[0].includes('Primeiro existente') && titles[1].includes('Segundo existente') && titles[2].includes('Linha longa'), titles)
    await evaluate(`${STORE('backlog')}.load(${projectId})`)
    await waitUntilTrue(async () => (await backlogColumnTitles()).length === 3, 'recarga do banco')
    const reloaded = await backlogColumnTitles()
    const reloadedItem = await evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.at(-1)))`)
    check('recarregar: o item continua no fim, com origem e link intactos', reloaded[2].includes('Linha longa') && reloadedItem?.origin === 'conversa' && reloadedItem.links?.[0]?.label === expectedLabel, { reloaded, reloadedItem })
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
