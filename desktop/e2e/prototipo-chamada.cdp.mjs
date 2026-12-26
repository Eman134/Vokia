// E2E da chamada de voz no protótipo. Uso (via prototipo-chamada-rodar.sh): node e2e/prototipo-chamada.cdp.mjs
// App Tauri real: o WebView recebe um WAV como microfone, o whisper.cpp local transcreve e o agente (CLI falsa) recebe
// os pedidos. Cobre Whisper ausente, modos, envio um de cada vez, escopo de canal, encerrar e sair do protótipo.
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { agentMessages, installWhisper } from './chamada-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const LOAD_TIMEOUT_MS = 15000
const SPEECH_TIMEOUT_MS = 90000
const AGENT_DELAY_MS = 9000
const SETTLE_MS = 800
const TITLE = 'Fluxo de login'
const AGENT = 'argo'
const SECOND_AGENT = 'lumen'
const CALL_PREFIX = 'vokia:voice-call'
const HIDDEN_NOTE = 'erros fonéticos'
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

const agentCalls = () => agentMessages().filter((message) => message.includes(CALL_PREFIX))

// Roteiro do agente a partir da próxima chamada; o que já aconteceu fica como nulo.
function scriptNextReplies(replies) {
  const script = [...agentMessages().map(() => null), ...replies]
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify({ delayMs: AGENT_DELAY_MS, script }))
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
  check('o modo da chamada anterior foi lembrado', await waitUntil(() => evaluate(`${TESTID('voice-call-mode')}.innerText.includes('Direto')`), LOAD_TIMEOUT_MS))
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
  check('o pedido da chamada aparece na thread do protótipo', await appears('voice-call-details-toggle'), { threadId })
  check('a conversa mostra só a fala, sem instruções nem marcador', !(await pageText()).includes(HIDDEN_NOTE) && !(await pageText()).includes(CALL_PREFIX))
  check('a chamada é anunciada antes da primeira fala', await exists('voice-call-divider'))
  await press('voice-call-details-toggle')
  await sleep(SETTLE_MS)
  check('o microfone abre o que foi enviado com a fala', (await exists('voice-call-details')) && (await pageText()).includes(HIDDEN_NOTE))
  await evaluate(`${TESTID('voice-call-details')}.scrollIntoView({ block: 'center' })`)
  await sleep(SETTLE_MS)
  await screenshot('instrucoes-abertas')
  await press('voice-call-details-toggle')
  check('a chamada encerrada deixa um recap na thread', await waitUntil(() => evaluate(`document.querySelectorAll('[data-testid=call-recap]').length === 1`), LOAD_TIMEOUT_MS), await evaluate(`document.querySelectorAll('[data-testid=call-recap]').length`))
  check('o recap lista os pedidos da chamada', await evaluate(`[...document.querySelectorAll('[data-testid=call-recap]')].every((card) => card.querySelectorAll('[data-testid=call-recap-request]').length > 0)`))
  await evaluate(`[...document.querySelectorAll('[data-testid=call-recap]')].at(-1)?.scrollIntoView({ block: 'center' })`)
  await sleep(SETTLE_MS)
  await screenshot('thread-do-prototipo')
  await show('geral')
  check('o pedido e o recap não vazam para o #geral', !(await exists('voice-call-details-toggle')) && !(await exists('call-recap')))
  await screenshot('canal-geral')
  await show(other.id)
  check('o outro canal está aberto', (await pageText()).includes(`#${OTHER_CHANNEL}`) && !(await evaluate(`${STORE_JS('feed')}.screen.channel === 'geral'`)))
  check('o pedido e o recap não vazam para outro canal', !(await exists('voice-call-details-toggle')) && !(await exists('call-recap')))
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
  await checkCanvasFillsArea('no panel', ['editor-layout-collapse', 'panel-new-tab'])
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
  // Depois da resposta vem o pedido original, com o marcador da chamada: só a linha da decisão interessa aqui.
  const answer = (agentMessages()[before] ?? '').split('\n').find((line) => line.includes(`"${QUESTION}"`)) ?? ''
  check('a fala dita depois responde à pergunta', answered && /: .*(bot[aã]o|azul|t[ií]tulo|tamanho|cor)/i.test(answer), answer)
  check('a decisão deixa de estar pendente', (await evaluate(`${STORE_JS('decisions')}.pendingCount`)) === 0)
  const replied = await waitUntil(() => evaluate(`(${TESTID('voice-call-card')}?.innerText ?? '').includes(${JSON.stringify(REPLY)})`), SPEECH_TIMEOUT_MS)
  check('a resposta do agente aparece no cartão', replied)
  await screenshot('chamada-resposta')
  // A segunda fala do áudio cai enquanto o agente trabalha, antes da pergunta: ela espera e sai depois como pedido.
  const resumed = await waitUntil(() => agentMessages().slice(before + 1).some((message) => message.includes(CALL_PREFIX)), SPEECH_TIMEOUT_MS)
  check('o pedido dito antes da pergunta sai depois da resposta', resumed)
}

