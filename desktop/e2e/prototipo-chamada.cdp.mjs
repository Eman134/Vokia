// E2E da chamada de voz no protótipo. Uso (via prototipo-chamada-rodar.sh): node e2e/prototipo-chamada.cdp.mjs
// App Tauri real: o WebView recebe um WAV como microfone, o whisper.cpp local transcreve e o agente (CLI falsa) recebe
// os pedidos. Cobre Whisper ausente, modos, envio um de cada vez, escopo de canal, encerrar e sair do protótipo.
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const APP_DATA = join(process.env.APPDATA, process.env.IDENTIFIER)
const WHISPER_BIN = process.env.E2E_WHISPER_BIN ?? join(process.env.APPDATA, 'com.vokia.desktop', 'whisper', 'bin')
const WHISPER_MODEL = process.env.E2E_WHISPER_MODEL
const MODEL_URL = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin'
const LOAD_TIMEOUT_MS = 15000
const SPEECH_TIMEOUT_MS = 90000
const AGENT_DELAY_MS = 9000
const SETTLE_MS = 800
const TITLE = 'Fluxo de login'
const AGENT = 'argo'
const SECOND_AGENT = 'lumen'
const CALL_PREFIX = 'Chamada de voz no protótipo'
const OTHER_CHANNEL = 'outro'
const MARKER = '#decisao'
const QUESTION = 'Qual tom de azul você prefere'
const REPLY = 'Pronto, tom aplicado no protótipo.'
const TYPED = 'deixe o cabeçalho maior'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const ENTRIES = `[...document.querySelectorAll('[data-testid^=artifacts-group-] button[aria-label]:not([aria-expanded])')]`
const HOVER_BAR_JS = `document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-prototipo-chamada.md',
  title: 'Chamada de voz no protótipo',
  scriptName: 'prototipo-chamada.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/prototipo-chamada-rodar.sh',
})
const { cdp, check, info, navigate, openConversation, viewport, screenshot, sleep } = run
const { evaluate, invoke, send, clickElement } = cdp
const exists = (testId) => evaluate(`Boolean(${TESTID(testId)})`)
const press = (testId) => evaluate(`${TESTID(testId)}.click()`)
const appears = (testId, timeout = LOAD_TIMEOUT_MS) => waitUntil(() => exists(testId), timeout)
const vanishes = (testId, timeout = LOAD_TIMEOUT_MS) => waitUntil(async () => !(await exists(testId)), timeout)
const pageText = () => evaluate(`document.body.innerText`)
const pressEscape = () => send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
let projectId = 0
let folder = ''

async function mustInvoke(cmd, args) {
  const result = await invoke(cmd, args)
  if (result.err !== undefined) throw new Error(`${cmd} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

// Tudo que chegou ao agente, na ordem.
function agentMessages() {
  const path = join(FAKE_DIR, 'fake-log.jsonl')
  if (!existsSync(path)) return []
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line).message ?? '')
}

const agentCalls = () => agentMessages().filter((message) => message.includes(CALL_PREFIX))

// Roteiro do agente a partir da próxima chamada; o que já aconteceu fica como nulo.
function scriptNextReplies(replies) {
  const script = [...agentMessages().map(() => null), ...replies]
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify({ delayMs: AGENT_DELAY_MS, script }))
}

async function installWhisper() {
  cpSync(WHISPER_BIN, join(APP_DATA, 'whisper', 'bin'), { recursive: true })
  const models = join(APP_DATA, 'whisper', 'models')
  mkdirSync(models, { recursive: true })
  const target = join(models, 'ggml-base.bin')
  if (WHISPER_MODEL) return copyFileSync(WHISPER_MODEL, target)
  const response = await fetch(MODEL_URL)
  if (!response.ok) throw new Error(`download do modelo falhou: ${response.status}`)
  writeFileSync(target, Buffer.from(await response.arrayBuffer()))
}

