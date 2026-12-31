// E2E da navegação nova. Uso (via sidebar-rodar.sh): node e2e/sidebar.cdp.mjs
// App Tauri real e banco isolado, com dois projetos: sidebar, não lidas, escopo por canal, páginas do projeto, tela inicial e status global.
import { basename, join } from 'node:path'
import { applyLanguage, dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createSeed, EXTRA_BRANCH } from './sidebar-dados.mjs'
import { STORE } from './store-acessor.mjs'

const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2esidebar'
const SETTLE_MS = 400
const WAIT_MS = 12000
// Na primeira abertura o motor confere os CLIs da máquina antes de liberar a interface.
const START_MS = 60000
const SIDEBAR_WIDTH = 252
const FIRST_MESSAGE = 'primeira mensagem pela tela inicial'
const PROJECT_A = 'Alfa'
const PROJECT_B = 'Beta'
const AGENT = 'lumen'
const OTHER_AGENT = 'ember'
const CHANNEL = 'dev'
const USER_NAME = 'Kai'
const USER_ICON = 'sol'
const PERMISSION_DEV = 'comando-do-canal-dev'
const PERMISSION_THREAD = 'comando-da-thread-beta'

const TESTID = (id, extra = '') => `document.querySelector('[data-testid="${id}"]${extra}')`
const ALL = (id, extra = '') => `[...document.querySelectorAll('[data-testid="${id}"]${extra}')]`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-sidebar.md',
  title: 'Navegação · sidebar, páginas do projeto, início e status global',
  scriptName: 'sidebar.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/sidebar-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep, openConversation } = run
const { evaluate, send, clickElement, invoke } = cdp
const seed = createSeed({ invoke, evaluate, dataDir: join(process.env.APPDATA, IDENTIFIER) })

const exists = (js) => evaluate(`Boolean(${js})`)
const until = (js, timeout = WAIT_MS) => waitUntil(() => evaluate(`Boolean(${js})`), timeout)
const ALL_SECTIONS = `[...document.querySelectorAll('[data-testid^="sidebar-section-"]')]`
const threadRow = (title) => `${ALL('sidebar-thread')}.find((row) => row.textContent.includes(${JSON.stringify(title)}))`
const rowContainer = (title) => `${threadRow(title)}?.parentElement`
const channelRow = (target) => TESTID('sidebar-channel', `[data-channel="${target}"]`)
const markOf = (rowJs, label) => `${rowJs}?.querySelector('[aria-label="${label}"]')`
const page = () => evaluate(`${STORE('navigation')}.page`)
const view = () => evaluate(`${STORE('navigation')}.workView.kind`)
const selectedProject = () => evaluate(`${STORE('projects')}.selected?.name ?? null`)
const conversationText = () => evaluate(`document.querySelector('[data-testid="conversation-screen"]')?.closest('section, main')?.innerText ?? ''`)

async function click(js) {
  await clickElement(js)
  await sleep(SETTLE_MS)
}