// Sem escolha salva, a transcrição segue o idioma do Vokia e muda junto com ele.
async function checkLanguageFollowsApp() {
  const audioBase64 = readFileSync(join(FAKE_DIR, '..', 'fala.wav')).toString('base64')
  const transcribe = async (appLanguage) => {
    await mustInvoke('set_setting', { key: 'app_language', value: appLanguage })
    return mustInvoke('transcribe_audio', { audioBase64, hintExt: 'wav' })
  }
  const english = await transcribe('en-US')
  check('com o Vokia em inglês a transcrição usa inglês', english.language === 'en', english)
  const portuguese = await transcribe('pt-BR')
  check('com o Vokia em português a transcrição usa português', portuguese.language === 'pt' && /bot[aã]o|azul/i.test(portuguese.text), portuguese)

}

const whisperStatus = () => mustInvoke('whisper_status', {})
const openVoiceSettings = async () => {
  await evaluate(`${STORE_JS('navigation')}.openSettingsSection('Voz e transcrição')`)
  return appears('settings-call-mode')
}
const closeSettings = async () => {
  await pressEscape()
  await vanishes('settings-modal')
}
const pick = (selector, value) =>
  evaluate(`(() => { const select = document.querySelector(${JSON.stringify(selector)}); select.value = ${JSON.stringify(value)}; select.dispatchEvent(new Event('change', { bubbles: true })) })()`)

async function checkVoiceSettings() {
  check('a tela de voz abre', await openVoiceSettings())
  const language = '[data-testid=settings-spoken-language] select'
  const label = await evaluate(`document.querySelector('${language}').selectedOptions[0].innerText`)
  check('as configurações mostram o idioma do Vokia como padrão', label.includes('Português'), label)
  const models = () => evaluate(`document.querySelectorAll('[data-testid=whisper-models] input[type=radio], [data-testid=whisper-models] .basis-full').length`)
  check('só o modelo baixado aparece de início', (await models()) === 1 && !(await pageText()).includes('Large v3 Turbo'))
  await press('whisper-models-toggle')
  check('ver outros modelos mostra os que faltam baixar', await waitUntil(async () => (await pageText()).includes('Large v3 Turbo'), LOAD_TIMEOUT_MS))
  await screenshot('configuracoes-voz-modelos')
  await press('whisper-models-toggle')

  await press('settings-microphone-test')
  check('o teste transcreve o que foi falado', await waitUntil(() => evaluate(`/bot[aã]o|azul|t[ií]tulo|tamanho/i.test(${TESTID('settings-microphone-transcript')}?.innerText ?? '')`), SPEECH_TIMEOUT_MS))
  await screenshot('configuracoes-voz')
  await press('settings-microphone-test')
  const microphone = '[data-testid=settings-microphone] select'
  const ids = await evaluate(`[...document.querySelector('${microphone}').options].map((option) => option.value)`)
  check('os microfones do computador são listados', ids.length > 1, ids.length)
  await pick(microphone, ids.at(-1))
  check('o microfone escolhido fica salvo', await waitUntil(async () => (await whisperStatus()).microphoneId === ids.at(-1), LOAD_TIMEOUT_MS))
  await pick(language, 'es')
  await evaluate(`${TESTID('settings-call-mode')}.querySelector('[data-segmented-value=direct]').click()`)
  const saved = async () => {
    const status = await whisperStatus()
    return status.language === 'es' && status.callIntent === 'direct' && status.microphoneId === ids.at(-1)
  }
  check('trocar idioma e modo em seguida não perde nenhuma escolha', await waitUntil(saved, LOAD_TIMEOUT_MS), await whisperStatus())
  await pick(language, 'app')
  await evaluate(`${TESTID('settings-call-mode')}.querySelector('[data-segmented-value=balanced]').click()`)
  await waitUntil(async () => (await whisperStatus()).callIntent === 'balanced', LOAD_TIMEOUT_MS)
  await evaluate(`document.documentElement.style.colorScheme = 'light'`)
  await screenshot('configuracoes-voz-claro')
  await evaluate(`document.documentElement.style.colorScheme = 'dark'`)
  await closeSettings()
}

// Aviso, /btw e atualização abertos ao mesmo tempo: cada um no seu espaço, sem cobrir outro nem a barra.
// A ilha de páginas flutua sobre o canvas, que vai até a borda da janela, sem tocar em nada do topo nem da barra.
async function checkCanvasFillsArea(where, topTestIds) {
  const found = await evaluate(`(() => {
    const canvas = ${TESTID('prototype-canvas-view')}.getBoundingClientRect()
    const island = ${TESTID('project-pages-island')}.querySelector('.island-surface').getBoundingClientRect()
    const corner = 22
    const tops = ${JSON.stringify(topTestIds)}.map((id) => document.querySelector('[data-testid="' + id + '"]')?.getBoundingClientRect())
    const strip = document.elementFromPoint(innerWidth - 10, island.bottom + 60)
    const bar = ${TESTID('sub-actions-bar')}.getBoundingClientRect()
    return {
      reachesEdge: Math.abs(canvas.right - innerWidth) <= 1,
      stripIsCanvas: Boolean(strip?.closest('[data-testid=prototype-canvas-view]')),
      clearOfTop: tops.every((box) => box && box.bottom <= island.top - corner),
      clearOfBar: island.bottom + corner <= bar.top || bar.right <= island.left,
    }
  })()`)
  check(`o canvas ocupa toda a área e a ilha não cobre nada ${where}`, Object.values(found).every(Boolean), found)
}

