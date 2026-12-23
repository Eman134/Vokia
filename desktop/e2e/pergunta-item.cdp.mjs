// E2E da Etapa PB-10 (id do item acompanha a pergunta do agente). Uso (via pergunta-item-rodar.sh):
//   node e2e/pergunta-item.cdp.mjs <pre|run|report> PB-10
// App Tauri real, CLI falso em e2e/fake-claude; send_request e answer_decision por invoke, eventos `decision` lidos do canal real.
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-pergunta-item'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-pergunta'
const POLL_MS = 200
const WAIT_MS = 30000
const IDLE_WAIT_MS = 60000
const QUEUE_DELAY_MS = 2500
const LONG_ITEM_LENGTH = 400
const UNKNOWN_DECISION_ID = 987654
const VOKIA_EVENT = 'vokia://event'
const decisionReply = (title) => `Preciso de você.\n#decisao aprovacao|${title}|detalhe de ${title}|`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-pergunta-item.md',
  title: 'Etapa PB-10 · Pergunta do agente com o id do item',
  scriptName: 'pergunta-item.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/pergunta-item-rodar.sh',
})
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke } = cdp
const fake = fakeCli(FAKE_DIR ?? '')

function verify(name, passed, observed) {
  const text = JSON.stringify(observed)
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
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

const decisions = () => evaluate('window.__decisions ?? []')
const decisionByTitle = (title) => waitUntilTrue(async () => (await decisions()).find((event) => event.title === title) ?? false, `evento decision "${title}"`)
const idle = () => waitUntilTrue(() => evaluate(`(() => { const t = ${STORE('team')}; return ['ember', 'vexa'].every((agent) => !['sending', 'thinking'].includes(t.states[agent])) })()`), 'agentes sem pedido em curso', IDLE_WAIT_MS)
const sendRequest = (args) => invoke('send_request', args)
const sendInBackground = (args, slot) =>
  evaluate(`(() => { window.${slot} = null; window.__TAURI_INTERNALS__.invoke('send_request', ${JSON.stringify(args)}).then((ok) => { window.${slot} = { ok } }, (err) => { window.${slot} = { err: String(err) } }); return 0 })()`)
const reset = async (config) => {
  await idle()
  fake.reset(config)
}

async function pb10() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await evaluate(`(() => { window.__decisions = []; const handler = window.__TAURI_INTERNALS__.transformCallback((e) => { if (e.payload?.type === 'decision') window.__decisions.push(e.payload) }); return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: '${VOKIA_EVENT}', target: { kind: 'Any' }, handler }) })()`)
  const base = { to: 'vexa', projectId: project.id }

  // crit 1 e 3: item X; responder a decisão; a nova decisão também traz X
  fake.reset({ script: [decisionReply('Q-A1'), decisionReply('Q-A2'), decisionReply('Q-A3')] })
  const sentA = await sendRequest({ ...base, text: 'pergunta A', itemId: 'ITEM-X' })
  const a1 = await decisionByTitle('Q-A1')
  verify('crit 1: pedido com itemId "ITEM-X" cuja resposta traz #decisao → evento decision com itemId "ITEM-X"', a1.itemId === 'ITEM-X' && a1.agent === 'vexa', { event: a1, sent: sentA })
  const answered = await invoke('answer_decision', { id: a1.id, answer: 'sim, adote' })
  const a2 = await decisionByTitle('Q-A2')
  verify('crit 3: responder a decisão (answer_decision) reinicia o fluxo e a nova decisão também traz itemId "ITEM-X"', answered.err === undefined && a2.itemId === 'ITEM-X' && a2.id !== a1.id && fake.agentCalls().at(-1).message.includes('sim, adote'), { answered, itemId: a2.itemId, calls: fake.agentCalls().length })
  await invoke('answer_decision', { id: a2.id, answer: 'de novo' })
  const a3 = await decisionByTitle('Q-A3')
  verify('crit 3: a segunda resposta também preserva o item (terceira decisão com "ITEM-X")', a3.itemId === 'ITEM-X', a3)

  // crit 2: sem itemId (campo presente e null); resposta sem item continua sem item
  await reset({ script: [decisionReply('Q-B1'), decisionReply('Q-B2')] })
  await sendRequest({ ...base, text: 'pergunta B' })
  const b1 = await decisionByTitle('Q-B1')
  verify('crit 2: pedido sem itemId → evento com o campo itemId presente e null', 'itemId' in b1 && b1.itemId === null, b1)
  await invoke('answer_decision', { id: b1.id, answer: 'ok' })
  const b2 = await decisionByTitle('Q-B2')
  verify('falha: decisão sem item respondida continua sem item (itemId null)', b2.itemId === null, b2)

  // crit 5: vazio, só espaços, espaços ao redor e id longo
  await reset({ script: [decisionReply('Q-E1'), decisionReply('Q-E2'), decisionReply('Q-E3'), decisionReply('Q-E4')] })
  const longId = 'I'.repeat(LONG_ITEM_LENGTH)
  await sendRequest({ ...base, text: 'vazio', itemId: '' })
  await sendRequest({ ...base, text: 'espacos', itemId: '   ' })
  await sendRequest({ ...base, text: 'aparado', itemId: '  ITEM-T  ' })
  await sendRequest({ ...base, text: 'longo', itemId: longId })
  const [e1, e2, e3, e4] = await Promise.all(['Q-E1', 'Q-E2', 'Q-E3', 'Q-E4'].map(decisionByTitle))
  verify('crit 5: itemId "" e "   " chegam como null', e1.itemId === null && e2.itemId === null, { vazio: e1.itemId, espacos: e2.itemId })
  verify('falha: itemId com espaços ao redor chega aparado ("ITEM-T"); id de 400 caracteres é aceito inteiro', e3.itemId === 'ITEM-T' && e4.itemId === longId, { aparado: e3.itemId, longo: e4.itemId?.length })

  // crit 4: pedidos enfileirados atrás de outro fluxo do mesmo agente, cada um com o seu item (e um sem item)
  await reset({ delayMs: QUEUE_DELAY_MS, script: [decisionReply('Q-F1'), decisionReply('Q-F2'), decisionReply('Q-F3')] })
  await sendInBackground({ ...base, text: 'fluxo 1', itemId: 'ITEM-1' }, '__flow1')
  await waitUntilTrue(() => evaluate(`['sending', 'thinking'].includes(${STORE('team')}.states.vexa)`), 'fluxo 1 em andamento')
  const second = await sendRequest({ ...base, text: 'fluxo 2', itemId: 'ITEM-2' })
  const third = await sendRequest({ ...base, text: 'fluxo 3' })
  verify('crit 4 (preparo): os pedidos 2 e 3 voltam "queued" enquanto o fluxo 1 roda', second.ok === 'queued' && third.ok === 'queued', { second, third })
  const [f1, f2, f3] = await Promise.all(['Q-F1', 'Q-F2', 'Q-F3'].map(decisionByTitle))
  verify('crit 4: cada pedido enfileirado, depois executado, levanta a decisão com o SEU item: ITEM-1, ITEM-2 e (sem item) null, sem herdar o do fluxo anterior', f1.itemId === 'ITEM-1' && f2.itemId === 'ITEM-2' && f3.itemId === null, { f1: f1.itemId, f2: f2.itemId, f3: f3.itemId })
  const order = (await decisions()).filter((event) => event.title.startsWith('Q-F')).map((event) => event.title).join()
  verify('crit 4: as decisões saíram na ordem da fila (Q-F1, Q-F2, Q-F3)', order === 'Q-F1,Q-F2,Q-F3', order)
  await waitUntilTrue(() => evaluate('window.__flow1 !== null'), 'retorno do fluxo 1')

  // decisão de agente que recebeu delegação no mesmo exchange
  await reset({ script: ['@Ember: analise isso e decida', decisionReply('Q-D1'), decisionReply('Q-D2')] })
  await sendRequest({ ...base, text: 'delegar', itemId: 'ITEM-D' })
  const d1 = await decisionByTitle('Q-D1')
  verify('falha: decisão levantada pela Ember (delegação do Vexa no mesmo exchange) traz o item do pedido ("ITEM-D")', d1.agent === 'ember' && d1.itemId === 'ITEM-D', d1)
  await invoke('answer_decision', { id: d1.id, answer: 'vai' })
  const d2 = await decisionByTitle('Q-D2')
  verify('falha: resposta da decisão delegada reinicia o fluxo e a decisão seguinte mantém "ITEM-D"', d2.itemId === 'ITEM-D', d2)

  // crit 6: regressão (pedido com item sem decisão; decisão desconhecida)
  await reset({})
  const before = (await decisions()).length
  const plain = await sendRequest({ ...base, text: 'oi', itemId: 'ITEM-R' })
  const unknown = await invoke('answer_decision', { id: UNKNOWN_DECISION_ID, answer: 'x' })
  verify('crit 6: pedido com item e resposta comum termina "finished" sem evento de decisão novo; answer_decision de id inexistente segue recusado', plain.ok === 'finished' && unknown.err !== undefined && (await decisions()).length === before, { plain, unknown })
  await idle()
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await pb10()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
