import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const CDP_PORT = process.env.FILA_CDP_PORT ?? '9263'
const APP_URL_PREFIX = process.env.FILA_APP_URL ?? 'http://localhost:1461'
const OUT_DIR = 'e2e/evidencias-fila-pedidos'
const RUNS_DIR = join(OUT_DIR, 'runs')
const FAKE_DIR = join(OUT_DIR, 'fake')
const RESULT_PATH = 'e2e/RESULTADO-fila-pedidos.md'
const SCENARIO = process.argv[2]
const SCENARIOS = ['ordem', 'remover', 'editar', 'corrida', 'erro', 'autoscroll']
const POLL_MS = 100
const SETTLE_MS = 300
const RENDER_MS = 200
const STEP_TIMEOUT_MS = 90000
const QUIET_MS = 2500
const HOLD_MS = 5000
// O roteiro de edição abre o popup e edita com o primeiro pedido ainda em voo: precisa de mais folga que os demais.
const EDIT_HOLD_MS = 15000
const AT_END_TOLERANCE_PX = 4
const LONG_PHRASE = 'linha longa de pedido '
const LONG_REPEATS = 12
const CTRL_MODIFIER = 2
const FAILED_TEXT = 'falha simulada'
const FIXTURE_PROJECT_NAME = 'Projeto de teste fila'
const FIXTURE_SYMBOL = 'folder'
const FIXTURE_FOLDER = join(tmpdir(), 'vokia-fila-pedidos-projeto')

const INPUT_EL = `document.querySelector('form input[role="combobox"]')`
const STORE_JS = STORE('team')
// Desde 7eb4346 o agente fica em 'sending' até a primeira saída do CLI e só então vai a 'thinking'; "em voo" cobre os dois.
const IN_FLIGHT_STATES = ['sending', 'thinking']
const RAIL_JS = (label) => `[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === '${label}')`
const BADGE_JS = `[...document.querySelectorAll('form button')].find((button) => /^Na fila, \d+ pedidos?$/.test(button.getAttribute('aria-label') ?? ''))`
const POPUP_JS = `document.querySelector('ol[aria-label="Pedidos na fila"]')`
const CHAT_ENTRIES_JS = `[...document.querySelectorAll('section div.opacity-60')].filter((entry) => entry.textContent.includes('Na fila'))`
const BUTTON_IN_JS = (parentJs, label) => `[...(${parentJs}).querySelectorAll('button')].find((button) => button.textContent.trim() === '${label}')`
const POPUP_ITEM_JS = (index) => `${POPUP_JS}.children[${index}]`
const CHAT_ENTRY_JS = (index) => `(${CHAT_ENTRIES_JS})[${index}]`

const KEY_MAP = {
  Enter: { code: 'Enter', vk: 13, text: '\r' },
  Escape: { code: 'Escape', vk: 27 },
  Backspace: { code: 'Backspace', vk: 8, commands: ['deleteBackward'] },
}