async function reopen() {
  await navigate('canvas')
  // Depois de uma chamada o protótipo continua aberto e a lista não está na tela.
  if (!(await evaluate(`Boolean(${STORE_JS('prototypeEditor')}.barTarget)`))) {
    await waitUntil(async () => (await evaluate(`${ENTRIES}.length`)) > 0, LOAD_TIMEOUT_MS)
    await clickElement(`${ENTRIES}.find((b) => b.getAttribute('aria-label').includes(${JSON.stringify(TITLE)}))`)
  }
  await waitUntil(() => evaluate(`Boolean(${STORE_JS('prototypeEditor')}.barTarget?.assignee)`), LOAD_TIMEOUT_MS)
  await evaluate(HOVER_BAR_JS)
}

async function openPrototype() {
  const created = await mustInvoke('create_artifact', { projectId, document: { kind: 'prototipo', title: TITLE } })
  const frameId = JSON.parse(created.body).frames[0].id
  const tokens = { radius: 14, gap: 14, theme: 'light', font: 'serif' }
  await mustInvoke('prototype_edit_layers', { projectId, id: created.id, frameId, operations: [{ op: 'set_tokens', tokens }], author: AGENT })
  await reopen()
  return created.id
}

async function startCall() {
  await evaluate(HOVER_BAR_JS)
  if (!(await appears('voice-call-start'))) return false
  await press('voice-call-start')
  return Boolean(await appears('voice-call-island'))
}

async function checkMissingWhisper() {
  check('o botão de chamada aparece com o protótipo aberto', await appears('voice-call-start'))
  check('a chamada abre a barra mesmo sem o Whisper', await startCall())
  check('sem modelo, a barra oferece instalar o Whisper', await appears('whisper-setup-popover'))
  await pressEscape()
  check('Escape no convite de instalação encerra a chamada', await vanishes('voice-call-island'))
}

// O ditado usa o mesmo gravador da chamada: segue inserindo o texto no campo sem enviar.
async function checkDictation() {
  await evaluate(HOVER_BAR_JS)
  await appears('action-bar-mic')
  await press('action-bar-mic')
  const listening = await waitUntil(() => evaluate(`/bot[aã]o|azul|t[ií]tulo|tamanho|cor/i.test(document.querySelector('form').innerText)`), SPEECH_TIMEOUT_MS)
  check('o ditado mostra as palavras ao vivo', listening)
  await press('action-bar-mic')
  const draft = `document.querySelector('form input[role=combobox]')?.value ?? ''`
  const written = await waitUntil(() => evaluate(`/bot[aã]o|azul|t[ií]tulo|tamanho|cor/i.test(${draft})`), SPEECH_TIMEOUT_MS)
  check('parar o ditado deixa o texto no campo', written, await evaluate(draft))
  check('o ditado não envia nada sozinho', agentCalls().length === 0)
}

async function checkModeMenu() {
  await press('voice-call-mode')
  check('o menu de modo abre com os três modos', (await appears('voice-call-mode-direct')) && (await exists('voice-call-mode-careful')))
  await screenshot('chamada-modos')
  await evaluate(`${TESTID('voice-call-mode-direct')}.focus()`)
  await pressEscape()
  const closed = await vanishes('voice-call-mode-direct')
  const focused = await evaluate(`document.activeElement === ${TESTID('voice-call-mode')}`)
  check('Escape fecha o menu, devolve o foco e a chamada segue', closed && focused && (await exists('voice-call-island')))
  await press('voice-call-mode')
  await press('voice-call-mode-direct')
  check('o modo escolhido aparece no botão', await waitUntil(() => evaluate(`${TESTID('voice-call-mode')}.innerText.includes('Direto')`), LOAD_TIMEOUT_MS))
}