async function checkNoOverlap() {
  const field = `document.querySelector('form input[role=combobox]')`
  await evaluate(`(() => { const field = ${field}; field.focus(); field.value = '/btw quanto é 17 + 25?'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' })
  check('o /btw abre', await appears('btw-window'))
  await evaluate(`${STORE_JS('balloons')}.items.push({ id: 'e2e-limite', kind: 'limit', source: 'uso do plano', sticky: true, title: 'Agentes pausados pelo limite', text: 'Os agentes voltam sozinhos quando a janela renovar.', actions: [{ id: 'esperar', label: 'Esperar' }] })`)
  await evaluate(`Object.assign(${STORE_JS('updater')}, { status: 'available', presentation: 'toast' })`)
  await sleep(SETTLE_MS)
  const overlaps = () => evaluate(`(() => {
    const boxes = [
      ['btw', ${TESTID('btw-window')}],
      ['aviso', [...document.querySelectorAll('[data-testid=action-bar-popups] [role=status]')].find((one) => one.innerText.includes('pausados'))],
      ['controles', ${TESTID('sub-actions-bar')}],
      ['barra', ${TESTID('action-bar-popups')}.parentElement.querySelector(':scope > form')],
    ].map(([name, element]) => [name, element?.getBoundingClientRect()])
    const missing = boxes.filter(([, box]) => !box?.width).map(([name]) => 'ausente: ' + name)
    const hits = boxes.flatMap(([a, x], index) => boxes.slice(index + 1)
      .filter(([, y]) => x && y && x.left < y.right && y.left < x.right && x.top < y.bottom && y.top < x.bottom)
      .map(([b]) => a + ' x ' + b))
    const outside = boxes.filter(([, box]) => box && (box.top < 0 || box.left < 0 || box.right > innerWidth)).map(([name]) => 'fora da tela: ' + name)
    return [...missing, ...hits, ...outside]
  })()`)
  for (const [width, height] of [[1400, 900], [1024, 720]]) {
    await viewport(width, height)
    await sleep(SETTLE_MS)
    check(`as atualizações esperam o que está aberto em ${width}x${height}`, await evaluate(`${TESTID('update-notices')}.offsetHeight === 0`))
    const found = await overlaps()
    check(`avisos, /btw e barra não se cobrem em ${width}x${height}`, found.length === 0, found)
    await screenshot(`sem-sobreposicao-${width}`)
  }
  await viewport(1400, 900)
  await evaluate(`${STORE_JS('balloons')}.dismiss('e2e-limite')`)
  await evaluate(`document.querySelector('[data-testid=btw-window] header button:last-of-type').click()`)
  await vanishes('btw-window')
  await sleep(SETTLE_MS)
  const free = await evaluate(`(() => {
    const notices = ${TESTID('update-notices')}.getBoundingClientRect()
    const bar = ${TESTID('sub-actions-bar')}.getBoundingClientRect()
    return notices.height > 0 && notices.bottom < bar.top
  })()`)
  check('sem nada aberto, as atualizações voltam longe da barra', free)
  await openVoiceSettings()
  check('nenhum aviso cobre as configurações', await evaluate(`(() => { const box = ${TESTID('update-toast-balloon')}.getBoundingClientRect(); return !document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)?.closest('[data-testid=corner-notices]') })()`))
  await screenshot('configuracoes-com-avisos')
  await closeSettings()
  await evaluate(`${STORE_JS('updater')}.status = 'idle'`)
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
  await checkLanguageFollowsApp()
  await checkVoiceSettings()
  // O botão de ditado consulta o Whisper ao ser montado: sair e voltar o faz ver a instalação feita por fora do app.
  await openConversation()
  await sleep(SETTLE_MS)
  await reopen()
  await checkDictation()
  await evaluate(`(() => { const field = document.querySelector('form input[role=combobox]'); field.value = ''; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)

  await checkCanvasFillsArea('na página', ['artifacts-back'])
  await checkNoOverlap()
  rmSync(join(FAKE_DIR, 'fake-log.jsonl'), { force: true })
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
  await evaluate(`${STORE_JS('voiceCall')}.noSignal = true`)
  await sleep(SETTLE_MS)
  const silence = await evaluate(`(() => {
    const notice = ${TESTID('mic-silence-popover')}?.getBoundingClientRect()
    return Boolean(notice?.width) && notice.top >= 0 && notice.bottom <= ${TESTID('sub-actions-bar')}.getBoundingClientRect().top
  })()`)
  check('o aviso de microfone sem som não cobre os controles', silence)
  await screenshot('chamada-sem-som')
  await evaluate(`${STORE_JS('voiceCall')}.noSignal = false`)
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