// O orquestrador recusa pedidos quando o projeto selecionado não tem pasta (Etapa 8): o roteiro seleciona um projeto com pasta.
async function ensureProjectWithFolder() {
  mkdirSync(FIXTURE_FOLDER, { recursive: true })
  const listed = (await cdp.invoke('list_projects')).ok
  let project = listed.find((item) => item.name === FIXTURE_PROJECT_NAME)
  if (project === undefined) {
    const created = await cdp.invoke('create_project', { input: { name: FIXTURE_PROJECT_NAME, symbol: FIXTURE_SYMBOL, description: '', origin: { kind: 'folder', path: FIXTURE_FOLDER } } })
    if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
    project = created.ok
  }
  const selected = await cdp.invoke('select_project', { id: project.id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
}

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, send, clickElement } = cdp
const invokes = []
const checks = []

const check = (name, passed, detail = '') => checks.push({ name, passed: Boolean(passed), detail })
const sameJson = (left, right) => JSON.stringify(left) === JSON.stringify(right)
const sendRequests = () => invokes.filter((call) => call.cmd === 'send_request')
const ipcTexts = () => sendRequests().map((call) => ({ text: call.args.text, to: call.args.to }))
const replyTo = (text) => `Entendi: ${text}`

const SNAPSHOT_JS = `(() => {
  const team = ${STORE_JS}
  const badge = ${BADGE_JS}
  const popup = ${POPUP_JS}
  const chatEntries = ${CHAT_ENTRIES_JS}
  const buttons = (parent) => [...parent.querySelectorAll('button')]
  return {
    states: { ...team.states },
    queue: team.queue.map((request) => ({ id: request.id, text: request.text, to: request.to, editing: request.editing })),
    feed: team.feed.map((entry) => entry.type === 'message' ? { type: 'message', from: entry.from, to: entry.to, text: entry.text } : { type: entry.type, text: entry.message }),
    badge: badge ? badge.getAttribute('aria-label') : null,
    popup: popup ? [...popup.children].map((item) => ({
      who: item.querySelector('span')?.textContent.trim() ?? null,
      text: item.querySelector('p')?.textContent.trim() ?? null,
      editorValue: item.querySelector('textarea')?.value ?? null,
      saveDisabled: buttons(item).find((button) => button.textContent.trim() === 'Salvar')?.disabled ?? null,
      upDisabled: buttons(item).find((button) => button.textContent.trim() === 'Subir')?.disabled ?? null,
      downDisabled: buttons(item).find((button) => button.textContent.trim() === 'Descer')?.disabled ?? null,
    })) : null,
    chat: chatEntries.map((entry) => ({
      text: entry.querySelector('p.rounded-card')?.textContent.trim() ?? null,
      editorValue: entry.querySelector('textarea')?.value ?? null,
      actions: buttons(entry).map((button) => button.textContent.trim()),
      tag: [...entry.querySelectorAll('span')].some((span) => span.textContent.trim() === 'Na fila'),
    })),
    userBubbles: [...document.querySelectorAll('section div.justify-end:not(.opacity-60) p')].map((paragraph) => paragraph.textContent.trim()),
  }
})()`

const snapshot = () => evaluate(SNAPSHOT_JS)
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const texts = (snap) => snap.queue.map((request) => request.text)

async function waitFor(predicate, description, timeoutMs = STEP_TIMEOUT_MS) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    const snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function settled() {
  await sleep(RENDER_MS)
  return snapshot()
}

async function waitForIdle(description) {
  let quietSince = Date.now()
  let lastLength = -1
  return waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return allIdle(snap) && snap.queue.length === 0 && Date.now() - quietSince >= QUIET_MS
  }, description)
}

async function sendKey({ key, code, vk, modifiers = 0, text, commands }) {
  const common = { key, code, windowsVirtualKeyCode: vk, modifiers }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text, commands })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

const press = (key) => sendKey({ key, ...KEY_MAP[key] })
const type = (text) => send('Input.insertText', { text })
const selectAll = () => sendKey({ key: 'a', code: 'KeyA', vk: 65, modifiers: CTRL_MODIFIER, commands: ['selectAll'] })

