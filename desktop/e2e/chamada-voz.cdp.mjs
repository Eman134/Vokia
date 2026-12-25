// E2E da chamada de voz em todo o app. Uso (via chamada-voz-rodar.sh): node e2e/chamada-voz.cdp.mjs
// Fora de thread o pedido falado vai para Ember; numa thread ou conversa livre, vai para ela. Áudio, Whisper e app reais.
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { agentTurns, installWhisper } from './chamada-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const LOAD_TIMEOUT_MS = 15000
const SPEECH_TIMEOUT_MS = 90000
const SETTLE_MS = 800
const AGENT_DELAY_MS = 1500
const SPOKEN_RE = /bot[aã]o|azul|t[ií]tulo|tamanho|cor\b/i
const LEADER = 'ember'
const AGENT = 'argo'
const SECOND_AGENT = 'lumen'
const THREAD_TITLE = 'Ajustar tela de login'
const DONE_TITLE = 'Tarefa encerrada'
const CHANNEL = 'design'
const STORE_JS = (id) => `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-chamada-voz.md',
  title: 'Chamada de voz em todo o Vokia',
  scriptName: 'chamada-voz.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/chamada-voz-rodar.sh',
})
const { cdp, check, navigate, openConversation, viewport, screenshot, sleep } = run
const { evaluate, invoke } = cdp
const exists = (testId) => evaluate(`Boolean(${TESTID(testId)})`)
const press = (testId) => evaluate(`${TESTID(testId)}.click()`)
const appears = (testId, timeout = LOAD_TIMEOUT_MS) => waitUntil(() => exists(testId), timeout)
const vanishes = (testId, timeout = LOAD_TIMEOUT_MS) => waitUntil(async () => !(await exists(testId)), timeout)
const showScreen = (screen) => evaluate(`${STORE_JS('feed')}.showScreen(${JSON.stringify(screen)})`)
const pageText = () => evaluate(`document.body.innerText`)
const hasTypingField = () => evaluate(`Boolean(document.querySelector('form input[role=combobox], form textarea'))`)
const startLabel = () => evaluate(`${TESTID('voice-call-start')}?.getAttribute('aria-label') ?? ''`)
let projectId = 0
let folder = ''

async function mustInvoke(cmd, args) {
  const result = await invoke(cmd, args)
  if (result.err !== undefined) throw new Error(`${cmd} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

// Pedidos falados que o app registrou, com destino e escopo.
const spokenRequests = async () =>
  (await evaluate(`${STORE_JS('feed')}.feed.filter((e) => e.type === 'message' && e.from === 'user').map((e) => ({ to: e.to, text: e.text, itemId: e.itemId ?? null, channelId: e.channelId ?? null }))`))
    .filter((entry) => SPOKEN_RE.test(entry.text))

async function startCall() {
  if (!(await appears('voice-call-start'))) return false
  await press('voice-call-start')
  return Boolean(await appears('voice-call-island'))
}

async function hangUp() {
  if (await exists('voice-call-stop')) await press('voice-call-stop')
  return Boolean(await vanishes('voice-call-island', SPEECH_TIMEOUT_MS))
}

async function nextRequest(before) {
  await waitUntil(async () => (await spokenRequests()).length > before, SPEECH_TIMEOUT_MS)
  return (await spokenRequests())[before] ?? null
}

async function createThread(title, column) {
  const created = await mustInvoke('create_backlog_item', { projectId, request: { title, description: title, origin: 'conversa' }, workspace: null })
  await mustInvoke('save_backlog_item', { projectId, base: created, item: { ...created, who: AGENT } })
  await mustInvoke('move_backlog_item', { projectId, id: created.id, column })
  return created.id
}