async function checkSpeechBecomesRequests(docId) {
  // Fila do app sempre vazia: enquanto o agente responde, a chamada guarda as falas em vez de empilhar pedidos.
  let maxQueued = 0
  const callsReach = (total) =>
    waitUntil(async () => {
      maxQueued = Math.max(maxQueued, await evaluate(`${STORE_JS('requests')}.projectQueue.length`))
      return agentCalls().length >= total
    }, SPEECH_TIMEOUT_MS)
  const first = await callsReach(1)
  const [request = ''] = agentCalls()
  check('a fala vira um pedido ao agente sem o usuário digitar', first, { request })
  check('o pedido leva o link do protótipo', request.includes(`artifact://${docId}`), request.slice(0, 200))
  check('o pedido traz o que foi falado', /bot[aã]o|azul|t[ií]tulo|tamanho/i.test(request), request.slice(0, 600))
  await screenshot('chamada-em-andamento')
  const second = await callsReach(2)
  check('a fala seguinte vira outro pedido depois da resposta', second, { total: agentCalls().length })
  check('a chamada envia um pedido por vez (fila vazia)', maxQueued === 0, { maxQueued })
}

// No modo cuidadoso a fala ainda está esperando a pausa longa quando o usuário encerra: ela não pode se perder.
async function checkStopFlushes() {
  await reopen()
  check('uma segunda chamada começa', await startCall())
  await press('voice-call-mode')
  await press('voice-call-mode-careful')
  const before = agentCalls().length
  const heard = await waitUntil(
    () => evaluate(`/bot[aã]o|azul|t[ií]tulo|tamanho|cor/i.test(${TESTID('voice-call-status')}?.innerText ?? '')`),
    SPEECH_TIMEOUT_MS,
  )
  check('a barra mostra o que está sendo ouvido', heard)
  await press('voice-call-stop')
  check('a chamada fecha depois do envio final', await vanishes('voice-call-island', SPEECH_TIMEOUT_MS))
  const flushed = await waitUntil(() => agentCalls().length > before, SPEECH_TIMEOUT_MS)
  check('encerrar envia a fala que ainda esperava a pausa', flushed, { before, after: agentCalls().length })
}

async function checkChannelScope() {
  const other = await mustInvoke('create_channel', { projectId, name: OTHER_CHANNEL, members: [AGENT, SECOND_AGENT] })
  await evaluate(`${STORE_JS('channels')}.load(${projectId})`)
  await openConversation()
  const show = async (channel) => {
    await evaluate(`${STORE_JS('feed')}.showScreen(${JSON.stringify({ kind: 'channel', channel })})`)
    await sleep(SETTLE_MS)
  }
  const threadId = await evaluate(`${STORE_JS('backlog')}.items.find((item) => item.title === ${JSON.stringify(TITLE)})?.id`)
  await evaluate(`${STORE_JS('feed')}.showScreen(${JSON.stringify({ kind: 'thread', itemId: threadId })})`)
  check('o pedido da chamada aparece na thread do protótipo', await waitUntil(async () => (await pageText()).includes(CALL_PREFIX), LOAD_TIMEOUT_MS), { threadId })
  await screenshot('thread-do-prototipo')
  await show('geral')
  check('o pedido da chamada não vaza para o #geral', !(await pageText()).includes(CALL_PREFIX))
  await screenshot('canal-geral')
  await show(other.id)
  check('o outro canal está aberto', (await pageText()).includes(`#${OTHER_CHANNEL}`) && !(await evaluate(`${STORE_JS('feed')}.screen.channel === 'geral'`)))
  check('o pedido da chamada não vaza para outro canal', !(await pageText()).includes(CALL_PREFIX))
  await screenshot('canal-outro')
  await show('geral')
}