async function replaceFocusedText(text) {
  await selectAll()
  if (text === '') await press('Backspace')
  else await type(text)
  await sleep(RENDER_MS)
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

function resetFake(config = {}) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

async function goPage(label) {
  await clickElement(RAIL_JS(label))
  await sleep(SETTLE_MS)
}

// Com a barra recolhida o campo nem está montado: o mouse entra pela pílula e só então ele aparece.
async function wakeBar() {
  const point = await evaluate(`(() => { const box = document.querySelector('form').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
}

async function sendText(text) {
  await wakeBar()
  await waitFor(async () => (await evaluate(`Boolean(${INPUT_EL}) && ${INPUT_EL}.disabled`)) === false, 'campo habilitado')
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus()`)
  if ((await evaluate(`${INPUT_EL}.value`)) !== '') {
    await replaceFocusedText('')
  }
  await type(text)
  await sleep(SETTLE_MS)
  await press('Enter')
  await sleep(RENDER_MS)
}

async function startHeld(firstText) {
  await sendText(firstText)
  await waitFor((s) => IN_FLIGHT_STATES.includes(s.states.ember) || IN_FLIGHT_STATES.includes(s.states.vexa), 'primeiro pedido em voo')
}

const openPopup = async () => {
  if ((await snapshot()).popup !== null) return snapshot()
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 3, y: 3 })
  await wakeBar()
  await sleep(SETTLE_MS)
  await clickElement(BADGE_JS)
  return waitFor((s) => s.popup !== null, 'popup aberto')
}

async function waitSent(count, description) {
  const deadline = Date.now() + STEP_TIMEOUT_MS
  while (sendRequests().length < count) {
    if (Date.now() > deadline) throw new Error(`tempo esgotado: ${description}`)
    await sleep(POLL_MS)
  }
}

async function ordem() {
  resetFake({ delayMs: HOLD_MS })
  await goPage('Conversas')
  let snap = await snapshot()
  const bubblesBefore = snap.userBubbles
  check('[1] sem fila, o indicador não aparece', snap.badge === null && snap.popup === null && snap.chat.length === 0, { badge: snap.badge })
  await startHeld('@ember pedido-alfa')
  await sendText('@vexa pedido-beta')
  await sendText('pedido-gama')
  await sendText('@vexa pedido-delta')
  snap = await waitFor((s) => s.queue.length === 3, 'três pedidos na fila')
  check('[1] fila guarda 3 e só o primeiro foi ao backend', sendRequests().length === 1 && sameJson(texts(snap), ['@vexa pedido-beta', 'pedido-gama', '@vexa pedido-delta']), { ipc: sendRequests().length, queue: texts(snap) })

  await evaluate('document.activeElement && document.activeElement.blur()')
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 3, y: 3 })
  await sleep(SETTLE_MS)
  snap = await snapshot()
  const visible = await evaluate(`(() => {
    const badge = ${BADGE_JS}
    const box = badge.getBoundingClientRect()
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
    return { width: box.width, height: box.height, hit: hit === badge || badge.contains(hit) }
  })()`)
  check('[1] barra compacta (sem hover nem foco) mostra "Na fila, 3 pedidos" visível e clicável', snap.badge === 'Na fila, 3 pedidos' && visible.width > 0 && visible.height > 0 && visible.hit, { badge: snap.badge, visible })
  await screenshot('ordem-01-compacta')

  snap = await openPopup()
  check('[2] clique abre o popup com um item por pedido, na ordem de envio', sameJson(snap.popup.map((item) => [item.who, item.text]), [['Vexa', '@vexa pedido-beta'], ['Ember', 'pedido-gama'], ['Vexa', '@vexa pedido-delta']]), snap.popup)
  const popupAbove = await evaluate(`${POPUP_JS}.getBoundingClientRect().bottom <= ${BADGE_JS}.getBoundingClientRect().top + 1`)
  check('[2] popup fica acima do indicador', popupAbove === true, popupAbove)
  check('[3] Subir do primeiro e Descer do último desabilitados', snap.popup[0].upDisabled === true && snap.popup[2].downDisabled === true && snap.popup[1].upDisabled === false && snap.popup[1].downDisabled === false, snap.popup.map((item) => [item.upDisabled, item.downDisabled]))
  await screenshot('ordem-02-popup')
  await press('Escape')
  snap = await settled()
  check('[2] Esc fecha o popup e a fila continua', snap.popup === null && snap.queue.length === 3, { popup: snap.popup })
  await openPopup()
  await clickElement(BADGE_JS)
  snap = await settled()
  check('[2] novo clique no indicador fecha o popup', snap.popup === null, snap.popup)

  await openPopup()
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(0), 'Descer'))
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(2), 'Subir'))
  snap = await settled()
  const expected = ['pedido-gama', '@vexa pedido-delta', '@vexa pedido-beta']
  check('[3] Descer no 1º e Subir no último reordenam a fila do store', sameJson(texts(snap), expected), texts(snap))
  check('[8] popup e chat mostram a mesma ordem do store', sameJson(snap.popup.map((item) => item.text), expected) && sameJson(snap.chat.map((entry) => entry.text), expected), { popup: snap.popup.map((item) => item.text), chat: snap.chat.map((entry) => entry.text) })
  check('[7] cada item na conversa tem selo "Na fila", Editar e Remover (sem Subir/Descer)', snap.chat.length === 3 && snap.chat.every((entry) => entry.tag && sameJson(entry.actions, ['Editar', 'Remover'])), snap.chat.map((entry) => entry.actions))
  await screenshot('ordem-03-reordenado')

  const end = await waitForIdle('fila até o fim')
  check('[3] o backend recebe na nova ordem, um por vez', sameJson(ipcTexts(), [
    { text: '@ember pedido-alfa', to: 'ember' },
    { text: 'pedido-gama', to: 'ember' },
    { text: '@vexa pedido-delta', to: 'vexa' },
    { text: '@vexa pedido-beta', to: 'vexa' },
  ]), ipcTexts())
  check('[7][falha] enviados somem do chat cinza e a mensagem real aparece uma vez', end.chat.length === 0 && end.badge === null && ['pedido-gama', '@vexa pedido-delta'].every((text) => end.userBubbles.filter((bubble) => bubble === text).length - bubblesBefore.filter((bubble) => bubble === text).length === 1), { chat: end.chat.length, bubbles: end.userBubbles })
}

