// E2E do modo de execução por tela. Uso (via modo-por-tela-rodar.sh): node e2e/modo-por-tela.cdp.mjs <pre|run|report> <fase>
// Falhas cobertas: modo de um canal ou thread valendo no projeto inteiro; modo do rascunho perdido quando a thread nasce;
// Escape que fecha o diálogo de trás junto com o menu; clique fora que não fecha.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-modo-por-tela'
const STORES = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s`
const MODE_LIST = '[data-testid="execution-mode-list"]'
const GENERAL_CHANNEL_ID = 0
const LABELS = { manual: 'Manual', auto: 'Auto', bypass: 'Bypass', planejamento: 'Plan' }

const kit = createKit({
  identifier: process.env.IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-modo-por-tela.md',
  title: 'Modo de execução por tela',
  scriptName: 'modo-por-tela.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/modo-por-tela-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { invoke, evaluate, clickElement, send } = cdp

const ok = (result, what) => {
  if (result.err !== undefined) throw new Error(`${what} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}
const one = (selector) => `document.querySelector(${JSON.stringify(selector)})`
const exists = (selector) => evaluate(`${one(selector)} !== null`)
const backendMode = async (origin) => ok(await invoke('get_execution_mode', { origin }), 'get_execution_mode')
const modeButton = `[...document.querySelectorAll('button[aria-label^="Modo de execução:"]')].find((el) => el.offsetParent !== null)`
const shownMode = () => evaluate(`(${modeButton})?.getAttribute('aria-label') ?? null`)

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function pressEscape() {
  for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
}

async function openChannel(name) {
  await clickElement(`[...document.querySelectorAll('[data-testid="sidebar-channel"]')].find((el) => el.textContent.includes(${JSON.stringify(name)}))`)
  await waitUntil(() => evaluate(`Boolean(${modeButton})`))
}

async function openModeMenu() {
  await clickElement(modeButton)
  if (!(await waitUntil(() => exists(MODE_LIST)))) throw new Error('o menu de modo não abriu')
}

async function pickMode(mode) {
  await openModeMenu()
  await clickElement(one(`[data-testid="execution-mode-option-${mode}"]`))
  await waitUntil(async () => !(await exists(MODE_LIST)))
}

// A barra lateral só lista canais com um projeto escolhido.
async function pickProjectInSidebar(name) {
  const option = `[...document.querySelectorAll('[data-testid="sidebar-project-option"]')].find((el) => el.textContent.includes(${JSON.stringify(name)}))`
  await clickElement(one('[data-testid="rail-project-switcher"]'))
  await waitUntil(() => evaluate(`Boolean(${option})`))
  await clickElement(option)
  const channelsTab = '[data-testid="sidebar-tab-channels"]'
  await waitUntil(() => exists(channelsTab))
  await clickElement(one(channelsTab))
}

async function setUp() {
  const name = `Projeto Modo ${Date.now()}`
  const path = mkdtempSync(join(tmpdir(), 'vokia-e2e-modo-'))
  const project = ok(await invoke('create_project', { input: { name, symbol: 'folder', description: '', origin: { kind: 'folder', path } } }), 'create_project').id
  ok(await invoke('select_project', { id: project }), 'select_project')
  const members = ok(await invoke('list_agents'), 'list_agents').agents.slice(0, 2).map((agent) => agent.id)
  const front = ok(await invoke('create_channel', { projectId: project, name: 'front', members }), 'create_channel').id
  const back = ok(await invoke('create_channel', { projectId: project, name: 'back', members }), 'create_channel').id
  await evaluate(`${STORES}.get('projects').load().then(() => ${STORES}.get('channels').load())`)
  await evaluate(`${STORES}.get('navigation').openConversation()`)
  // O estado do modo só nasce com a barra na tela; sem o aviso aceito, o bypass abre a confirmação em vez de valer.
  if (!(await waitUntil(() => evaluate(`${STORES}.has('execution-mode')`)))) throw new Error('o modo de execução não carregou')
  await evaluate(`${STORES}.get('execution-mode').acknowledgeWarning()`)
  await dismissCornerOverlays(evaluate)
  await pickProjectInSidebar(name)
  await waitUntil(() => evaluate(`document.querySelectorAll('[data-testid="sidebar-channel"]').length >= 3`))
  return { project, front, back }
}