// Com o protótipo no panel ao lado do Work, a barra e os controles ficam dentro das bordas do panel.
async function checkPanelPlacement(docId) {
  await evaluate(`${STORE_JS('navigation')}.goTo('work-hub')`)
  await evaluate(`${STORE_JS('sidePanel')}.openArtifact(${JSON.stringify(docId)})`)
  await waitUntil(() => evaluate(`Boolean(${STORE_JS('prototypeEditor')}.barTarget?.assignee)`), LOAD_TIMEOUT_MS)
  await evaluate(HOVER_BAR_JS)
  await sleep(SETTLE_MS)
  const inside = (testId) =>
    evaluate(`(() => {
      const panel = document.querySelector('[data-testid=artifact-pane-view]')?.getBoundingClientRect()
      const box = ${TESTID(testId)}?.getBoundingClientRect()
      return Boolean(panel && box && box.width > 0 && box.left >= panel.left && box.right <= panel.right + 1)
    })()`)
  check('os controles do protótipo ficam dentro do panel', await inside('sub-actions-bar'))
  check('a barra com a chamada fica dentro do panel', await inside('voice-call-start'))
  check('só existe um conjunto de controles', (await evaluate(`document.querySelectorAll('[data-testid=sub-actions-bar]').length`)) === 1)
  await screenshot('work-com-prototipo-no-panel')
  return inside
}

// A pergunta do agente aparece no cartão da chamada, sem balão nem caixa de decisões, e a fala a responde.
async function checkQuestionCard(inside) {
  // Sem nada em andamento, a primeira fala desta chamada é o pedido que o agente responde com a pergunta.
  const idle = () => evaluate(`${STORE_JS('feed')}.activeAgents.length === 0 && ${STORE_JS('requests')}.projectQueue.length === 0`)
  await waitUntil(async () => (await idle()) && (await sleep(SETTLE_MS), await idle()), SPEECH_TIMEOUT_MS)
  await dismissCornerOverlays(evaluate)
  scriptNextReplies([`Uma dúvida.\n${MARKER} pergunta|${QUESTION}|Preciso disso para continuar|`, REPLY])
  check('a chamada começa com o protótipo no panel', await startCall())
  await press('voice-call-mode')
  await press('voice-call-mode-direct')
  const asked = await waitUntil(() => evaluate(`(${TESTID('voice-call-card')}?.innerText ?? '').includes(${JSON.stringify(QUESTION)})`), SPEECH_TIMEOUT_MS)
  check('a pergunta do agente abre o cartão da chamada', asked)
  check('o cartão fica dentro do panel', await inside('voice-call-card'))
  check('a caixa de decisões não aparece na chamada', !(await exists('decisions-button')))
  check('o balão de decisão pendente não aparece', !(await pageText()).includes('Decisão pendente'))
  await screenshot('chamada-pergunta')
  const before = agentMessages().length
  const answered = await waitUntil(() => agentMessages().length > before, SPEECH_TIMEOUT_MS)
  const answer = agentMessages()[before] ?? ''
  check('a fala dita depois responde à pergunta', answered && answer.includes(`"${QUESTION}": `) && !answer.includes(CALL_PREFIX) && /bot[aã]o|azul|t[ií]tulo|tamanho|cor/i.test(answer), answer.slice(-500))
  check('a decisão deixa de estar pendente', (await evaluate(`${STORE_JS('decisions')}.pendingCount`)) === 0)
  const replied = await waitUntil(() => evaluate(`(${TESTID('voice-call-card')}?.innerText ?? '').includes(${JSON.stringify(REPLY)})`), SPEECH_TIMEOUT_MS)
  check('a resposta do agente aparece no cartão', replied)
  await screenshot('chamada-resposta')
  // A segunda fala do áudio cai enquanto o agente trabalha, antes da pergunta: ela espera e sai depois como pedido.
  const resumed = await waitUntil(() => agentMessages().slice(before + 1).some((message) => message.includes(CALL_PREFIX)), SPEECH_TIMEOUT_MS)
  check('o pedido dito antes da pergunta sai depois da resposta', resumed)
}