async function remover() {
  resetFake({ delayMs: HOLD_MS })
  await goPage('Conversas')
  await startHeld('@ember base')
  await sendText('rem-b')
  await sendText('rem-c')
  await sendText('rem-d')
  await waitFor((s) => s.queue.length === 3, 'três na fila')
  let snap = await openPopup()
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(0), 'Remover'))
  snap = await settled()
  check('[4] Remover no popup tira o item da fila, do popup e do chat', sameJson(texts(snap), ['rem-c', 'rem-d']) && sameJson(snap.popup.map((item) => item.text), ['rem-c', 'rem-d']) && sameJson(snap.chat.map((entry) => entry.text), ['rem-c', 'rem-d']), { queue: texts(snap), popup: snap.popup, chat: snap.chat })
  await clickElement(BUTTON_IN_JS(CHAT_ENTRY_JS(0), 'Remover'))
  snap = await settled()
  check('[4] Remover no chat tira o item da fila e do chat', sameJson(texts(snap), ['rem-d']) && sameJson(snap.chat.map((entry) => entry.text), ['rem-d']), { queue: texts(snap), chat: snap.chat })
  snap = await openPopup()
  check('[8] popup reaberto mostra o mesmo estado do chat', sameJson(snap.popup.map((item) => item.text), ['rem-d']), snap.popup)
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(0), 'Remover'))
  snap = await settled()
  check('[falha] fila vazia: popup fecha sozinho e o indicador some', snap.popup === null && snap.badge === null && snap.queue.length === 0, { popup: snap.popup, badge: snap.badge })
  await waitForIdle('fim do pedido em voo')
  check('[4] itens removidos nunca chegam ao send_request', sameJson(ipcTexts(), [{ text: '@ember base', to: 'ember' }]), ipcTexts())
}