async function checkChannels({ project, front, back }) {
  await openChannel('front')
  const before = await shownMode()
  await pickMode('bypass')
  await waitUntil(async () => (await backendMode({ projectId: project, channelId: front })) === 'bypass')
  const inFront = await shownMode()
  await screenshot('1-front-bypass')
  check('1: escolher bypass no #front muda o botão do #front', inFront !== before && inFront.includes(LABELS.bypass), { before, inFront })
  await openChannel('back')
  const inBack = await shownMode()
  await screenshot('2-back-intacto')
  check('1: o #back continua no modo que tinha', inBack === before, { before, inBack })
  await openChannel('geral')
  check('1: o #geral continua no modo que tinha', (await shownMode()) === before, await shownMode())
  const backend = {
    front: await backendMode({ projectId: project, channelId: front }),
    back: await backendMode({ projectId: project, channelId: back }),
    general: await backendMode({ projectId: project, channelId: GENERAL_CHANNEL_ID }),
    project: await backendMode({ projectId: project }),
  }
  check('1: no backend só o #front está em bypass', backend.front === 'bypass' && [backend.back, backend.general, backend.project].every((mode) => mode !== 'bypass'), backend)
  await openChannel('back')
  await pickMode('manual')
  await openChannel('front')
  check('1: mudar o #back depois não tira o #front do bypass', (await shownMode()).includes(LABELS.bypass), await shownMode())
}

async function checkThread({ project }) {
  await evaluate(`${STORES}.get('navigation').openHome()`)
  const field = '[data-testid="ephemeral-composer-field"], textarea'
  await waitUntil(() => evaluate(`Boolean(${modeButton})`))
  const projectBefore = await backendMode({ projectId: project })
  await pickMode('manual')
  await clickElement(one(field))
  await send('Input.insertText', { text: 'oi, tudo bem?' })
  for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 })
  const roomId = await waitUntil(() => evaluate(`(() => { const view = ${STORES}.get('navigation').workView; return view.kind === 'room' ? view.roomId : null })()`), 15000)
  check('2: o primeiro envio cria a thread', Boolean(roomId), roomId)
  const roomMode = await waitUntil(async () => (await backendMode({ projectId: project, roomId })) === 'manual' && 'manual', 10000)
  await screenshot('3-thread-manual')
  check('2: a thread nasce com o modo escolhido no rascunho', roomMode === 'manual' && (await shownMode()).includes(LABELS.manual), { roomMode, shown: await shownMode() })
  check('2: o projeto continua no modo que tinha', (await backendMode({ projectId: project })) === projectBefore, projectBefore)
}

async function checkDismiss() {
  await openChannel('front')
  await openModeMenu()
  await pressEscape()
  check('3: Escape fecha o menu de modo', await waitUntil(async () => !(await exists(MODE_LIST))))
  await openModeMenu()
  await clickElement(one('[data-testid="sidebar-brand"]'))
  check('3: clique fora fecha o menu de modo', await waitUntil(async () => !(await exists(MODE_LIST))))

  const switcher = '[data-testid="rail-project-switcher-menu"]'
  await clickElement(one('[data-testid="rail-project-switcher"]'))
  await waitUntil(() => exists(switcher))
  await clickElement(`[...document.querySelectorAll('[data-testid="rail-project-switcher-more"]')][0]`)
  const actions = '[data-testid="sidebar-project-actions"]'
  await waitUntil(() => exists(actions))
  await pressEscape()
  const nested = { actions: await exists(actions), switcher: await exists(switcher) }
  check('3: com as ações do projeto abertas sobre a lista, o Escape fecha só as ações', !nested.actions && nested.switcher, nested)
  await pressEscape()
  const closed = await waitUntil(async () => !(await exists(switcher)))
  const focus = await evaluate(`document.activeElement?.getAttribute('data-testid')`)
  check('3: o segundo Escape fecha a lista e devolve o foco ao botão', closed && focus === 'rail-project-switcher', { closed, focus })
}

const RUN = {
  async modo() {
    const world = await setUp()
    await checkChannels(world)
    await checkThread(world)
    await checkDismiss()
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await RUN[PHASE]()
  } catch (error) {
    await screenshot('falha').catch(() => {})
    throw error
  } finally {
    cdp.close()
  }
}

mkdirSync(OUT_DIR, { recursive: true })
if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
