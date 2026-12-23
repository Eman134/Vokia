// E2E das formas de falha da nota "Plano - Estado de envio do agente" (itens 3 a 10 e critério 3) que o estado-enviando.cdp.mjs não cobre.
// Uso (via estado-enviando-falhas-rodar.sh): node e2e/estado-enviando-falhas.cdp.mjs <pre|run|post|report> com ESTADO_FALHAS_MODE=fake|interpfalha
// Gravador na página: toda mudança de `states` (global) e de `activity` (por projeto:agente) da store `team`, via subscribe síncrono.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE] = process.argv.slice(2)
const PHASE = process.env.ESTADO_FALHAS_MODE
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? `e2e/evidencias-estado-enviando-falhas-${PHASE}`
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e56'
const POLL_MS = 250
const SAMPLE_MS = 30
const SETTLE_MS = 300
const QUIET_MS = 1500
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 90000
const STILL_IDLE_WAIT_MS = 2000
const IDLE_WATCH_MS = 3000
const SLOW_DELAY_MS = 3000
const TURN_DELAY_MS = 500
const PROJECT_SYMBOL = 'folder'
const REPO_ROOT = join(import.meta.dirname, '..', '..')
const LABEL = { sending: 'enviando', thinking: 'pensando', waiting: 'esperando', idle: 'livre' }
const COLOR_CLASS = { sending: 'bg-muted', thinking: 'bg-ok', waiting: 'bg-warn', idle: 'bg-faint' }
const INPUT_EL = `document.querySelector('form input[role="combobox"]')`
const RAIL_EL = `[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === 'Conversas')`
const DECISION_TITLE = 'Aprovar o plano'
const DECISION_REPLY = `Preciso de você.\n#decisao aprovacao|${DECISION_TITLE}|detalhe|`
const DELEGATION_SCRIPT = ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.']
const COUNT_REQUEST = '@ember conte até 4 alternadamente com o vexa'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-estado-enviando-falhas-${PHASE}.md`,
  title: `Estado "enviando": formas de falha da nota (${PHASE})`,
  scriptName: 'estado-enviando-falhas.cdp.mjs',
  runCommand: `cd desktop && bash e2e/estado-enviando-falhas-rodar.sh ${PHASE}`,
})
const { check, resetDataDir } = kit
const SEQUENCE_FILE = join(OUT_DIR, `sequencias-${PHASE}.jsonl`)

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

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
  const push = () => window.__seq.push({ ember: team.stateOf('ember'), vexa: team.stateOf('vexa'), activity: { ...team.activity } })
  team.$subscribe(push, { flush: 'sync' })
  push()
})()`
const resetRecorder = () => evaluate(`window.__seq.length = 0; window.__seq.push({ ember: ${STORE('team')}.stateOf('ember'), vexa: ${STORE('team')}.stateOf('vexa'), activity: { ...${STORE('team')}.activity } })`)
const readRecorder = () => evaluate('window.__seq')

const squeeze = (values) => values.filter((value, index) => index === 0 || value !== values[index - 1])
const sequenceOf = (records, agent) => squeeze(records.map((record) => record[agent]))
const activitySequenceOf = (records, key) => squeeze(records.map((record) => record.activity[key] ?? 'idle'))
const show = (sequence) => sequence.map((state) => LABEL[state] ?? state).join(' → ')
const count = (sequence, state) => sequence.filter((item) => item === state).length

const SAMPLE_JS = `(() => {
  const team = ${STORE('team')}
  const row = (name) => {
    const button = [...document.querySelectorAll('aside button')].find((item) => item.getAttribute('aria-label') === 'Abrir conversa de ' + name)
    const holder = button?.querySelector('span.mt-1')
    const dot = holder?.querySelector('span')
    return { label: holder?.textContent.trim() ?? null, dot: dot?.className ?? null }
  }
  return { ember: { state: team.states.ember, ...row('Ember') }, vexa: { state: team.states.vexa, ...row('Vexa') }, active: team.activeAgents.map((agent) => agent.id), sendingText: (document.body.innerText.match(/enviando/g) ?? []).length }
})()`

