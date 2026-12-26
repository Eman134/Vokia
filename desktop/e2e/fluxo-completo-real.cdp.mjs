// Fluxo completo com o Claude real: pedido ao Ember → card → triagem → plano gravado → aceitar → implementação → revisão.
// Uso via fluxo-completo-real-rodar.sh. Cada etapa vira um check com a evidência (banco, feed, decisões); nada é simulado.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BASE_PROJECT_FOLDER, createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-fluxo-completo-real'
const SETTLE_MS = 400
const ACTIVE_MODEL = 'haiku'
const ACCEPT_TIMEOUT_MS = 3 * 60 * 1000
const FIRST_REACTION_TIMEOUT_MS = 120000
const POLL_MS = 1000
const TRIAGE_TIMEOUT_MS = 20 * 60 * 1000
const RUN_TIMEOUT_MS = 40 * 60 * 1000
const TARGET_FILE = 'saudacao.txt'
const TARGET_TEXT = 'Olá, Vokia'
const QUOTA_NOTICE = /quota reached|usage limit|hit your limit/i
const REQUEST = `Crie um card para: criar o arquivo ${TARGET_FILE} na raiz do projeto contendo exatamente o texto "${TARGET_TEXT}". Faça a triagem completa e salve o plano.`
const IN_REVIEW_OR_DONE = ['In review', 'Done']

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2efluxocompleto',
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-fluxo-completo-real.md',
  title: 'Fluxo completo (card, triagem, plano, implementação) com o Claude real',
  scriptName: 'fluxo-completo-real.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-completo-real-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, waitForAppMount } = cdp
const TEAM = STORE('team')
const DECISIONS = STORE('decisions')
const BACKLOG = STORE('backlog')
const ITEM_PLAN = STORE('itemPlan')
const RUN_ITEM = STORE('runItem')
const answeredDecisions = []

// Responde como o usuário às decisões que aparecem: a primeira opção, ou "sim". O que apareceu fica como evidência.
async function answerPendingDecisions() {
  const pending = await evaluate(`${DECISIONS}.pending.map((d) => ({ id: d.id, kind: d.kind, title: d.title, options: d.options ?? [], itemId: d.itemId ?? null }))`)
  for (const decision of pending) {
    if (answeredDecisions.some((done) => done.id === decision.id)) continue
    const answer = decision.options[0] ?? 'sim'
    const result = await invoke('answer_decision', { id: decision.id, answer })
    answeredDecisions.push({ ...decision, answer, error: result.err ?? null })
  }
}

const backlog = async (projectId) => (await invoke('list_backlog', { projectId })).ok
const feedMessages = () => evaluate(`${TEAM}.feed.filter((e) => e.type === 'message').map((e) => ({ from: e.from, to: e.to, text: String(e.text ?? '').slice(0, 400) }))`)

async function waitFor(label, timeoutMs, probe) {
  const found = await waitUntil(async () => {
    await answerPendingDecisions()
    const errors = await evaluate(`${TEAM}.feed.filter((entry) => entry.type === 'error').map((entry) => entry.message ?? entry.text)`)
    if (errors.length > 0) throw new Error(`o app reportou erro enquanto esperava: ${label}: ${JSON.stringify(errors)}`)
    return probe()
  }, timeoutMs)
  if (found === null) throw new Error(`tempo esgotado: ${label}`)
  return found
}