async function pressEscape() {
  for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function theme(name) {
  await evaluate(`document.documentElement.dataset.theme = '${name}'`)
  await sleep(SETTLE_MS)
}

async function pickSwitcher(name) {
  await click(TESTID('rail-project-switcher'))
  await click(name === null ? TESTID('sidebar-all-projects') : `${ALL('sidebar-project-option')}.find((row) => row.textContent.includes(${JSON.stringify(name)}))`)
}

async function seedData() {
  const folder = seed.gitFolder()
  const alfa = await seed.createProject(PROJECT_A, folder)
  const beta = await seed.createProject(PROJECT_B, seed.plainFolder())
  await seed.ok('select_project', { id: alfa.id })
  await seed.ok('create_channel', { projectId: alfa.id, name: CHANNEL, members: [AGENT, OTHER_AGENT], instructions: '' }).then((channel) => (alfa.channelId = channel.id))
  const cards = {
    progress: await seed.createCard(alfa.id, 'Card em andamento', 'In progress'),
    ready: await seed.createCard(alfa.id, 'Card pronto', 'Ready'),
    review: await seed.createCard(beta.id, 'Card em revisão', 'In review'),
  }
  await evaluate(`${STORE('userProfile')}.save('${USER_NAME}', { icone: '${USER_ICON}' })`)
  await evaluate('location.reload()')
  await cdp.waitForAppMount()
  await until(`${STORE('projects')}.projects.length >= 2 && ${STORE('projects')}.selected?.id === ${alfa.id}`)
  if (!(await until(threadRow('Card em revisão'), START_MS))) throw new Error('a sidebar não listou os cards depois de recarregar o app')
  return { alfa, beta, cards, folder }
}

async function checkSidebar() {
  const box = await evaluate(`(() => { const r = ${TESTID('app-sidebar')}.getBoundingClientRect(); return { width: r.width, left: r.left, bottom: r.bottom, inner: innerHeight } })()`)
  check('a sidebar é única e tem largura fixa', box.width === SIDEBAR_WIDTH && box.left === 0 && (await evaluate(`document.querySelectorAll('aside').length`)) === 1, box)
  check('o projeto que era o único segue selecionado quando chega o segundo', (await until(TESTID('sidebar-tab-threads'))) === true && (await selectedProject()) === PROJECT_A)
  await pickSwitcher(null)
  const guided = await until(TESTID('empty-feed-flow-guide'))
  check('o app abre no início, com todos os projetos', (await view()) === 'home' && guided === true)
  check('abrir o app não cria conversa', (await evaluate(`${STORE('ephemeral')}.rooms.length`)) === 0)
  check('todos os projetos listam as threads dos dois', (await exists(threadRow('Card em andamento'))) && (await exists(threadRow('Card em revisão'))))
  await click(TESTID('sidebar-filter'))
  await click(TESTID('sidebar-filter-ready'))
  await pressEscape()
  check('filtrar por status deixa só as threads daquele status', (await exists(threadRow('Card pronto'))) && !(await exists(threadRow('Card em andamento'))))
  await evaluate(`${STORE('sidebarScope')}.clearStatuses()`)
  await sleep(SETTLE_MS)
}

async function checkFreeThread() {
  const rooms = () => evaluate(`${STORE('ephemeral')}.rooms.length`)
  const before = await rooms()
  await click(TESTID('work-hub-new-thread'))
  const fromMenu = await exists(TESTID('sidebar-new-thread-menu'))
  await click(TESTID('sidebar-new-thread-no-project'))
  await sleep(SETTLE_MS)
  check('"Nova thread" abre o rascunho sem projeto e não cria conversa', fromMenu && (await view()) === 'home' && (await rooms()) === before && (await evaluate(`${STORE('workHub')}.draftRoom.projectId`)) === null)
  await sendFromHome('conversa sem projeto')
  await until(`${STORE('workHub')}.selectedRoom !== null`)
  check('o primeiro envio cria a conversa sem projeto', (await view()) === 'room' && (await rooms()) === before + 1 && (await evaluate(`${STORE('workHub')}.selectedRoom.projectId`)) === null)
  await screenshot('conversa-sem-projeto')
}

async function sendFromHome(text) {
  await evaluate(`${TESTID('empty-feed-flow-guide')}.closest('section').querySelector('textarea').focus()`)
  await send('Input.insertText', { text })
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' })
}

async function checkFirstSend() {
  await evaluate(`${STORE('navigation')}.openHome()`)
  const before = await evaluate(`${STORE('ephemeral')}.rooms.length`)
  await sendFromHome(FIRST_MESSAGE)
  const messages = `(${STORE('ephemeral')}.messagesByRoom[${STORE('workHub')}.selectedRoom?.id] ?? [])`
  await until(`${messages}.length >= 1`)
  await sleep(SETTLE_MS)
  const sent = await evaluate(`${messages}.filter((message) => message.fromAgent === 'user').map((message) => message.text)`)
  const rooms = await evaluate(`${STORE('ephemeral')}.rooms.length`)
  check('o primeiro envio da tela inicial cria uma conversa só, com a mensagem uma vez', (await view()) === 'room' && rooms === before + 1 && sent.length === 1 && sent[0] === FIRST_MESSAGE, { before, rooms, sent })
  await screenshot('primeiro-envio')
}

async function checkUnread({ alfa, beta, cards }) {
  await evaluate(`${STORE('navigation')}.openHome()`)
  await seed.agentMessage({ projectId: beta.id, from: AGENT, text: 'Revisão entregue.', itemId: cards.review })
  check('mensagem em outro projeto marca a thread como não lida', await until(markOf(rowContainer('Card em revisão'), 'Não lida')))
  check('as outras threads seguem lidas', !(await exists(markOf(rowContainer('Card em andamento'), 'Não lida'))))
  check('com todos os projetos, o título Threads ganha o ping', await exists(markOf(TESTID('sidebar-threads-heading'), 'Não lida')))
  await click(threadRow('Card em revisão'))
  await until(`${STORE('projects')}.selected?.id === ${beta.id} && ${STORE('navigation')}.conversationOpen`)
  check('clicar na thread troca de projeto e abre a conversa', (await selectedProject()) === PROJECT_B && (await evaluate(`${STORE('feed')}.screen.itemId`)) === cards.review)
  const cleared = await waitUntil(async () => !(await seed.unread()).some((entry) => entry.reference === cards.review), WAIT_MS)
  check('abrir a conversa grava a leitura no banco e apaga o ponto', cleared === true && !(await exists(markOf(rowContainer('Card em revisão'), 'Não lida'))), await seed.unread())
  await pickSwitcher(PROJECT_A)
  await until(`${STORE('projects')}.selected?.id === ${alfa.id}`)
  check('sem não lidas, a aba Threads fica sem ping', !(await exists(markOf(TESTID('sidebar-tab-threads'), 'Não lida'))))
  const sections = await evaluate(`${ALL_SECTIONS}.map((section) => section.innerText)`)
  check('o seletor troca o projeto e deixa só a seção dele', sections.length === 1 && sections[0].includes('Card em andamento') && !sections[0].includes('Card em revisão'), sections)
}

async function checkChannelScope({ alfa, cards }) {
  await click(TESTID('sidebar-tab-channels'))
  check('a aba Canais mostra #geral e o canal do projeto', (await exists(channelRow('geral'))) && (await exists(channelRow(alfa.channelId))))
  await click(channelRow('geral'))
  await seed.agentMessage({ projectId: alfa.id, from: AGENT, text: 'mensagem só do dev', channelId: alfa.channelId })
  await seed.agentMessage({ projectId: alfa.id, from: AGENT, text: 'novidade na thread', itemId: cards.progress })
  check('o canal com mensagem não lida ganha o ping', await until(markOf(channelRow(alfa.channelId), 'Não lida')))
  check('o #geral, aberto, segue sem ping', !(await exists(markOf(channelRow('geral'), 'Não lida'))))
  check('a aba Canais ganha o ping mesmo selecionada', await exists(markOf(TESTID('sidebar-tab-channels'), 'Não lida')))
  check('a aba Threads ganha o ping estando em Canais', await until(markOf(TESTID('sidebar-tab-threads'), 'Não lida')))
  await screenshot('pings-nao-lidas')
  const permission = await seed.askPermission({ projectId: alfa.id, agent: AGENT, detail: PERMISSION_DEV, channelId: alfa.channelId })
  await until(markOf(channelRow(alfa.channelId), 'Precisa de você'))
  check('a permissão do #dev marca só o #dev', (await exists(markOf(channelRow(alfa.channelId), 'Precisa de você'))) && !(await exists(markOf(channelRow('geral'), 'Precisa de você'))))
  const general = await conversationText()
  check('a conversa do #geral não mostra a mensagem nem a permissão do #dev', general !== '' && !general.includes('mensagem só do dev') && !general.includes(PERMISSION_DEV), general.slice(0, 300))
  await screenshot('canais-claro')
  await click(channelRow(alfa.channelId))
  await sleep(SETTLE_MS)
  const dev = await conversationText()
  check('a conversa do #dev mostra as duas', dev.includes('mensagem só do dev') && dev.includes(PERMISSION_DEV), dev.slice(0, 300))
  await seed.closePermission(permission, alfa.id)
  check('ler o canal apaga o ping da aba Canais', await waitUntil(async () => !(await exists(markOf(TESTID('sidebar-tab-channels'), 'Não lida'))), WAIT_MS))
  await click(TESTID('sidebar-tab-threads'))
  await click(threadRow('Card em andamento'))
  check('ler a thread apaga o ping da aba Threads', await waitUntil(async () => !(await exists(markOf(TESTID('sidebar-tab-threads'), 'Não lida'))), WAIT_MS))
  await click(TESTID('sidebar-tab-channels'))
  await click(channelRow('geral'))
  await click(TESTID('sidebar-tab-threads'))
}

async function checkTerminalsSelection({ cards }) {
  const row = threadRow('Card em andamento')
  const selected = () => exists(`${row}?.getAttribute('aria-current') === 'page'`)
  await click(row)
  const before = await selected()
  await evaluate(`${STORE('ptyTerminals')}.openWorkspace()`)
  await sleep(SETTLE_MS)
  check('na tela de terminais a thread aberta antes perde a seleção', before && !(await selected()))
  await screenshot('terminais-sem-selecao')
  await evaluate(`${STORE('ptyTerminals')}.moveToPanel()`)
  await sleep(SETTLE_MS)
  check('com os terminais no panel, a thread da página volta a ficar selecionada', (await selected()) && (await evaluate(`${STORE('feed')}.screen.itemId`)) === cards.progress)
  await evaluate(`${STORE('ptyTerminals')}.leavePanel()`)
}

async function checkCategories({ alfa }) {
  await click(TESTID('sidebar-tab-channels'))
  await click(TESTID('work-hub-new-category'))
  await send('Input.insertText', { text: 'Produto' })
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' })
  await sleep(SETTLE_MS)
  await evaluate(`${channelRow(alfa.channelId)}.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 120, clientY: 200 }))`)
  await sleep(SETTLE_MS)
  await click(`[...document.querySelectorAll('body > [role=menu] [role=menuitem]')].find((item) => item.textContent.trim() === 'Produto')`)
  const section = await evaluate(`${channelRow(alfa.channelId)}.closest('section').innerText`)
  check('criar categoria e mover o canal para ela', section.includes('Produto') && section.includes(CHANNEL) && !section.includes('geral'), section)
  await screenshot('categorias')
  await click(TESTID('sidebar-tab-threads'))
}

async function checkRecentChannels({ alfa }) {
  const recentChannel = TESTID('sidebar-recent-channel', `[data-project-id="${alfa.id}"][data-channel="${alfa.channelId}"]`)
  await pickSwitcher(null)
  await seed.agentMessage({ projectId: alfa.id, from: AGENT, text: 'novidade no dev', channelId: alfa.channelId })
  check('com todos os projetos, o canal não lido aparece em Recentes', await until(markOf(recentChannel, 'Não lida')))
  const first = await evaluate(`${TESTID('sidebar-recent')}.querySelector('[data-testid="sidebar-recent-channel"], [data-testid="sidebar-thread"]') === ${recentChannel}`)
  check('o canal com a atividade mais nova vem antes das threads, sem seção própria', first && !(await exists(TESTID('sidebar-unread-channels'))))
  await screenshot('recentes-com-canais')
  await click(recentChannel)
  await until(`${STORE('navigation')}.conversationOpen`)
  check('clicar abre o canal certo', (await selectedProject()) === PROJECT_A && (await evaluate(`${STORE('feed')}.screen.channel`)) === alfa.channelId)
  check('depois de lido, o canal continua em Recentes', await until(`${recentChannel} && !${markOf(recentChannel, 'Não lida')}`))
  await pickSwitcher(PROJECT_A)
  check('num projeto só, os canais não entram em Recentes', !(await exists(TESTID('sidebar-recent-channel'))))
}

async function checkProjectOrder({ alfa, cards }) {
  await pickSwitcher(null)
  const section = TESTID(`sidebar-section-project:${alfa.id}`)
  const older = 'Card em andamento'
  const newer = 'Card pronto'
  const order = () => evaluate(`[...${section}.querySelectorAll('[data-testid="sidebar-thread"]')].map((row) => [${JSON.stringify(older)}, ${JSON.stringify(newer)}].find((title) => row.textContent.includes(title)))`)
  const leads = async (title) => (await waitUntil(async () => (await order())[0] === title, WAIT_MS)) === true
  await seed.agentMessage({ projectId: alfa.id, from: 'user', text: 'retomando o card pronto', itemId: cards.ready })
  check('no projeto, a thread com a atividade mais nova vem primeiro, mesmo com status atrás', await leads(newer), await order())
  await screenshot('ordem-por-atividade')
  await seed.agentMessage({ projectId: alfa.id, from: 'user', text: 'retomando o card em andamento', itemId: cards.progress })
  check('atividade nova sobe a thread dentro do projeto', await leads(older), await order())
  await pickSwitcher(PROJECT_A)
}

async function checkIslandOverlay() {
  await click(TESTID('project-page-backlog'))
  await until(TESTID('board-grid'))
  await sleep(SETTLE_MS)
  const measure = () => evaluate(`(() => {
    const island = document.querySelector('.island-surface').getBoundingClientRect()
    const columns = [...${TESTID('board-grid')}.children].map((column) => column.getBoundingClientRect())
    return { boxes: columns.map((box) => [box.left, box.top, box.width].map(Math.round)), covers: columns.at(-1).right > island.left, onTop: Boolean(document.elementFromPoint(island.left + 20, island.top + 30)?.closest('.island-surface')), right: island.right, inner: innerWidth }
  })()`)
  const wide = await measure()
  await screenshot('ilha-expandida-quadro')
  await click(TESTID('project-pages-collapse'))
  const slim = await measure()
  check('expandida, a ilha sobrepõe a página sem mover nada', wide.covers && wide.onTop && wide.right === wide.inner && JSON.stringify(wide.boxes) === JSON.stringify(slim.boxes), { wide, slim })
  await click(TESTID('project-pages-expand'))
  const marks = await evaluate(`[...document.querySelectorAll('[data-testid="project-pages-island"] [data-testid="panel-mark"]')].map((mark) => mark.closest('button').dataset.testid)`)
  check('Files e Diff indicam que abrem no panel', JSON.stringify(marks) === JSON.stringify(['project-pages-files', 'project-page-diff']), marks)
  await click(TESTID('project-pages-files'))
  const opened = await exists(TESTID('workspace-tree-panel'))
  await click(TESTID('project-pages-files'))
  check('o botão Files abre e fecha a coluna', opened && !(await exists(TESTID('workspace-tree-panel'))) && (await exists(TESTID('project-pages-island'))))
  await click(TESTID('project-page-backlog'))
}

async function checkFixedColumn() {
  await click(TESTID('topbar-view-settings'))
  await click(TESTID('pages-placement-fixed'))
  await pressEscape()
  const column = `${TESTID('project-pages-column')}`
  const layout = await evaluate(`(() => {
    const column = ${column}.getBoundingClientRect(), dock = ${TESTID('project-pages-dock')}.getBoundingClientRect(), options = ${TESTID('panel-launcher-files')}.getBoundingClientRect()
    return { atRight: column.right === innerWidth, atBottom: Math.abs(dock.bottom - innerHeight) <= 1, optionsAbove: options.bottom < dock.top, collapsible: Boolean(${TESTID('project-pages-collapse')}), island: Boolean(${TESTID('project-pages-island')}) }
  })()`)
  check('fixo embaixo: opções do panel em cima, páginas completas embaixo', layout.atRight && layout.atBottom && layout.optionsAbove && !layout.collapsible && !layout.island, layout)
  await click(TESTID('project-page-backlog'))
  await screenshot('paginas-fixas')
  await theme('dark')
  await screenshot('paginas-fixas-escuro')
  await theme('light')
  await click(TESTID('panel-launcher-files'))
  check('abrir Files leva as páginas para o rodapé dele', (await exists(TESTID('workspace-tree-panel'))) && !(await exists(column)) && (await exists(TESTID('project-pages-dock'))) && !(await exists(TESTID('project-pages-collapse'))))
  await screenshot('paginas-fixas-files')
  await click(TESTID('project-pages-files'))
  check('fechar Files devolve a coluna fixa', await exists(column))
  await click(TESTID('project-page-backlog'))
  await evaluate(`${STORE('shellLayout')}.reset()`)
  await sleep(SETTLE_MS)
}

async function checkIsland({ folder, beta }) {
  await openConversation()
  check('o painel de páginas começa compacto', (await evaluate(`${TESTID('project-pages-island')}?.dataset.slim`)) === 'true')
  await click(TESTID('project-page-backlog'))
  const opened = await page()
  await click(TESTID('project-page-backlog'))
  check('clicar abre a página e clicar de novo volta à conversa', opened === 'backlog' && (await page()) === 'work-hub' && (await view()) === 'conversation')
  check('compacto, o Diff mostra só o ping das alterações, sem número', (await until(TESTID('diff-changes-ping'))) && !(await exists(TESTID('project-pages-diff-count'))) && !(await exists(TESTID('topbar-files-count'))))
  await evaluate(`${STORE('ptyTerminals')}.openWorkspace()`)
  await sleep(SETTLE_MS)
  check('o painel de páginas continua nos Terminais', await exists(TESTID('project-pages-island')))
  await screenshot('ilha-terminais')
  await click(TESTID('project-page-backlog'))
  check('dos Terminais, o painel leva à página escolhida', (await page()) === 'backlog' && !(await evaluate(`${STORE('ptyTerminals')}.workspaceOpen`)))
  await openConversation()
  await click(TESTID('project-pages-expand'))
  await until(TESTID('project-pages-diff-totals'))
  const totals = await evaluate(`${TESTID('project-pages-diff-totals')}?.innerText ?? null`)
  check('expandido mostra as linhas alteradas do projeto', /^\+3\s*\u22121$/.test((totals ?? '').trim()), totals)
  await screenshot('ilha-expandida-claro')
  await checkIslandOverlay()
  const composerBranch = `document.querySelector('#app').innerText.split('${EXTRA_BRANCH}').length > 2`
  await click(TESTID('project-pages-picker'))
  await until(TESTID('project-pages-branch'))
  await screenshot('ilha-menu')
  await click(`${ALL('project-pages-branch')}.find((row) => row.textContent.includes('${EXTRA_BRANCH}'))`)
  await until(`${STORE('projectPages')}.git.branch === '${EXTRA_BRANCH}'`)
  const status = await seed.ok('git_repo_summary', { args: { projectId: await evaluate(`${STORE('projects')}.selected.id`) } })
  check('o menu do projeto troca a branch do repositório', status.branch === EXTRA_BRANCH, { status, folder: basename(folder) })
  check('a branch nova aparece no campo de mensagem e no painel', await until(composerBranch))
  await click(TESTID('topbar-files-button'))
  await sleep(SETTLE_MS)
  const inFiles = (id) => `Boolean(document.querySelector('[data-testid="workspace-tree-panel"] [data-testid="${id}"]'))`
  check('o Diff mostra a contagem de alterações e Files leva as páginas para o rodapé', (await evaluate(`${TESTID('project-pages-diff-count')}?.textContent.trim()`)) === '2' && (await evaluate(inFiles('project-pages-dock'))) && !(await exists(TESTID('project-pages-island'))))
  check('o rodapé vem expandido por padrão', (await evaluate(`${STORE('shellLayout')}.dockExpanded`)) && (await evaluate(inFiles('project-pages-diff-totals'))))
  await screenshot('rodape-expandido')
  const branchNow = () => evaluate(`${STORE('projectPages')}.git.branch`)
  const switchFromRow = async () => {
    await click(TESTID('project-pages-branch-picker'))
    await until(TESTID('project-pages-branch'))
    await click(`${ALL('project-pages-branch')}.find((row) => !row.hasAttribute('aria-current'))`)
    await sleep(SETTLE_MS)
    return branchNow()
  }
  const startBranch = await branchNow()
  const switched = await switchFromRow()
  check('a linha da branch abre a lista e troca de branch', switched !== startBranch && !(await exists(TESTID('project-pages-branch'))), { startBranch, switched })
  await switchFromRow()
  await click(TESTID('project-pages-collapse'))
  check('recolhido, o rodapé oferece a seta de expandir', await until(inFiles('project-pages-expand')))
  // O ponto central de cada ícone precisa acertar o próprio botão: nada o cobre nem o empurra para outra linha.
  const dockRow = await evaluate(`(() => {
    const buttons = [...document.querySelectorAll('[data-testid="project-pages-dock"] button')]
    const tops = new Set(buttons.map((b) => Math.round(b.getBoundingClientRect().top)))
    const covered = buttons.filter((b) => { const r = b.getBoundingClientRect(); return !b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)) }).length
    const fade = document.querySelector('[data-testid="action-bar-fade"]')?.getBoundingClientRect().right ?? 0
    return { rows: tops.size, covered, fade, dock: buttons[0].getBoundingClientRect().left, picker: Boolean(document.querySelector('[data-testid="project-pages-dock"] [data-testid="project-pages-picker"]')) }
  })()`)
  check('recolhido: uma linha, com o projeto no canto e nada por cima', dockRow.rows === 1 && dockRow.covered === 0 && dockRow.picker && dockRow.fade <= dockRow.dock, dockRow)
  await screenshot('rodape-recolhido')
  const pingedIds = () => evaluate(`[...document.querySelectorAll('[data-testid="page-ping"]')].map((dot) => dot.closest('button').dataset.testid).sort()`)
  // O seletor responde pelos outros projetos, que o roteiro já mexeu antes.
  const pagePings = async () => (await pingedIds()).filter((id) => id !== 'project-pages-picker')
  const notify = (type, projectId) => seed.emit({ type, projectId })
  const current = await evaluate(`${STORE('projects')}.selected.id`)
  await notify('backlog-changed', current)
  await notify('artifacts-changed', current)
  await sleep(SETTLE_MS)
  check('mudanças em páginas fechadas acendem as bolinhas, sem nada no Diff', JSON.stringify(await pagePings()) === JSON.stringify(['project-page-backlog', 'project-page-canvas']), await pingedIds())
  await screenshot('rodape-pings')
  await click(TESTID('project-page-backlog'))
  await sleep(SETTLE_MS)
  await notify('backlog-changed', current)
  await sleep(SETTLE_MS)
  check('abrir a página apaga a bolinha e ela não acende com a página aberta', JSON.stringify(await pagePings()) === JSON.stringify(['project-page-canvas']), await pingedIds())
  await click(TESTID('project-page-backlog'))
  await notify('backlog-changed', beta.id)
  await sleep(SETTLE_MS)
  check('novidade em outro projeto acende o seletor de projeto', (await pingedIds()).includes('project-pages-picker'), await pingedIds())
  await click(TESTID('project-pages-expand'))
  check('expandido não mostra bolinhas', (await pingedIds()).length === 0)
  await click(TESTID('project-pages-collapse'))
  const project = await evaluate(`${STORE('projects')}.selected.id`)
  await evaluate(`${STORE('sidebarScope')}.showAllProjects(); ${STORE('navigation')}.openHome()`)
  await sleep(SETTLE_MS)
  const dockButtons = () => evaluate(`[...document.querySelectorAll('[data-testid="project-pages-dock"] button')].map((b) => [b.dataset.testid, b.disabled])`)
  const noProject = await dockButtons()
  check('sem projeto, as páginas ficam desativadas e o seletor ativo', noProject.every(([id, disabled]) => disabled === (id.startsWith('project-page-') || id === 'project-pages-files')), noProject)
  await screenshot('rodape-sem-projeto')
  await click(TESTID('project-pages-picker'))
  const rows = await evaluate(`[...document.querySelectorAll('[data-testid="project-pages-picker-menu"] [role=menuitem] span')].map((name) => ({ name: name.textContent.trim(), shown: name.getBoundingClientRect().width > 0 && name.scrollWidth <= name.clientWidth, inside: name.getBoundingClientRect().right <= innerWidth }))`)
  check('o menu do rodapé mostra os nomes inteiros, dentro da janela', rows.length >= 2 && rows.every((row) => row.name && row.shown && row.inside), rows)
  await screenshot('rodape-menu')
  await click(`[...document.querySelectorAll('[data-testid="project-pages-picker-menu"] [role=menuitem]')][0]`)
  await sleep(SETTLE_MS)
  check('escolher o projeto reativa as páginas', (await dockButtons()).every(([, disabled]) => !disabled))
  await evaluate(`${STORE('projects')}.select(${project}).then(() => ${STORE('navigation')}.openConversation())`)
  await sleep(SETTLE_MS)
  await click(TESTID('project-page-backlog'))
  check('o rodapé abre a página', (await page()) === 'backlog')
  await click(TESTID('project-page-backlog'))
  await screenshot('ilha-com-files')
  await click(TESTID('topbar-files-button'))
}

async function checkCommitRefreshesIsland() {
  await openConversation()
  await click(TESTID('project-page-diff'))
  const box = TESTID('diff-commit-box')
  await until(`${box}?.querySelector('input')`)
  // Nada vem marcado para o commit: marca todos os arquivos.
  await until(`${box}.parentElement.querySelector('[data-file-row]')`)
  await sleep(SETTLE_MS)
  await click(`${box}.parentElement.querySelector('input[type=checkbox]')`)
  await evaluate(`${box}.querySelector('input').focus()`)
  await send('Input.insertText', { text: 'registra tudo' })
  await sleep(SETTLE_MS)
  await click(`[...${box}.querySelectorAll('button')].find((button) => button.textContent.includes('Commitar'))`)
  check('o commit feito no Diff atualiza as linhas alteradas do painel', await until(`${STORE('projectPages')}.git.totals?.additions === 0`), await evaluate(`${STORE('projectPages')}.git.totals`))
  await screenshot('diff-no-panel')
  await click(TESTID('project-page-diff'))
  await openConversation()
}

async function checkPanelModes() {
  const state = () => evaluate(`(() => {
    const pressed = (id) => document.querySelector('[data-testid="' + id + '"]')?.getAttribute('aria-pressed') === 'true'
    const shown = (id) => { const element = document.querySelector('[data-testid="' + id + '"]'); return Boolean(element && element.getBoundingClientRect().width > 0) }
    return { files: pressed('project-pages-files'), diff: pressed('project-page-diff'), column: shown('workspace-tree-panel'), changes: shown('diff-commit-box'), panel: shown('workspace-editor-pane'), diffTab: shown('panel-diff') }
  })()`)
  const same = (actual, expected) => JSON.stringify(actual) === JSON.stringify(expected)
  const CLOSED = { files: false, diff: false, column: false, changes: false, panel: false, diffTab: false }
  const DIFF = { files: false, diff: true, column: true, changes: true, panel: true, diffTab: true }
  const FILES = { files: true, diff: false, column: true, changes: false, panel: false, diffTab: false }
  const expectState = async (name, expected) => {
    await sleep(SETTLE_MS)
    const actual = await state()
    check(name, same(actual, expected), actual)
  }
  await click(TESTID('project-page-diff'))
  await expectState('Diff abre com a coluna em modo diff e só ele marcado', DIFF)
  await screenshot('modo-diff')
  await click(TESTID('project-pages-files'))
  await expectState('Files no modo Diff só alterna a coluna e fecha o Diff', FILES)
  await evaluate(`${STORE('workspaceTree')}.openFile('app.txt')`)
  await click(TESTID('project-page-diff'))
  await expectState('Diff a partir de Files troca o modo', DIFF)
  await click(TESTID('project-pages-files'))
  await expectState('voltar a Files mantém o que estava aberto no panel', { ...FILES, panel: true })
  await screenshot('modo-files')
  await click(TESTID('project-page-diff'))
  await click(TESTID('project-page-diff'))
  await expectState('desativar o Diff fecha o panel e a coluna', CLOSED)
  await click(TESTID('project-page-diff'))
  await click(TESTID('workspace-tree-close'))
  await expectState('fechar a coluna no modo Diff fecha os dois', CLOSED)
  await evaluate(`${STORE('workspaceTree')}.closeAllFiles()`)
}

async function checkProviderLimits() {
  const window = (percent) => ({ percent, resetsAt: Date.now() + 3600000, durationMins: 300, kind: 'five-hour' })
  const providers = ['antigravity', 'claude', 'codex', 'gemini', 'opencode'].map((providerId, index) => ({
    providerId, primary: window(10 + index), secondary: window(20 + index), updatedAtMs: Date.now(), readFailed: false,
  }))
  await evaluate(`${STORE('usage')}.applySnapshot(${JSON.stringify({ providers, activeLimits: [] })})`)
  await sleep(SETTLE_MS)
  const fit = await evaluate(`(() => { const t = ${TESTID('provider-limits-trigger')}; const side = ${TESTID('app-sidebar')}.getBoundingClientRect(); const r = t.getBoundingClientRect(); return { rings: t.querySelectorAll('svg').length, inside: r.left >= side.left && r.right <= side.right, text: t.innerText } })()`)
  check('o rodapé mostra os cinco provedores dentro da sidebar', fit.rings >= providers.length && fit.inside && !fit.text.includes('+'), fit)
  await screenshot('limites-cinco-provedores')
}

async function checkProjectRemoval() {
  await pickSwitcher(null)
  const openRemoval = async () => {
    await click(TESTID('rail-project-switcher'))
    await click(`${ALL('sidebar-project-option')}.find((row) => row.textContent.includes('${PROJECT_B}')).parentElement.querySelector('[data-testid="rail-project-switcher-more"]')`)
    await click(`[...${TESTID('sidebar-project-actions')}.querySelectorAll('[role=menuitem]')].at(-1)`)
  }
  await openRemoval()
  const asked = await exists(TESTID('confirm-accept'))
  await screenshot('excluir-projeto')
  await click(TESTID('confirm-cancel'))
  check('excluir projeto pede confirmação e cancelar mantém o projeto', asked && (await exists(threadRow('Card em revisão'))))
  await pressEscape()
  await openRemoval()
  await click(TESTID('confirm-accept'))
  await until(`${STORE('projects')}.projects.every((project) => project.name !== '${PROJECT_B}')`)
  check('confirmar exclui o projeto e tira as threads dele dos recentes', (await until(`!${threadRow('Card em revisão')}`)) && (await exists(threadRow('Card em andamento'))))
}

async function checkPlacement() {
  await click(TESTID('topbar-view-settings'))
  await screenshot('menu-visualizacao')
  await click(TESTID('pages-placement-subbar'))
  await click(TESTID('page-visibility-agentes'))
  await pressEscape()
  check('as páginas vão para a SubActionsBar', (await exists(TESTID('project-pages-bar'))) && !(await exists(TESTID('project-pages-island'))))
  check('a página oculta sai da lista', !(await exists(TESTID('project-page-agentes'))) && (await exists(TESTID('project-page-backlog'))))
  await click(TESTID('project-page-backlog'))
  await screenshot('subactionsbar')
  await click(TESTID('project-page-backlog'))
  await evaluate(`${STORE('shellLayout')}.patch({ pagesPlacement: 'hidden' })`)
  await sleep(SETTLE_MS)
  check('"Ocultas" tira as páginas dos dois lugares', !(await exists(TESTID('project-pages-bar'))) && !(await exists(TESTID('project-pages-island'))))
  await evaluate(`${STORE('shellLayout')}.reset()`)
  await sleep(SETTLE_MS)
}

async function checkGlobalWork({ alfa, beta, cards }) {
  await pickSwitcher(null)
  await evaluate(`${STORE('navigation')}.openHome()`)
  await seed.agentState(alfa.id, OTHER_AGENT, 'thinking', { itemId: cards.progress })
  await seed.agentState(beta.id, AGENT, 'thinking', { itemId: cards.review })
  const permission = await seed.askPermission({ projectId: beta.id, agent: AGENT, detail: PERMISSION_THREAD, itemId: cards.review })
  await until(TESTID('global-status'))
  const status = await evaluate(`${TESTID('global-status')}.innerText.replace(/\\s+/g, ' ').trim()`)
  check('com vários agentes, a ActionBar mostra só quem espera, sem seta', status === '1 esperando' && !(await exists(`${TESTID('global-status')}.querySelector('svg')`)), status)
  const shownThread = () => evaluate(`${TESTID('working-threads')}?.querySelector('[aria-hidden="false"]')?.textContent ?? null`)
  const summary = await evaluate(`${TESTID('working-threads')}?.textContent ?? ''`)
  const firstThread = await shownThread()
  const rotated = await waitUntil(async () => ![null, firstThread].includes(await shownThread()), WAIT_MS)
  check('a ActionBar resume o trabalho e alterna entre as threads', summary.startsWith('Trabalhando em') && Boolean(firstThread) && Boolean(rotated), { summary, firstThread })
  await screenshot('inicio-claro')
  await theme('dark')
  await screenshot('inicio-escuro')
  await theme('light')
  // Recolhidas, as páginas ficam desativadas sem projeto; a lista expandida pergunta em qual abrir.
  await click(TESTID('project-pages-expand'))
  await click(TESTID('project-page-backlog'))
  check('sem projeto definido, a página pergunta em qual abrir', (await page()) === 'work-hub' && (await exists(TESTID('project-pages-picker-menu'))))
  await screenshot('escolher-projeto')
  await click(`[...${TESTID('project-pages-picker-menu')}.querySelectorAll('[role=menuitem]')].find((row) => row.textContent.includes('${PROJECT_A}'))`)
  await until(`${STORE('navigation')}.page === 'backlog'`)
  check('escolher o projeto abre a página nele', (await page()) === 'backlog' && (await selectedProject()) === PROJECT_A)
  await click(TESTID('project-pages-collapse'))
  // Como o usuário: a barra expande ao passar o mouse e só então o botão é clicado.
  await evaluate(`document.querySelector('form').dispatchEvent(new PointerEvent('pointerenter'))`)
  await sleep(SETTLE_MS)
  await click(TESTID('global-status'))
  await screenshot('status-global')
  const listed = await evaluate(`${TESTID('global-status-list')}.innerText`)
  const rows = await evaluate(`${ALL('global-work-row')}.length`)
  check('o status global lista o que espera e o que roda nos dois projetos', listed.includes('Card em revisão') && listed.includes(PROJECT_B) && rows === 3, { listed, rows })
  await click(`${TESTID('global-status-list')}.querySelector('[data-testid="global-work-row"]')`)
  await until(`${STORE('navigation')}.conversationOpen && ${STORE('projects')}.selected?.id === ${beta.id}`)
  check('a linha do status global leva à thread de origem', (await evaluate(`${STORE('feed')}.screen.itemId`)) === cards.review && (await selectedProject()) === PROJECT_B)
  await seed.closePermission(permission, beta.id)
  await seed.agentState(alfa.id, OTHER_AGENT, 'idle', { itemId: cards.progress })
  await seed.agentState(beta.id, AGENT, 'idle', { itemId: cards.review })
  await sleep(SETTLE_MS)
  check('sem trabalho pendente o status global some', !(await exists(TESTID('global-status'))))
}

async function checkNarrow() {
  await viewport(560, 800)
  await sleep(SETTLE_MS)
  check('em janela estreita a sidebar sai do caminho', !(await exists(TESTID('app-sidebar'))) && (await exists(TESTID('topbar-show-rail'))))
  await click(TESTID('topbar-show-rail'))
  const opened = await exists(TESTID('sidebar-backdrop'))
  await screenshot('gaveta')
  await pressEscape()
  check('ela abre como gaveta e Esc fecha', opened && !(await exists(TESTID('app-sidebar'))))
  const overflow = await run.horizontalOverflow()
  check('sem rolagem horizontal na janela estreita', !run.hasHorizontalScroll(overflow), overflow)
  await viewport(1440, 900)
  await sleep(SETTLE_MS)
}

async function checkLanguage() {
  await applyLanguage(evaluate, 'en-US')
  await sleep(SETTLE_MS)
  check('os textos da sidebar trocam para inglês', (await evaluate(`${TESTID('work-hub-new-thread')}.innerText.trim()`)) === 'New thread')
  await theme('dark')
  await screenshot('ingles-escuro')
  await theme('light')
  await applyLanguage(evaluate, 'pt-BR')
}

await cdp.connect()
// Só a conversa com a janela em foco é marcada como lida, e a janela do teste pode subir atrás de outra.
await send('Emulation.setFocusEmulationEnabled', { enabled: true })
await cdp.waitForAppMount()
await viewport(1440, 900)
const data = await seedData()
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await theme('light')

const scenarios = [checkSidebar, checkFreeThread, checkFirstSend, checkUnread, checkChannelScope, checkTerminalsSelection, checkCategories, checkRecentChannels, checkProjectOrder, checkIsland, checkCommitRefreshesIsland, checkPanelModes, checkPlacement, checkFixedColumn, checkGlobalWork, checkNarrow, checkLanguage, checkProviderLimits, checkProjectRemoval]
for (const scenario of scenarios) {
  try {
    // O aviso de atualização dos CLIs chega a qualquer momento e cobriria a barra.
    await dismissCornerOverlays(evaluate)
    await scenario(data)
  } catch (error) {
    check(`${scenario.name} terminou sem exceção`, false, String(error))
    await screenshot(`falha-${scenario.name}`)
    await pressEscape()
  }
}
const errors = await evaluate('window.__errs')
check('nenhum erro de JavaScript durante o roteiro', errors.length === 0, errors)
const exitCode = run.report()
cdp.close()
process.exit(exitCode)