const seenRows = new Map()
function startSampler() {
  const samples = []
  let running = true
  const loop = (async () => {
    while (running) {
      const sample = await evaluate(SAMPLE_JS)
      samples.push(sample)
      for (const agent of ['ember', 'vexa']) {
        const row = sample[agent]
        if (row.dot !== null && !seenRows.has(`${row.state}|${row.label}`)) seenRows.set(`${row.state}|${row.label}`, row.dot)
      }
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

async function pressEnter() {
  const common = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 0 }
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyDown', text: '\r' })
  await send('Input.dispatchKeyEvent', { ...common, type: 'keyUp' })
}

async function waitFor(predicate, description, timeoutMs = REQUEST_TIMEOUT_MS) {
  const deadline = Date.now() + timeoutMs
  let snap
  while (Date.now() < deadline) {
    snap = await snapshot()
    if (predicate(snap)) return snap
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | ${JSON.stringify(snap).slice(-1000)}`)
}

// Digita e envia pela interface, sem esperar o fim.
async function typeAndSend(text) {
  const before = (await snapshot()).feed.length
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
    await waitFor(sent, 'entrada no feed (após reenviar Enter)')
  }
  return before
}

async function settle(done, before) {
  let lastLength = -1
  let quietSince = Date.now()
  const end = await waitFor((snap) => {
    if (snap.feed.length !== lastLength) {
      lastLength = snap.feed.length
      quietSince = Date.now()
    }
    return allIdle(snap) && done(snap, before) && Date.now() - quietSince >= QUIET_MS
  }, 'fim do pedido')
  return end.feed.slice(before)
}

async function observe(scenario, text, done, { projectKeys = [] } = {}) {
  await resetRecorder()
  const sampler = startSampler()
  let feed
  let samples
  try {
    const before = await typeAndSend(text)
    feed = await settle(done, before)
  } finally {
    samples = await sampler.stop()
  }
  const records = await readRecorder()
  const sequences = { ember: sequenceOf(records, 'ember'), vexa: sequenceOf(records, 'vexa') }
  writeFileSync(SEQUENCE_FILE, `${JSON.stringify({ scenario, text, ember: show(sequences.ember), vexa: show(sequences.vexa), errors: errorsOf(feed), projectKeys })}\n`, { flag: 'a' })
  return { sequences, samples, feed, records }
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

function log(scenario, extra) {
  writeFileSync(SEQUENCE_FILE, `${JSON.stringify({ scenario, ...extra })}\n`, { flag: 'a' })
}

async function openConversations() {
  await sleep(1000)
  await clickElement(RAIL_EL)
  await sleep(SETTLE_MS)
}

const RUN = {
  async fake() {
    const base = await addProject('Teste', REPO_ROOT)
    await selectProject(base.id)
    await openConversations()

    // Critério 3: agente livre de verdade nunca mostra "enviando".
    await resetRecorder()
    const idleSampler = startSampler()
    await sleep(IDLE_WATCH_MS)
    const idleSamples = await idleSampler.stop()
    const idleRecords = await readRecorder()
    check('critério 3: sem pedido, durante 3 s nenhum agente mostra "enviando" (rótulo, estado e texto da tela)', idleSamples.every((sample) => sample.ember.label === 'livre' && sample.vexa.label === 'livre' && sample.sendingText === 0) && idleRecords.length === 1, { samples: idleSamples.length, records: idleRecords.length })

    // Item 5: revezamento — só o destinatário passa por "enviando"; cada um pensa no seu turno.
    resetFake({ delayMs: TURN_DELAY_MS })
    const relay = await observe('5: revezamento (contar até 4 com o Vexa)', COUNT_REQUEST, answered)
    check(`5: só a Ember (destinatária) passa por enviando, uma vez (${show(relay.sequences.ember)})`, count(relay.sequences.ember, 'sending') === 1 && relay.sequences.ember.slice(0, 3).join() === 'idle,sending,thinking', relay.sequences.ember)
    check(`5: o Vexa nunca passa por enviando e pensa no seu turno (${show(relay.sequences.vexa)})`, count(relay.sequences.vexa, 'sending') === 0 && count(relay.sequences.vexa, 'thinking') >= 1, relay.sequences.vexa)
    check('5: os dois terminam livres', relay.sequences.ember.at(-1) === 'idle' && relay.sequences.vexa.at(-1) === 'idle', relay.sequences)
    check('5: sem "enviando" depois do primeiro "pensando" de cada agente', ['ember', 'vexa'].every((agent) => !relay.sequences[agent].slice(relay.sequences[agent].indexOf('thinking') + 1 || 0).includes('sending')), relay.sequences)

    // Item 9: delegação (esperando) e decisão (precisa de você) seguem como antes.
    resetFake({ delayMs: TURN_DELAY_MS, script: DELEGATION_SCRIPT })
    const delegation = await observe('9: delegação Ember → Vexa', '@ember peça um resumo ao vexa', (snap, before) => snap.feed.slice(before).filter((entry) => entry.type === 'message').length >= 3)
    check(`9 delegação: Ember ${show(delegation.sequences.ember)}; Vexa ${show(delegation.sequences.vexa)}`, delegation.sequences.ember.slice(0, 3).join() === 'idle,sending,thinking' && count(delegation.sequences.ember, 'waiting') >= 1 && count(delegation.sequences.vexa, 'sending') === 0 && count(delegation.sequences.vexa, 'thinking') >= 1 && delegation.sequences.ember.at(-1) === 'idle' && delegation.sequences.vexa.at(-1) === 'idle', { ember: delegation.sequences.ember, vexa: delegation.sequences.vexa })
    const waitingRow = delegation.samples.find((sample) => sample.ember.state === 'waiting')?.ember
    check('9 delegação: a Ember aparece "esperando" na lista durante a espera', waitingRow?.label === 'esperando', waitingRow)

    resetFake({ script: [DECISION_REPLY] })
    await resetRecorder()
    const decisionSampler = startSampler()
    const decisionSent = await invoke('send_request', { text: '@ember preciso aprovar o plano', to: 'ember', projectId: base.id })
    const card = await waitUntil(() => evaluate(`${STORE('decisions')}.pending[0]?.title ?? null`), REQUEST_TIMEOUT_MS)
    await waitFor((snap) => snap.states.ember === 'waiting', 'Ember esperando a decisão')
    await sleep(SETTLE_MS)
    const decisionSamples = await decisionSampler.stop()
    const decisionSequence = sequenceOf(await readRecorder(), 'ember')
    log('9: decisão (#decisao)', { ember: show(decisionSequence), card })
    const decisionRow = decisionSamples.filter((sample) => sample.ember.state === 'waiting').at(-1)?.ember
    check(`9 decisão: cartão "${DECISION_TITLE}" e Ember termina "esperando" (${show(decisionSequence)})`, decisionSent.err === undefined && card === DECISION_TITLE && decisionSequence.slice(0, 3).join() === 'idle,sending,thinking' && decisionSequence.at(-1) === 'waiting' && decisionRow?.label === 'esperando', { card, decisionSequence, decisionRow })
    const decisionId = await evaluate(`${STORE('decisions')}.pending[0]?.id ?? null`)
    await invoke('answer_decision', { id: decisionId, answer: 'ok' })
    await waitFor((snap) => allIdle(snap), 'Ember livre depois de responder a decisão')

    // Item 10: cores e rótulos (cada estado visto na lista) distintos; "enviando" é o único cinza que pulsa.
    const dotOf = (state) => seenRows.get(`${state}|${LABEL[state]}`)
    for (const state of ['idle', 'thinking', 'waiting', 'sending']) {
      const dot = dotOf(state)
      check(`10 ${LABEL[state]}: ponto com ${COLOR_CLASS[state]}${state === 'thinking' || state === 'sending' ? ' e animate-pulse' : ' sem animate-pulse'}`, dot !== undefined && dot.includes(COLOR_CLASS[state]) && dot.includes('animate-pulse') === (state === 'thinking' || state === 'sending'), dot)
    }

    // Item 8: agente pausado continua mostrando "pausado".
    await evaluate(`${STORE('agentControl')}.pause('vexa')`)
    await sleep(SETTLE_MS)
    resetFake({ delayMs: TURN_DELAY_MS })
    await resetRecorder()
    const pauseSampler = startSampler()
    const paused = await observe('8: Vexa pausado, pedido à Ember', '@ember oi', answered)
    const pausedSamples = await pauseSampler.stop()
    const pausedRows = [...new Set(pausedSamples.map((sample) => sample.vexa.label))]
    const pausedDot = pausedSamples.find((sample) => sample.vexa.label === 'pausado')?.vexa.dot
    check(`8: o Vexa segue "pausado" na lista durante todo o pedido da Ember (rótulos vistos: ${pausedRows.join(', ')})`, pausedRows.length === 1 && pausedRows[0] === 'pausado', pausedRows)
    check('8: ponto de "pausado" é bg-muted sem animate-pulse (distinto de "enviando")', pausedDot?.includes('bg-muted') && !pausedDot.includes('animate-pulse'), pausedDot)
    check(`8: a Ember (não pausada) fez livre → enviando → pensando (${show(paused.sequences.ember)})`, paused.sequences.ember.slice(0, 3).join() === 'idle,sending,thinking', paused.sequences.ember)
    resetFake({ delayMs: TURN_DELAY_MS })
    await resetRecorder()
    const pausedSampler = startSampler()
    const pausedSent = await invoke('send_request', { text: '@vexa oi', to: 'vexa', projectId: base.id })
    await sleep(SLOW_DELAY_MS)
    const pausedRequestSamples = await pausedSampler.stop()
    const pausedRequestSequence = sequenceOf(await readRecorder(), 'vexa')
    const pausedLabels = [...new Set(pausedRequestSamples.map((sample) => sample.vexa.label))]
    log('8: pedido ao próprio Vexa pausado (invoke direto)', { vexa: show(pausedRequestSequence), labels: pausedLabels, sent: pausedSent })
    check(`8: pedido direto ao Vexa pausado — rótulo continua "pausado" e o estado dele é ${show(pausedRequestSequence)}`, pausedLabels.length === 1 && pausedLabels[0] === 'pausado', { pausedLabels, pausedRequestSequence })
    await evaluate(`${STORE('agentControl')}.resume('vexa')`)
    await waitFor((snap) => allIdle(snap), 'agentes livres depois de retomar o Vexa', REQUEST_TIMEOUT_MS)

    // Item 7: pedido na fila (esperando outro fluxo) continua "livre" até começar.
    resetFake({ delayMs: SLOW_DELAY_MS })
    await resetRecorder()
    const queueSampler = startSampler()
    const firstBefore = await typeAndSend('@ember primeiro')
    await waitFor((snap) => snap.states.ember !== 'idle', 'primeiro pedido em andamento')
    const secondBefore = await typeAndSend('@vexa segundo')
    await settle((snap, before) => snap.feed.slice(before).filter((entry) => entry.type === 'message' && entry.from === 'vexa').length >= 1, firstBefore)
    await sleep(SETTLE_MS)
    const queueSamples = await queueSampler.stop()
    const queueRecords = await readRecorder()
    const emberSeq = sequenceOf(queueRecords, 'ember')
    const vexaSeq = sequenceOf(queueRecords, 'vexa')
    log('7: pedido na fila', { ember: show(emberSeq), vexa: show(vexaSeq), secondBefore })
    const emberBusyUntil = queueRecords.findIndex((record, index) => index > 0 && record.ember === 'idle' && queueRecords.slice(0, index).some((item) => item.ember === 'thinking'))
    const vexaSendingAt = queueRecords.findIndex((record) => record.vexa === 'sending')
    check(`7: o Vexa (na fila) fica livre enquanto a Ember trabalha e só depois faz enviando → pensando (Ember ${show(emberSeq)}; Vexa ${show(vexaSeq)})`, emberBusyUntil !== -1 && vexaSendingAt >= emberBusyUntil && vexaSeq.slice(0, 3).join() === 'idle,sending,thinking', { emberBusyUntil, vexaSendingAt, vexaSeq })
    const vexaWhileEmberBusy = queueSamples.filter((sample) => sample.ember.state !== 'idle' && sample.vexa.state === 'idle').map((sample) => sample.vexa.label)
    check('7: na lista, o Vexa aparece "livre" enquanto o pedido dele espera', vexaWhileEmberBusy.length > 0 && vexaWhileEmberBusy.every((label) => label === 'livre'), [...new Set(vexaWhileEmberBusy)])
    await waitFor((snap) => allIdle(snap), 'fila esvaziada')

    // Item 6: dois projetos ao mesmo tempo — `activity` por projeto não se mistura.
    const otherFolder = mkdtempSync(join(tmpdir(), 'vokia-e2e56-b-'))
    try {
      const other = await addProject('Outro', otherFolder)
      resetFake({ delayMs: SLOW_DELAY_MS })
      await resetRecorder()
      await selectProject(base.id)
      const first = invoke('send_request', { text: '@ember no projeto A', to: 'ember', projectId: base.id })
      await waitFor((snap) => snap.states.ember !== 'idle', 'pedido do projeto A em andamento')
      await selectProject(other.id)
      const second = invoke('send_request', { text: '@vexa no projeto B', to: 'vexa', projectId: other.id })
      await Promise.all([first, second])
      await waitFor((snap) => allIdle(snap) && snap.feed.length >= 4, 'dois projetos concluídos')
      await sleep(STILL_IDLE_WAIT_MS)
      const records = await readRecorder()
      const keyA = `${base.id}:ember`
      const keyB = `${other.id}:vexa`
      const wrongA = `${base.id}:vexa`
      const wrongB = `${other.id}:ember`
      const sequences = Object.fromEntries([keyA, keyB, wrongA, wrongB].map((key) => [key, activitySequenceOf(records, key)]))
      log('6: dois projetos', { sequences: Object.fromEntries(Object.entries(sequences).map(([key, value]) => [key, show(value)])) })
      check(`6: projeto A/Ember faz enviando → pensando (${show(sequences[keyA])})`, sequences[keyA].slice(0, 3).join() === 'idle,sending,thinking' && sequences[keyA].at(-1) === 'idle', sequences[keyA])
      check(`6: projeto B/Vexa faz enviando → pensando (${show(sequences[keyB])})`, sequences[keyB].slice(0, 3).join() === 'idle,sending,thinking' && sequences[keyB].at(-1) === 'idle', sequences[keyB])
      check('6: sem mistura: A/Vexa e B/Ember nunca saem de livre', sequences[wrongA].length === 1 && sequences[wrongB].length === 1, { [wrongA]: sequences[wrongA], [wrongB]: sequences[wrongB] })
    } finally {
      // O app mantém a pasta aberta no Windows (EPERM); a pasta fica em tmpdir e o sistema a descarta.
      try {
        rmSync(otherFolder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
      } catch {
        log('limpeza: pasta temporária mantida pelo app', { otherFolder })
      }
    }
  },

  // Item 3: interpretador com erro. O programa real do passthrough não existe: a chamada do interpretador sai com erro depois de "enviando".
  async interpfalha() {
    const base = await addProject('Teste', REPO_ROOT)
    await selectProject(base.id)
    await openConversations()
    resetFake({})
    const broken = await observe('3: interpretador com erro (CLI sai com erro)', '@ember oi', failed)
    check(`3: interpretador com erro — erro no feed e Ember passou por enviando e terminou livre (${show(broken.sequences.ember)})`, errorsOf(broken.feed).length >= 1 && count(broken.sequences.ember, 'sending') === 1 && !broken.sequences.ember.includes('thinking') && broken.sequences.ember.at(-1) === 'idle', { sequence: broken.sequences.ember, errors: errorsOf(broken.feed) })
    check('3: interpretador com erro — os dois agentes livres e nada preso em "enviando"', broken.sequences.vexa.length === 1 && broken.records.at(-1).ember === 'idle' && broken.records.at(-1).vexa === 'idle', broken.sequences)
    const rows = [...new Set(broken.samples.slice(-5).flatMap((sample) => [sample.ember.label, sample.vexa.label]))]
    check('3: interpretador com erro — a lista termina com os dois "livre"', rows.length === 1 && rows[0] === 'livre', rows)
    const input = await evaluate(`({ disabled: ${INPUT_EL}.disabled })`)
    check('3: interpretador com erro — campo de pedido habilitado', input.disabled === false, input)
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
