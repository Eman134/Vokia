// E2E do estado "enviando" do agente. Uso (via estado-enviando-rodar.sh): node e2e/estado-enviando.cdp.mjs <pre|run|post|report> com ESTADO_ENVIANDO_MODE=fake|real|semcli
// Um gravador dentro da página registra TODA mudança de estado dos agentes (subscribe síncrono na store `team`), sem depender de amostragem.
// fake: CLI falso com atraso (abre a janela do estado "enviando"). real: claude real. semcli: app sem o programa claude no PATH.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE] = process.argv.slice(2)
const PHASE = process.env.ESTADO_ENVIANDO_MODE
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? `e2e/evidencias-estado-enviando-${PHASE}`
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e55'
const POLL_MS = 250
const SAMPLE_MS = 30
const SETTLE_MS = 300
const QUIET_MS = 1500
const REAL_QUIET_MS = 4000
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 60000
const REAL_REQUEST_TIMEOUT_MS = 600000
const STILL_IDLE_WAIT_MS = 2000
const SEMCLI_WAIT_MS = 5000
const FAKE_DELAY_MS = 1500
const PROJECT_SYMBOL = 'folder'
const REPO_ROOT = join(import.meta.dirname, '..', '..')
const DOT_LABEL = { sending: 'enviando', thinking: 'pensando', idle: 'livre' }
const COLOR_DOT_CLASSES = ['bg-ok', 'bg-warn', 'bg-err', 'bg-accent', 'bg-faint']
const WAKE_TIMEOUT_MS = 5000
const INPUT_EL = `document.querySelector('form input[role="combobox"]')`
const CONVERSATIONS_RAIL_EL = `[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === 'Conversas')`
const VEXA_FIRST_MARK = 'vexa-primeiro'
const NOT_JSON_MARK = 'interprete-quebrado'
const FAIL_MARK = 'quebrar'
const VEXA_FIRST_DEFINITION = { nova_tarefa: true, objetivo: 'conversar', participantes: ['Vexa'], alternar: false, variaveis: [], parada: null }

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-estado-enviando-${PHASE}.md`,
  title: `Estado "enviando" do agente (${PHASE})`,
  scriptName: 'estado-enviando.cdp.mjs',
  runCommand: `cd desktop && bash e2e/estado-enviando-rodar.sh ${PHASE}`,
})
const { check, resetDataDir } = kit
const SEQUENCE_FILE = join(OUT_DIR, `sequencias-${PHASE}.jsonl`)

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const quietMs = () => (PHASE === 'real' ? REAL_QUIET_MS : QUIET_MS)
const requestTimeout = () => (PHASE === 'real' ? REAL_REQUEST_TIMEOUT_MS : REQUEST_TIMEOUT_MS)
const snapshot = () => evaluate(`(() => { const team = ${STORE('team')}; return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states } } })()`)
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const answered = (snap, before) => snap.feed.length > before + 1
const failed = (snap, before) => snap.feed.slice(before).some((entry) => entry.type === 'error')

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

const RECORDER_JS = `(() => {
  const team = ${STORE('team')}
  window.__seq = []
  const push = () => window.__seq.push({ ember: team.states.ember ?? 'idle', vexa: team.states.vexa ?? 'idle' })
  team.$subscribe(push, { flush: 'sync' })
  push()
})()`

const resetRecorder = () => evaluate('window.__seq.length = 0; window.__seq.push({ ember: ' + `${STORE('team')}.states.ember ?? 'idle', vexa: ${STORE('team')}.states.vexa ?? 'idle' })`)
const readRecorder = () => evaluate('window.__seq')

// Sequência de um agente sem repetições consecutivas, ex.: ['idle','sending','thinking','idle'].
const sequenceOf = (records, agent) => records.map((record) => record[agent]).filter((state, index, all) => index === 0 || state !== all[index - 1])
const show = (sequence) => sequence.map((state) => DOT_LABEL[state] ?? state).join(' → ')

const SAMPLE_JS = `(() => {
  const team = ${STORE('team')}
  const row = (name) => {
    const button = [...document.querySelectorAll('aside button')].find((item) => item.getAttribute('aria-label') === 'Abrir conversa de ' + name)
    const dot = button?.querySelector('span[class~="size-1.5"]')
    const holder = dot?.parentElement
    return { label: holder?.textContent.trim() ?? null, dot: dot?.className ?? null, animation: dot ? getComputedStyle(dot).animationName : null }
  }
  return { ember: { state: team.states.ember ?? 'idle', ...row('Ember') }, vexa: { state: team.states.vexa ?? 'idle', ...row('Vexa') } }
})()`

function startSampler() {
  const samples = []
  let running = true
  const loop = (async () => {
    while (running) {
      samples.push(await evaluate(SAMPLE_JS))
      await sleep(SAMPLE_MS)
    }
  })()
  return {
    async stop() {
      running = false
      await loop
      return samples
    },
  }
}

const firstSample = (samples, agent, state) => samples.find((sample) => sample[agent].state === state)?.[agent] ?? null

async function pressEnter() {
  const common = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text: '\r' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function waitFor(predicate, description, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  let snap
  while (Date.now() < deadline) {
    snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | ${JSON.stringify(snap).slice(-1200)}`)
}