async function checkTypedReply() {
  await press('voice-call-mute')
  // Pausa para o pedido falado que já estava em andamento terminar e a resposta dele chegar.
  await waitUntil(() => exists('voice-call-card-reply'), SPEECH_TIMEOUT_MS)
  await evaluate(`(() => {
    const root = ${TESTID('voice-call-card-reply')}
    const field = root.matches('input') ? root : root.querySelector('input')
    field.value = ${JSON.stringify(TYPED)}
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await evaluate(`(() => {
    const root = ${TESTID('voice-call-card-reply')}
    const field = root.matches('input') ? root : root.querySelector('input')
    field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
  })()`)
  const sent = await waitUntil(() => agentCalls().some((message) => message.includes(TYPED)), SPEECH_TIMEOUT_MS)
  check('escrever no cartão envia o pedido mesmo com o microfone mutado', sent)
  await press('voice-call-stop')
  check('encerrar no panel devolve a barra normal', await vanishes('voice-call-island', SPEECH_TIMEOUT_MS))
}

async function main() {
  await cdp.connect()
  await viewport(1400, 900)
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify({ delayMs: AGENT_DELAY_MS }))
  await cdp.waitForAppMount()
  folder = createGitRepo('vokia-e2e-chamada-', { 'README.md': 'chamada\n' })
  await selectFolderProject(evaluate, { name: 'Chamada E2E', folder, storeJs: STORE_JS })
  projectId = await evaluate(`${STORE_JS('projects')}.selected.id`)
  await dismissCornerOverlays(evaluate)
  // Banco novo não tem modelo padrão: sem a escolha o app não elege um provedor para o agente.
  await mustInvoke('set_setting', { key: 'active_llm', value: JSON.stringify({ cli: 'claude', modelTier: null, model: null }) })
  const docId = await openPrototype()

  await checkMissingWhisper()
  await installWhisper()
  // O botão de ditado consulta o Whisper ao ser montado: sair e voltar o faz ver a instalação feita por fora do app.
  await openConversation()
  await sleep(SETTLE_MS)
  await reopen()
  await checkDictation()
  await evaluate(`(() => { const field = document.querySelector('form input[role=combobox]'); field.value = ''; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)

  check('a chamada começa', await startCall())
  check('o modo padrão é o equilibrado', await evaluate(`${TESTID('voice-call-mode')}.innerText.includes('Equilibrado')`))
  check('a onda da voz aparece na barra', await exists('voice-call-waveform'))
  await checkModeMenu()
  await checkSpeechBecomesRequests(docId)
  await press('voice-call-stop')
  check('encerrar devolve a barra normal', await vanishes('voice-call-island', SPEECH_TIMEOUT_MS))
  await checkChannelScope()

  await checkStopFlushes()

  await reopen()
  check('uma terceira chamada começa', await startCall())
  await openConversation()
  check('sair do protótipo encerra a chamada', await vanishes('voice-call-island', SPEECH_TIMEOUT_MS))

  await checkQuestionCard(await checkPanelPlacement(docId))
  await checkTypedReply()

  await reopen()
  await evaluate(`document.documentElement.style.colorScheme = 'dark'`)
  await startCall()
  await dismissCornerOverlays(evaluate)
  await sleep(SETTLE_MS)
  await screenshot('chamada-escuro')
  await evaluate(`document.documentElement.style.colorScheme = 'light'`)
  await sleep(SETTLE_MS)
  await screenshot('chamada-claro')
  await viewport(720, 800)
  await sleep(SETTLE_MS)
  await screenshot('chamada-estreita')
  await press('voice-call-stop')
  info('pedidos de chamada recebidos', agentCalls().length)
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
  // O agente ainda pode estar com a pasta como diretório atual; a sobra em tmp não pode derrubar o relatório.
  try {
    if (folder) rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 })
  } catch (error) {
    info('pasta temporária não removida', String(error))
  }
}
process.exit(run.report())