async function checkButtonEverywhere() {
  for (const page of ['backlog', 'canvas', 'diff']) {
    await navigate(page)
    await sleep(SETTLE_MS)
    check(`o botão de chamada está na barra em ${page}`, await exists('voice-call-start'))
    check(`em ${page} a chamada vai para Ember no #geral`, /Ember.*#geral/.test(await startLabel()), await startLabel())
  }
  await navigate('backlog')
  await sleep(SETTLE_MS)
  check('o botão aparece com a barra compacta, sem campo de digitar', !(await hasTypingField()) && (await exists('voice-call-start')))
  await screenshot('barra-compacta')
}

async function checkEmberByDefault() {
  check('a chamada começa pela barra compacta', await startCall())
  await openConversation()
  await showScreen({ kind: 'channel', channel: 'geral' })
  await sleep(SETTLE_MS)
  check('navegar para a conversa mantém a chamada', await exists('voice-call-island'))
  const request = await nextRequest(0)
  check('fora de thread a fala vai para Ember no #geral', request?.to === LEADER && request.itemId === null && (request.channelId ?? 0) === 0, request)
  const answered = await waitUntil(() => agentTurns().some((turn) => turn.role.includes('Ember') && SPOKEN_RE.test(turn.message ?? '')), SPEECH_TIMEOUT_MS)
  check('Ember recebe o que foi falado', answered)
  await screenshot('ember-no-geral')
  check('encerrar devolve a barra normal', await hangUp())
  await checkRecap('no #geral', 'light')
}

const recapStatuses = () => evaluate(`[...document.querySelectorAll('[data-testid=call-recap-request]')].map((row) => row.dataset.status)`)

// O recap sai ao desligar; o pedido que ainda andava passa a feito quando a resposta chega.
async function checkRecap(where, theme) {
  check(`${where}: o recap da chamada aparece como mensagem do agente`, await appears('call-recap'))
  check(`${where}: o recap mostra o que foi pedido`, SPOKEN_RE.test(await evaluate(`${TESTID('call-recap')}?.innerText ?? ''`)))
  const settled = await waitUntil(async () => (await recapStatuses()).every((status) => status !== 'running'), SPEECH_TIMEOUT_MS)
  check(`${where}: todos os pedidos do recap ganham desfecho`, settled, await recapStatuses())
  check(`${where}: a conversa não mostra o marcador interno`, !(await pageText()).includes('vokia:'))
  await evaluate(`document.documentElement.style.colorScheme = '${theme}'`)
  await evaluate(`${TESTID('call-recap')}.scrollIntoView({ block: 'center' })`)
  await sleep(SETTLE_MS)
  await screenshot(`recap-${theme}`)
  await evaluate(`document.documentElement.style.colorScheme = ''`)
}

async function checkThread(threadId, channelId) {
  await showScreen({ kind: 'thread', itemId: threadId })
  await sleep(SETTLE_MS)
  check('na thread a barra não tem campo de digitar e mantém o botão', !(await evaluate(`Boolean(document.querySelector('form input[role=combobox]'))`)) && (await exists('voice-call-start')))
  check('na thread o botão aponta para ela', (await startLabel()).includes(THREAD_TITLE), await startLabel())
  await screenshot('thread-botao')
  const before = (await spokenRequests()).length
  check('a chamada começa na thread', await startCall())
  const request = await nextRequest(before)
  check('na thread a fala vai para o agente e o card dela', request?.itemId === threadId && request.to === AGENT, request)
  await screenshot('thread-em-chamada')
  await showScreen({ kind: 'channel', channel: 'geral' })
  await sleep(SETTLE_MS)
  const later = await nextRequest(before + 1)
  check('trocar de tela não muda o destino da chamada', later?.itemId === threadId, later)
  await hangUp()
  await showScreen({ kind: 'thread', itemId: threadId })
  await sleep(SETTLE_MS)
  await checkRecap('na thread', 'dark')
  const inThread = (await spokenRequests()).filter((entry) => entry.itemId === threadId).length
  const count = () => evaluate(`document.querySelectorAll('[data-testid=conversation-composer]').length && document.body.innerText.split('\\n').filter((line) => ${SPOKEN_RE}.test(line)).length`)
  await showScreen({ kind: 'channel', channel: channelId })
  await sleep(SETTLE_MS)
  check('os pedidos da thread e do #geral não vazam para outro canal', inThread > 0 && (await count()) === 0, await count())
  check('os recaps da thread e do #geral não vazam para outro canal', !(await exists('call-recap')))
  await screenshot('outro-canal')
}

async function checkChannel(channelId) {
  check('num canal a chamada vai para Ember nesse canal', (await startLabel()).includes('Ember') && (await startLabel()).includes(`#${CHANNEL}`), await startLabel())
  const before = (await spokenRequests()).length
  await startCall()
  const request = await nextRequest(before)
  check('num canal a fala fica no canal aberto', request?.to === LEADER && request.channelId === channelId && request.itemId === null, request)
  await hangUp()
}

async function checkDoneThread(doneId) {
  await showScreen({ kind: 'thread', itemId: doneId })
  await sleep(SETTLE_MS)
  check('numa thread concluída o botão fica desabilitado', await evaluate(`${TESTID('voice-call-start')}?.disabled === true`))
}

async function checkRoom() {
  const draft = { kind: 'chat', title: 'Conversa livre E2E', projectId, members: [{ projectId: null, agentId: LEADER, agentName: 'Ember', avatar: null }], providerId: 'claude' }
  const room = await evaluate(`${STORE_JS('ephemeral')}.create(${JSON.stringify(draft)})`)
  await evaluate(`${STORE_JS('navigation')}.openRoom(${JSON.stringify(room.id)})`)
  await sleep(SETTLE_MS)
  check('na conversa livre o botão aponta para ela', (await startLabel()).includes(draft.title), await startLabel())
  const before = (await spokenRequests()).length
  check('a chamada começa na conversa livre', await startCall())
  const stored = async () => (await mustInvoke('list_ephemeral_messages', { roomId: room.id, limit: 50 }))
  const sent = await waitUntil(async () => (await stored()).some((m) => m.fromAgent === 'user' && SPOKEN_RE.test(m.text)), SPEECH_TIMEOUT_MS)
  check('na conversa livre a fala vai para ela', sent, await stored())
  check('a conversa livre responde', await waitUntil(async () => (await stored()).some((m) => m.fromAgent !== 'user'), SPEECH_TIMEOUT_MS), await stored())
  check('o pedido da conversa livre não vai para o projeto', (await spokenRequests()).length === before)
  check('na conversa livre o recap sai ao encerrar', (await hangUp()) && Boolean(await appears('call-recap')))
  check('a conversa livre marca a mensagem de voz', await exists('voice-call-mark'))
  await screenshot('conversa-livre')
}

async function checkHiddenBarEndsCall() {
  await startCall()
  await evaluate(`${STORE_JS('shellLayout')}.showActionBar = false`)
  check('esconder a barra encerra a chamada', await waitUntil(() => evaluate(`${STORE_JS('voiceCall')}.target === null`), SPEECH_TIMEOUT_MS))
  await evaluate(`${STORE_JS('shellLayout')}.showActionBar = true`)
}

async function checkNarrow() {
  await navigate('backlog')
  await viewport(720, 800)
  await evaluate(`document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))`)
  await sleep(SETTLE_MS)
  const inside = await evaluate(`(() => { const pill = document.querySelector('form').getBoundingClientRect(); const box = ${TESTID('voice-call-start')}.getBoundingClientRect(); return pill.left >= 0 && pill.right <= innerWidth && box.right <= pill.right })()`)
  check('em janela estreita o botão cabe na barra', inside)
  await screenshot('barra-estreita')
}

async function main() {
  await cdp.connect()
  await viewport(1400, 900)
  writeFileSync(join(process.env.FAKE_CLAUDE_DIR, 'fake-config.json'), JSON.stringify({ delayMs: AGENT_DELAY_MS }))
  await cdp.waitForAppMount()
  folder = createGitRepo('vokia-e2e-chamada-voz-', { 'README.md': 'chamada\n' })
  await Promise.all([installWhisper(), selectFolderProject(evaluate, { name: 'Chamada geral E2E', folder, storeJs: STORE_JS })])
  projectId = await evaluate(`${STORE_JS('projects')}.selected.id`)
  await dismissCornerOverlays(evaluate)
  await mustInvoke('set_setting', { key: 'active_llm', value: JSON.stringify({ cli: 'claude', modelTier: null, model: null }) })
  const threadId = await createThread(THREAD_TITLE, 'In progress')
  const doneId = await createThread(DONE_TITLE, 'Done')
  const channel = await mustInvoke('create_channel', { projectId, name: CHANNEL, members: [AGENT, SECOND_AGENT] })
  await evaluate(`Promise.all([${STORE_JS('channels')}.load(${projectId}), ${STORE_JS('backlog')}.load(${projectId})])`)

  await checkButtonEverywhere()
  await checkEmberByDefault()
  await checkThread(threadId, channel.id)
  await checkChannel(channel.id)
  await checkDoneThread(doneId)
  await checkRoom()
  await checkHiddenBarEndsCall()
  await checkNarrow()
}

try {
  await main()
  const errors = await evaluate('window.__errs ?? []')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} catch (error) {
  check('o roteiro roda até o fim', false, String(error?.stack ?? error))
  await screenshot('falha').catch(() => {})
} finally {
  cdp.close()
  try {
    if (folder) rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 })
  } catch (error) {
    run.info('pasta temporária não removida', String(error))
  }
}
process.exit(run.report())