async function editar() {
  resetFake({ delayMs: EDIT_HOLD_MS })
  await goPage('Conversas')
  await startHeld('@ember base')
  await sendText('@vexa ed-b')
  await sendText('ed-c')
  await waitFor((s) => s.queue.length === 2, 'dois na fila')
  await openPopup()
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(0), 'Editar'))
  let snap = await settled()
  check('[8] editar no popup mostra o editor no popup e na conversa, com o texto atual', snap.queue[0].editing === true && snap.popup[0].editorValue === '@vexa ed-b' && snap.chat[0].editorValue === '@vexa ed-b', { queue: snap.queue[0], popup: snap.popup[0].editorValue, chat: snap.chat[0].editorValue })
  check('[falha] só um item em edição por vez', snap.queue.filter((request) => request.editing).length === 1, snap.queue)

  await replaceFocusedText('')
  snap = await snapshot()
  check('[5] texto vazio: Salvar desabilitado', snap.popup[0].saveDisabled === true, snap.popup[0])
  await press('Enter')
  snap = await settled()
  check('[5] Enter com texto vazio não salva e o item continua em edição', snap.queue[0].editing === true && snap.queue[0].text === '@vexa ed-b', snap.queue[0])
  await replaceFocusedText('ed-b editado')

  // Desde c72718a a fila não trava em pedido em edição: o item em edição é pulado e o seguinte é enviado (useTeam.ts, drain: findIndex(isDispatchable)).
  await waitFor((s) => allIdle(s) && sendRequests().length === 2, 'pedido seguinte enviado com a frente em edição', STEP_TIMEOUT_MS)
  await sleep(QUIET_MS)
  snap = await snapshot()
  check('[6] com a frente em edição, o seguinte (ed-c) é enviado e o item em edição fica na fila', sameJson(ipcTexts()[1], { text: 'ed-c', to: 'ember' }) && snap.queue.length === 1 && snap.queue[0].editing === true, { ipc: ipcTexts(), queue: texts(snap) })

  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(0), 'Salvar'))
  await waitSent(3, 'envio do item salvo')
  check('[5] Salvar troca o texto enviado e preserva o destinatário', sameJson(ipcTexts()[2], { text: 'ed-b editado', to: 'vexa' }), ipcTexts()[2])
  snap = await waitFor((s) => s.queue.length === 0, 'fila vazia depois de Salvar')
  check('[6] ao salvar, o item sai da fila e do chat cinza', snap.chat.every((entry) => entry.text !== 'ed-b editado'), snap.chat.map((entry) => entry.text))
  const end = await waitForIdle('fim')
  check('[falha] nenhum texto alterado vazou: só os três envios esperados', ipcTexts().length === 3 && end.queue.length === 0, ipcTexts())
}

async function corrida() {
  resetFake({ delayMs: HOLD_MS })
  await goPage('Conversas')
  await startHeld('@ember base')
  for (const text of ['cor-b', 'cor-c', 'cor-d']) await sendText(text)
  let snap = await waitFor((s) => s.queue.length === 3, 'três na fila')
  const ids = Object.fromEntries(snap.queue.map((request) => [request.text, request.id]))
  const outcome = await evaluate(`(() => {
    const team = ${STORE_JS}
    return {
      startEdit: team.startEdit(${ids['cor-b']}),
      saveEdit: team.saveEdit(${ids['cor-b']}, 'cor-b2'),
      removeQueued: team.removeQueued(${ids['cor-c']}) ?? 'ok',
      moveQueued: team.moveQueued(${ids['cor-d']}, 'up') ?? 'ok',
      staleStart: team.startEdit(${ids['cor-c']}),
      staleSave: team.saveEdit(${ids['cor-c']}, 'fantasma'),
    }
  })()`)
  snap = await snapshot()
  check('[falha] id é a chave: após remover cor-c, startEdit/saveEdit dele devolvem false', outcome.staleStart === false && outcome.staleSave === false, outcome)
  check('[falha] saveEdit + removeQueued + moveQueued no mesmo tick deixam a fila íntegra e sem edição pendente', sameJson(texts(snap), ['cor-d', 'cor-b2']) && snap.queue.every((request) => !request.editing), texts(snap))
  await waitSent(2, 'cor-d enviado')
  const sentB = await evaluate(`(() => ${STORE_JS}.startEdit(${ids['cor-d']}))()`)
  const sentBSave = await evaluate(`(() => ${STORE_JS}.saveEdit(${ids['cor-d']}, 'tarde-demais'))()`)
  check('[falha] editar/salvar um item que já saiu para o backend devolve false', sentB === false && sentBSave === false, { sentB, sentBSave })
  await waitForIdle('fila até o fim')
  check('[falha] sem dreno duplicado: cada texto sai uma vez, na ordem, e o texto antigo ou removido nunca sai', sameJson(ipcTexts(), [
    { text: '@ember base', to: 'ember' },
    { text: 'cor-d', to: 'ember' },
    { text: 'cor-b2', to: 'ember' },
  ]), ipcTexts())
}