// Com a barra recolhida o campo nem está montado: o mouse entra pela pílula e só então ele aparece.
async function wakeBar() {
  const point = await evaluate(`(() => { const box = document.querySelector('form').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  const deadline = Date.now() + WAKE_TIMEOUT_MS
  while (!(await evaluate(`Boolean(${INPUT_EL})`)) && Date.now() < deadline) await sleep(POLL_MS)
}

async function submit(text, done) {
  const before = (await snapshot()).feed.length
  await wakeBar()
  await clickElement(INPUT_EL)
  await evaluate(`${INPUT_EL}.focus(); ${INPUT_EL}.select()`)
  await send('Input.insertText', { text })
  await sleep(SETTLE_MS)
  await pressEnter()
  const sent = (snap) => snap.feed.length > before
  try {
    await waitFor(sent, 'entrada no feed', RESEND_AFTER_MS)
  } catch {
    await pressEnter()
    await waitFor(sent, 'entrada no feed (após reenviar Enter)', requestTimeout())
  }
  let lastLength = -1
  let quietSince = Date.now()
  const end = await waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return allIdle(snap) && done(snap, before) && Date.now() - quietSince >= quietMs()
  }, `"${text}" até o fim`, requestTimeout())
  return end.feed.slice(before)
}

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await evaluate(`${STORE('projects')}.load()`)
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

// Executa um pedido pela interface gravando estados e amostrando o DOM; devolve sequências por agente, amostras e feed.
async function observe(scenario, text, done) {
  await resetRecorder()
  const sampler = startSampler()
  let feed
  try {
    feed = await submit(text, done)
  } finally {
    var samples = await sampler.stop()
  }
  const records = await readRecorder()
  const sequences = { ember: sequenceOf(records, 'ember'), vexa: sequenceOf(records, 'vexa') }
  writeFileSync(SEQUENCE_FILE, `${JSON.stringify({ scenario, text, ember: show(sequences.ember), vexa: show(sequences.vexa), errors: errorsOf(feed) })}\n`, { flag: 'a' })
  return { sequences, samples, feed, records }
}

async function stillIdleAfter(scenario) {
  await sleep(STILL_IDLE_WAIT_MS)
  const snap = await snapshot()
  check(`${scenario}: 2 s depois, nenhum agente ficou preso (todos livres)`, allIdle(snap), snap.states)
  const input = await evaluate(`({ disabled: ${INPUT_EL}?.disabled })`)
  check(`${scenario}: campo de pedido habilitado`, input.disabled === false, input)
}

function checkHappyPath(label, agent, { sequences, samples }) {
  const own = sequences[agent]
  const sending = own.indexOf('sending')
  const thinking = own.indexOf('thinking')
  check(`${label}: ${agent} passa por enviando → pensando, direto, a partir de livre (${show(own)})`, own[0] === 'idle' && sending === 1 && thinking === 2, own)
  check(`${label}: "enviando" não reaparece depois de "pensando"`, !own.slice(thinking).includes('sending'), own)
  check(`${label}: ${agent} termina livre`, own.at(-1) === 'idle', own)
  const other = agent === 'ember' ? 'vexa' : 'ember'
  check(`${label}: o outro agente não sai de livre (${show(sequences[other])})`, sequences[other].length === 1 && sequences[other][0] === 'idle', sequences[other])
}

const RUN = {
  async fake() {
    const base = await addProject('Teste', REPO_ROOT)
    await selectProject(base.id)
    await sleep(1000)
    await clickElement(CONVERSATIONS_RAIL_EL)
    await sleep(SETTLE_MS)

    // (a) + (d): sequência e aparência
    resetFake({ delayMs: FAKE_DELAY_MS })
    const happy = await observe('a: @ember oi', '@ember oi', answered)
    checkHappyPath('(a) @ember oi', 'ember', happy)
    const sendingRow = firstSample(happy.samples, 'ember', 'sending')
    check('(d) rótulo "enviando" na lista de agentes durante o estado', sendingRow?.label === 'enviando', sendingRow)
    check('(d) ponto pulsa em cinza: animate-pulse + bg-muted, sem cor nova', sendingRow?.dot != null && sendingRow.dot.includes('animate-pulse') && sendingRow.dot.includes('bg-muted') && COLOR_DOT_CLASSES.every((cls) => !sendingRow.dot.includes(cls)), sendingRow)
    check('(d) animação CSS ativa no ponto', sendingRow !== null && sendingRow.animation !== 'none' && sendingRow.animation !== '', sendingRow)
    const vexa = firstSample(happy.samples, 'ember', 'sending') && happy.samples.find((sample) => sample.ember.state === 'sending')?.vexa
    check('(d) o outro agente segue "livre" durante o envio', vexa?.label === 'livre', vexa)
    const thinkingRow = firstSample(happy.samples, 'ember', 'thinking')
    check('(a) o rótulo vira "pensando" (ponto verde pulsante) e "enviando" some', thinkingRow?.label === 'pensando' && thinkingRow.dot.includes('animate-pulse') && thinkingRow.dot.includes('bg-ok'), thinkingRow)
    const afterThinking = happy.samples.slice(happy.samples.findIndex((sample) => sample.ember.state === 'thinking'))
    check('(a) nenhuma amostra posterior mostra "enviando"', afterThinking.every((sample) => sample.ember.label !== 'enviando'), afterThinking.map((sample) => sample.ember.label))
    await stillIdleAfter('(a)')

    const vexaHappy = await observe('a: @vexa oi', '@vexa oi', answered)
    checkHappyPath('(a) @vexa oi', 'vexa', vexaHappy)

    // (c) interpretador escolhe outro agente para falar primeiro
    resetFake({ delayMs: FAKE_DELAY_MS, interpreter: [{ match: VEXA_FIRST_MARK, reply: VEXA_FIRST_DEFINITION }] })
    const handover = await observe('c: @ember vexa-primeiro', `@ember ${VEXA_FIRST_MARK} oi`, answered)
    check(`(c) destinatário (Ember) vai a enviando e volta a livre sem pensar (${show(handover.sequences.ember)})`, JSON.stringify(handover.sequences.ember) === JSON.stringify(['idle', 'sending', 'idle']), handover.sequences.ember)
    check(`(c) o outro agente (Vexa) entra em pensando (${show(handover.sequences.vexa)})`, handover.sequences.vexa[0] === 'idle' && handover.sequences.vexa[1] === 'thinking' && handover.sequences.vexa.at(-1) === 'idle', handover.sequences.vexa)
    const emberFreedAt = handover.records.findIndex((record, index) => index > 0 && record.ember === 'idle' && handover.records[index - 1].ember === 'sending')
    const vexaThinkingAt = handover.records.findIndex((record) => record.vexa === 'thinking')
    check('(c) a Ember volta a livre antes de o Vexa começar a pensar', emberFreedAt !== -1 && vexaThinkingAt !== -1 && emberFreedAt <= vexaThinkingAt, { emberFreedAt, vexaThinkingAt })
    const emberDuring = handover.samples.filter((sample) => sample.vexa.state === 'thinking').map((sample) => sample.ember.label)
    check('(c) na interface, a Ember aparece "livre" enquanto o Vexa pensa', emberDuring.length > 0 && emberDuring.every((label) => label === 'livre'), [...new Set(emberDuring)])
    await stillIdleAfter('(c)')

    // (b) erros: o agente volta a livre e não fica em enviando
    const goneFolder = mkdtempSync(join(tmpdir(), 'vokia-e2e55-gone-'))
    const gone = await addProject('Pasta apagada', goneFolder)
    rmSync(goneFolder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
    await selectProject(gone.id)
    resetFake({})
    const noFolder = await observe('b: projeto sem pasta', '@ember oi', failed)
    check(`(b) pasta inexistente: erro no feed e Ember volta a livre (${show(noFolder.sequences.ember)})`, errorsOf(noFolder.feed).length === 1 && noFolder.sequences.ember.at(-1) === 'idle' && !noFolder.sequences.ember.includes('thinking'), { errors: errorsOf(noFolder.feed), sequence: noFolder.sequences.ember })
    await stillIdleAfter('(b) pasta inexistente')
    await selectProject(base.id)

    resetFake({ interpreter: [{ match: NOT_JSON_MARK, reply: 'isto não é um JSON' }] })
    const badInterpreter = await observe('b: interpretador com resposta inválida', `@ember ${NOT_JSON_MARK} oi`, (snap, before) => failed(snap, before) || answered(snap, before))
    check(`(b) interpretador inválido: Ember termina livre, sem preso em enviando (${show(badInterpreter.sequences.ember)})`, badInterpreter.sequences.ember.at(-1) === 'idle' && badInterpreter.sequences.ember.includes('sending'), { sequence: badInterpreter.sequences.ember, errors: errorsOf(badInterpreter.feed) })
    await stillIdleAfter('(b) interpretador inválido')

    resetFake({ fail: { match: FAIL_MARK, text: 'erro simulado da CLI' } })
    const cliFails = await observe('b: CLI do agente falha', `@ember ${FAIL_MARK} tudo`, failed)
    check(`(b) CLI do agente falha: erro no feed, Ember passou por enviando → pensando e terminou livre (${show(cliFails.sequences.ember)})`, errorsOf(cliFails.feed).some((message) => message.includes('erro simulado da CLI')) && cliFails.sequences.ember.slice(0, 3).join() === 'idle,sending,thinking' && cliFails.sequences.ember.at(-1) === 'idle', { sequence: cliFails.sequences.ember, errors: errorsOf(cliFails.feed) })
    await stillIdleAfter('(b) CLI falha')

    // Dois pedidos seguidos: o segundo também parte de livre.
    resetFake({})
    const second = await observe('segundo pedido consecutivo', '@ember oi de novo', answered)
    check('segundo pedido: volta a partir de livre → enviando → pensando', second.sequences.ember.slice(0, 3).join() === 'idle,sending,thinking', second.sequences.ember)
  },

  async real() {
    const base = await addProject('Teste', REPO_ROOT)
    await selectProject(base.id)
    await sleep(1000)
    await clickElement(CONVERSATIONS_RAIL_EL)
    await sleep(SETTLE_MS)
    resetFake({})
    for (const agent of ['ember', 'vexa']) {
      const run = await observe(`real: @${agent} oi`, `@${agent} oi`, answered)
      checkHappyPath(`real @${agent} oi`, agent, run)
      const sendingRow = firstSample(run.samples, agent, 'sending')
      check(`real @${agent}: "enviando" apareceu na lista de agentes (interpretador real leva segundos)`, sendingRow?.label === 'enviando' && sendingRow.dot.includes('animate-pulse') && sendingRow.dot.includes('bg-muted'), sendingRow)
      await stillIdleAfter(`real @${agent}`)
    }
  },

  async semcli() {
    const base = await addProject('Teste', REPO_ROOT)
    await selectProject(base.id)
    await resetRecorder()
    const before = (await snapshot()).feed.length
    const sent = await invoke('send_request', { text: '@ember oi', to: 'ember', projectId: base.id })
    await sleep(SEMCLI_WAIT_MS)
    const snap = await snapshot()
    const records = await readRecorder()
    const sequence = sequenceOf(records, 'ember')
    const ui = await evaluate(`({ offlineBar: document.body.innerText.includes('Sem conexão'), input: ${INPUT_EL} === null ? 'ausente' : ${INPUT_EL}.disabled ? 'desabilitado' : 'habilitado' })`)
    writeFileSync(SEQUENCE_FILE, `${JSON.stringify({ scenario: 'b: CLI indisponível', ember: show(sequence), sent, feed: snap.feed, ui })}
`, { flag: 'a' })
    check(`(b) CLI indisponível: nenhum agente fica preso (${show(sequence)}; feed ${snap.feed.length} entradas; UI ${JSON.stringify(ui)})`, allIdle(snap) && sequence.at(-1) === 'idle', { sequence, states: snap.states })
    check('(b) CLI indisponível: send_request não derruba o app (invoke respondeu)', sent.err === undefined || typeof sent.err === 'string', sent)
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await evaluate(RECORDER_JS)
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') {
  resetDataDir()
  rmSync(SEQUENCE_FILE, { force: true })
} else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