async function runFlow() {
  const project = await selectBaseProject(evaluate, { composer: false })
  const llm = await invoke('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  check('0 o LLM padrão (Claude real) foi definido, senão o Ember fica sem provedor', llm.err === undefined, llm)
  const before = new Set(((await backlog(project.id))?.items ?? []).map((item) => item.id))

  const args = JSON.stringify({ text: REQUEST, to: 'ember', projectId: project.id })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)

  const reacted = await waitUntil(async () => ((await feedMessages()).some((message) => message.from !== 'user') || (await evaluate(`${TEAM}.feed.some((e) => e.type === 'error')`)) ? true : null), FIRST_REACTION_TIMEOUT_MS)
  if (reacted === null) {
    const providers = await invoke('list_providers')
    const feed = await evaluate(`JSON.parse(JSON.stringify(${TEAM}.feed.slice(-20)))`)
    writeFileSync(join(OUT_DIR, 'diagnostico-sem-reacao.json'), JSON.stringify({ providers, feed }, null, 2))
    throw new Error('o Ember não reagiu ao pedido em 2 minutos (veja diagnostico-sem-reacao.json)')
  }
  const card = await waitFor('Ember criar o card', TRIAGE_TIMEOUT_MS, async () => (await backlog(project.id)).items.find((item) => !before.has(item.id)) ?? null)
  check('1 o pedido ao Ember virou um card no backlog', Boolean(card), card)

  const triaged = await waitFor('triagem gravar esforço e plano', TRIAGE_TIMEOUT_MS, async () => {
    const snapshot = await backlog(project.id)
    const item = snapshot.items.find((entry) => entry.id === card.id)
    const plan = snapshot.plans.find((entry) => entry.itemId === card.id)
    return item?.effort != null && plan !== undefined && ['proposto', 'vinculado'].includes(plan.state) ? { item, plan } : null
  })
  check('2 a triagem gravou o esforço Fibonacci no card', [1, 2, 3, 5, 8, 13].includes(triaged.item.effort), triaged.item.effort)
  check('3 a triagem gravou o plano (#plano-pronto) pelo save_item_plan', /#plano-pronto/.test(triaged.plan.proposal ?? ''), triaged.plan)

  const messages = await feedMessages()
  check('4 nenhum aviso de cota esgotada ficou como resposta de agente', !messages.some((message) => QUOTA_NOTICE.test(message.text)), messages.filter((m) => QUOTA_NOTICE.test(m.text)))
  const rejected = messages.filter((message) => /não aceita o estado/.test(message.text))
  check('5 nenhum agente tropeçou no estado do save_item_plan', rejected.length === 0, rejected)

  await answerPendingDecisions()
  writeFileSync(join(OUT_DIR, 'decisoes-respondidas.json'), JSON.stringify(answeredDecisions, null, 2))
  check('6 as decisões abertas foram respondidas sem erro', answeredDecisions.every((decision) => decision.error === null), answeredDecisions)

  await evaluate(`${BACKLOG}.load(${project.id})`)
  await waitFor('card na store do backlog', POLL_MS * 30, async () => ((await evaluate(`${BACKLOG}.items.some((item) => item.id === ${JSON.stringify(card.id)})`)) ? true : null))
  await evaluate(`void ${STORE('runItem')}.run(${JSON.stringify(card.id)}, undefined, { ignorePendingDecision: true })`)
  const planAfterAccept = await waitFor('plano aceito (vinculado)', ACCEPT_TIMEOUT_MS, async () => (await backlog(project.id)).plans.find((entry) => entry.itemId === card.id && entry.state === 'vinculado') ?? null).catch(async (error) => {
    const snapshot = await backlog(project.id)
    const diagnostic = {
      item: snapshot.items.find((entry) => entry.id === card.id),
      plan: snapshot.plans.find((entry) => entry.itemId === card.id),
      planStore: await evaluate(`JSON.parse(JSON.stringify(${ITEM_PLAN}.states[${JSON.stringify(card.id)}] ?? null))`),
      canRun: await evaluate(`${RUN_ITEM}.canRun?.(${JSON.stringify(card.id)})`),
      feed: await evaluate(`JSON.parse(JSON.stringify(${TEAM}.feed.slice(-6)))`),
    }
    writeFileSync(join(OUT_DIR, 'diagnostico-aceite.json'), JSON.stringify(diagnostic, null, 2))
    throw error
  })
  check('7 aceitar o plano o deixou vinculado', planAfterAccept.state === 'vinculado', planAfterAccept)

  const finished = await waitFor('card chegar em In review/Done', RUN_TIMEOUT_MS, async () => {
    const item = (await backlog(project.id)).items.find((entry) => entry.id === card.id)
    return IN_REVIEW_OR_DONE.includes(item?.column) ? item : null
  })
  check('8 o card terminou a implementação e foi para revisão', IN_REVIEW_OR_DONE.includes(finished.column), finished.column)

  const target = join(BASE_PROJECT_FOLDER, TARGET_FILE)
  const content = existsSync(target) ? readFileSync(target, 'utf8').trim() : null
  check('9 o arquivo pedido existe com o conteúdo exato', content === TARGET_TEXT, content)

  await waitFor('time ocioso', RUN_TIMEOUT_MS, async () => ((await evaluate(`Object.values(${TEAM}.states).every((state) => state === 'idle')`)) ? true : null))
  const executions = kit.readDb(`SELECT outcome, ended_at FROM task_executions WHERE item_id = '${card.id}'`)
  check('10 nenhuma execução do card ficou aberta', executions.every((execution) => execution.ended_at !== null), executions)
  const stuck = kit.readDb('SELECT id, agent, state FROM orch_runs WHERE ended_at IS NULL')
  check('11 nenhum run ficou aberto depois do time ocioso', stuck.length === 0, stuck)
  const finalMessages = await feedMessages()
  const unfinished = kit.readDb("SELECT id, from_agent, task_result FROM messages WHERE task_result LIKE '%\"concluded\":false%'")
  check('12 nenhum turno do fluxo terminou como não concluído (parada do verificador)', unfinished.length === 0, unfinished)

  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, 'fluxo-completo-final.png'), Buffer.from(data, 'base64'))
  writeFileSync(join(OUT_DIR, 'feed-final.json'), JSON.stringify(finalMessages, null, 2))
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    resetDataDir()
    mkdirSync(OUT_DIR, { recursive: true })
    return
  }
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await runFlow()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check('roteiro terminou sem exceção', false, String(error?.stack ?? error))
  process.exitCode = 1
})