async function erro() {
  resetFake({ delayMs: HOLD_MS, fail: { match: 'quebra', text: FAILED_TEXT } })
  await goPage('Conversas')
  await startHeld('@ember base')
  await sendText('quebra')
  await sendText('depois')
  await waitFor((s) => s.queue.length === 2, 'dois na fila')
  await openPopup()
  await clickElement(BUTTON_IN_JS(POPUP_ITEM_JS(1), 'Editar'))
  let snap = await settled()
  check('[6] item editado fora da frente não bloqueia quem está na frente', snap.queue[0].editing === false && snap.queue[1].editing === true, snap.queue)
  await waitSent(2, 'quebra enviado com "depois" em edição')
  check('[falha] "quebra" saiu com o item seguinte em edição', ipcTexts()[1].text === 'quebra', ipcTexts())
  snap = await waitFor((s) => s.feed.some((entry) => entry.type === 'error' && entry.text.includes(FAILED_TEXT)) && allIdle(s), 'erro de quebra no feed')
  await sleep(QUIET_MS)
  snap = await snapshot()
  check('[6] "depois" agora na frente e em edição: fila pausada, nada enviado', sendRequests().length === 2 && snap.queue.length === 1 && snap.queue[0].editing === true, { ipc: sendRequests().length, queue: snap.queue })
  await press('Escape')
  await waitSent(3, 'depois enviado após Manter')
  check('[falha] erro de send_request não trava a fila e Manter retoma o envio', sameJson(ipcTexts().map((call) => call.text), ['@ember base', 'quebra', 'depois']), ipcTexts())
  await waitForIdle('fim')
}

async function autoscroll() {
  resetFake({ delayMs: HOLD_MS })
  await goPage('Conversas')
  await startHeld('@ember base')
  const long = LONG_PHRASE.repeat(LONG_REPEATS).trim()
  const atEnd = `(() => { const s = document.querySelector('section.overflow-y-auto'); return { overflow: s.scrollHeight > s.clientHeight, gap: s.scrollHeight - s.scrollTop - s.clientHeight } })()`
  // O histórico persiste entre rodadas: a conversa pode abrir fora do fim, e o autoscroll só acompanha quem já está no fim.
  await evaluate(`(() => { const s = document.querySelector('section.overflow-y-auto'); s.scrollTop = s.scrollHeight })()`)
  await sleep(SETTLE_MS)
  const start = await evaluate(atEnd)
  check('[premissa] conversa posicionada no fim antes de enfileirar', start.gap <= AT_END_TOLERANCE_PX, start)
  const gaps = []
  for (let index = 1; index <= 5; index += 1) {
    await sendText(`${index} ${long}`)
    await waitFor((s) => s.queue.length === index, `fila com ${index}`)
    await sleep(RENDER_MS)
    gaps.push(await evaluate(atEnd))
  }
  const last = gaps[gaps.length - 1]
  check('[falha] autoscroll acompanha itens novos da fila', last.overflow === true && gaps.every((entry) => !entry.overflow || entry.gap <= AT_END_TOLERANCE_PX), gaps)
  await screenshot('autoscroll-01')
  await waitForIdle('fila até o fim')
}

const runners = { ordem, remover, editar, corrida, erro, autoscroll }

function renderResult(runs) {
  const lines = [
    '# Resultado · Etapa 1 · Fila de pedidos do compositor',
    '',
    'Gerado por `e2e/fila-pedidos.cdp.mjs` (roteiro `e2e/fila-pedidos-rodar.sh`) a partir de `e2e/evidencias-fila-pedidos/runs/*.json`. App Tauri real (`tauri dev`, Vite 1461, CDP 9263) com o CLI falso; o primeiro pedido é segurado pelo atraso do CLI falso para manter o drain ocupado. Números entre colchetes = critérios da nota; `[falha]` = formas de falha.',
    '',
    '| Cenário | Início (UTC) | Checks | Resultado |',
    '|---|---|---|---|',
  ]
  for (const run of runs) {
    const passed = run.checks.filter((item) => item.passed).length
    lines.push(`| ${run.scenario} | ${run.startedAt} | ${passed} de ${run.checks.length} | ${passed === run.checks.length ? 'PASSOU' : 'FALHOU'} |`)
  }
  for (const run of runs) {
    lines.push('', `### ${run.scenario}`, '')
    for (const item of run.checks) {
      lines.push(`- ${item.passed ? 'PASSOU' : 'FALHOU'} · ${item.name} · ${JSON.stringify(item.detail).slice(0, 220)}`)
    }
  }
  return `${lines.join('\n')}\n`
}

function loadRuns() {
  return readdirSync(RUNS_DIR)
    .filter((file) => file.endsWith('.json'))
    .map((file) => JSON.parse(readFileSync(join(RUNS_DIR, file), 'utf8')))
    .sort((a, b) => SCENARIOS.indexOf(a.scenario) - SCENARIOS.indexOf(b.scenario))
}

async function main() {
  if (!SCENARIOS.includes(SCENARIO)) {
    throw new Error(`cenário inválido: ${SCENARIO} (use ${SCENARIOS.join(', ')})`)
  }
  mkdirSync(RUNS_DIR, { recursive: true })
  await cdp.connect()
  cdp.on('Fetch.requestPaused', ({ requestId, request }) => {
    if (request.postData) {
      invokes.push({ cmd: new URL(request.url).pathname.slice(1), args: JSON.parse(request.postData) })
    }
    void send('Fetch.continueRequest', { requestId })
  })
  await send('Fetch.enable', { patterns: [{ urlPattern: '*ipc.localhost*', requestStage: 'Request' }] })
  const startedAt = new Date().toISOString()
  try {
    await cdp.waitForAppMount()
    await waitFor(async () => (await evaluate(`Boolean(${RAIL_JS('Projetos')})`)) === true, 'trilho montado')
    await ensureProjectWithFolder()
    await waitForIdle('app ocioso antes do cenário')
    invokes.length = 0
    await runners[SCENARIO]()
  } catch (error) {
    check('execução concluída sem erro de roteiro', false, String(error.message))
  } finally {
    cdp.close()
  }
  writeFileSync(join(RUNS_DIR, `${SCENARIO}.json`), JSON.stringify({ scenario: SCENARIO, startedAt, checks, ipc: ipcTexts() }, null, 2))
  writeFileSync(RESULT_PATH, renderResult(loadRuns()))
  for (const item of checks) {
    console.log(`${item.passed ? 'PASSOU' : 'FALHOU'} | ${SCENARIO} | ${item.name} | ${JSON.stringify(item.detail)}`)
  }
  const failed = checks.filter((item) => !item.passed).length
  console.log(`RESUMO | ${SCENARIO} | ${checks.length - failed} de ${checks.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
