// E2E da Etapa 54 (Rodar card do backlog). Uso (via rodar-card-rodar.sh): node e2e/rodar-card.cdp.mjs <pre|run|post|report> <fase>
// Fases: rodar (critérios 1 a 6 e formas de falha, CLI falso) e recarga-a/recarga-b (critério 7).
// Itens semeados por invoke('save_backlog_item') e invoke('save_item_plan'); o clique em "Rodar" é feito no modal real.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-rodar-card'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e54r'
const POLL_MS = 200
const SETTLE_MS = 400
const WAIT_MS = 30000
const SLOW_MS = 3000
const QUEUE_DELAY_MS = 4000
const HOLD_MS = 12000
const PROJECT_SYMBOL = 'folder'
const FIXTURE_FILE = join(OUT_DIR, 'fixture.json')
const PENDING_FILE = join(OUT_DIR, 'pastas-pendentes.txt')
const NL = String.fromCharCode(10)
const INTERPRETER_PREFIX = 'You extract a task definition'
const RUN_LABEL = 'Iniciar'
const SENT_NOTE = (agent) => `Execução enviada para ${agent}.`
const DONE_NOTE = (agent) => `Execução concluída por ${agent}.`
const FAILED_NOTE = 'A execução falhou; veja o erro no feed.'
const QUEUED_NOTE = (agent) => `${agent} está ocupado; o pedido espera na fila dele.`
const INTERRUPTED_NOTE = 'Execução interrompida: o app foi fechado ou o projeto trocado antes do fim.'
const MOVED_NOTE = (label) => `Execução terminou (${label}) com o card já movido.`
const SETTLED_EVENT = 'request-settled'
const EVENT_CHANNEL = 'vokia://event'
const CANCELLED_NOTE = 'Execução cancelada na fila.'
const FAIL_MARK = 'Falha-E2E'
const FAIL_TEXT = 'erro injetado pelo CLI falso'
const PLAIN = (expression) => `JSON.parse(JSON.stringify(${expression}))`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-rodar-card.md',
  title: 'Etapa 54 · Rodar card do backlog',
  scriptName: 'rodar-card.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/rodar-card-rodar.sh',
})
const { check, resetDataDir } = kit
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, clickElement, waitForAppMount } = cdp

function readLog() {
  if (!existsSync(LOG_FILE)) return []
  return readFileSync(LOG_FILE, 'utf8').split(NL).filter(Boolean).map((line) => JSON.parse(line))
}
const agentCalls = () => readLog().filter((entry) => !entry.role.startsWith(INTERPRETER_PREFIX))
const callsOf = (agent) => agentCalls().filter((entry) => entry.role.startsWith(`You are ${agent},`))

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(LOG_FILE, '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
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

const norm = (path) => path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
function deferRemoval(...roots) {
  writeFileSync(PENDING_FILE, roots.map((root) => `${root}${NL}`).join(''), { flag: 'a' })
}
function removePendingRoots() {
  if (!existsSync(PENDING_FILE)) return
  for (const root of readFileSync(PENDING_FILE, 'utf8').split(NL).filter(Boolean)) rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
  rmSync(PENDING_FILE)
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

const baseItem = (id, extra = {}) => ({
  id,
  title: `Título ${id}`,
  type: 'task',
  state: 'vazio',
  tags: [],
  who: 'voce',
  by: 'Kayke',
  questions: [],
  micro: [],
  criteria: [],
  activity: [],
  links: [],
  column: 'Backlog',
  ...extra,
})

// Item com plano vinculado: save_item_plan grava o plano e o estado do item.
async function seedRunnable(projectId, id, { agent = 'vexa', title, description, criteria = [], proposal = `Plano de ${id}: fazer tudo.`, plan, extra = {} } = {}) {
  const item = baseItem(id, { title: title ?? `Título ${id}`, description, criteria: criteria.map((text, index) => ({ id: `c${index}`, text, done: false })), state: 'vinculado', ...extra })
  const saved = await invoke('save_backlog_item', { projectId, item })
  if (saved.err !== undefined) throw new Error(`save_backlog_item(${id}) falhou: ${JSON.stringify(saved.err)}`)
  const linked = plan ?? { id, name: item.title, meta: 'proposta aceita' }
  const input = { state: 'vinculado', plan: linked, ...(proposal === null ? {} : { proposal }), ...(agent === null ? {} : { agent }) }
  const planSaved = await invoke('save_item_plan', { projectId, itemId: id, plan: input })
  if (planSaved.err !== undefined) throw new Error(`save_item_plan(${id}) falhou: ${JSON.stringify(planSaved.err)}`)
  return item
}

const reloadBacklog = (projectId) => evaluate(`${STORE('itemPlan')}.load?.(${projectId}); ${STORE('backlog')}.load(${projectId})`)
const itemInStore = (id) => evaluate(PLAIN(`${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(id)}) ?? null`))
const itemInDb = async (projectId, id) => (await invoke('list_backlog', { projectId })).ok.items.find((entry) => entry.id === id) ?? null
const columnOf = async (id) => (await itemInStore(id))?.column
const activityOf = async (id) => ((await itemInStore(id))?.activity ?? []).map((entry) => entry.text)
const goTo = (page) => evaluate(`${STORE('navigation')}.goTo(${JSON.stringify(page)})`)
const feedErrors = () => evaluate(PLAIN(`${STORE('team')}.feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)`))
const queueTexts = () => evaluate(PLAIN(`${STORE('team')}.queue.map((request) => ({ id: request.id, to: request.to, text: request.text.slice(0, 60) }))`))
const isRunning = (id) => evaluate(`${STORE('runItem')}.isRunning(${JSON.stringify(id)})`)
const sends = () => evaluate(PLAIN('window.__sends ?? []'))
const runIdOf = async (fragment) => (await sends()).filter((entry) => entry.runId !== undefined && entry.text.includes(fragment)).at(-1)?.runId
const emitSettled = (runId, projectId, outcome) => invoke('plugin:event|emit', { event: EVENT_CHANNEL, payload: { type: SETTLED_EVENT, runId, projectId, outcome } })
const vexaBusy = () => evaluate(`Object.values(${STORE('team')}.states).some((state) => state !== 'idle')`)
const moveChips = () => evaluate(`(() => {
  const heading = [...document.querySelectorAll('[role="dialog"] h3')].find((node) => node.textContent.trim() === 'Mover para')
  // PB-6: o título e os chips ficam no mesmo <div> do rodapé.
  const row = heading?.parentElement
  return row ? [...row.querySelectorAll('button')].map((button) => ({ text: button.textContent.trim(), disabled: button.disabled })) : null
})()`)

async function openBacklog(projectId) {
  await goTo('backlog')
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[role="list"][aria-label="Colunas do backlog"]'))`), 'página do backlog')
  await reloadBacklog(projectId)
  await waitUntilTrue(async () => (await evaluate(`${STORE('backlog')}.loading`)) === false, 'carga do backlog')
}

async function openModal(id) {
  await evaluate(`${STORE('backlog')}.close(); ${STORE('backlog')}.open(${JSON.stringify(id)})`)
  await waitUntilTrue(() => evaluate(`Boolean(document.querySelector('[data-testid="run-item"]'))`), `modal do item ${id}`)
  await sleep(SETTLE_MS)
}
const runButton = () => evaluate(`(() => { const b = document.querySelector('[data-testid="run-item"]'); return b ? { text: b.textContent.trim(), disabled: b.disabled } : null })()`)
async function clickRun() {
  await clickElement(`document.querySelector('[data-testid="run-item"]')`)
}
const closeModal = () => evaluate(`${STORE('backlog')}.close()`)

async function waitColumn(id, column, timeoutMs = WAIT_MS) {
  return waitUntilTrue(async () => (await columnOf(id)) === column, `${id} na coluna ${column}`, timeoutMs).catch(async (error) => {
    throw new Error(`${error.message} | coluna atual=${await columnOf(id)} | atividade=${JSON.stringify(await activityOf(id))}`)
  })
}

const expectedPrompt = ({ title, description, criteria, plan }) => {
  const sections = [`Execute o item "${title}".`]
  if (description) sections.push(`Descrição: ${description}`)
  if (criteria.length > 0) sections.push(`Critérios:${NL}${criteria.map((text) => `- ${text}`).join(NL)}`)
  if (plan) sections.push(`Plano:${NL}${plan}`)
  sections.push('Avise a Ember ao começar e ao terminar.')
  return sections.join(`${NL}${NL}`)
}
const instructionOf = (entry) => /^Instrução: (.*)$/ms.exec(entry.message)?.[1]?.replace(/^Pedido do usuário: /, '') ?? entry.message

const PRE = { rodar: resetDataDir, 'recarga-a': resetDataDir, 'recarga-b': () => {} }

const RUN = {
  async rodar() {
    const rootA = mkdtempSync(join(tmpdir(), 'vokia-e2e54r-a-'))
    const rootB = mkdtempSync(join(tmpdir(), 'vokia-e2e54r-b-'))
    try {
      const project = await addProject('Projeto Rodar', rootA)
      const other = await addProject('Outro projeto', rootB)
      await selectProject(project.id)
      await evaluate(`window.__rejections = []; window.addEventListener('unhandledrejection', (e) => window.__rejections.push(String(e.reason?.message ?? e.reason)))`)
      const pid = project.id
      // O invoke do Tauri não é regravável: a interceptação é no fetch do canal IPC. Registra send_request e, com __hold,
      // segura a resposta (já recebida) para o evento request-settled chegar antes dela.
      await evaluate(`(() => {
        const originalFetch = window.fetch.bind(window)
        window.__sends = []
        window.__hold = 0
        window.fetch = async (input, init) => {
          const url = typeof input === 'string' ? input : input.url
          if (!url.includes('send_request')) return originalFetch(input, init)
          let args = {}
          try {
            args = JSON.parse(typeof init?.body === 'string' ? init.body : new TextDecoder().decode(init.body))
          } catch {
            args = { unreadable: true }
          }
          window.__sends.push(args)
          const response = await originalFetch(input, init)
          if (window.__hold > 0 && args.runId !== undefined) {
            const hold = window.__hold
            window.__hold = 0
            await new Promise((resolve) => setTimeout(resolve, hold))
          }
          return response
        }
      })()`)
      resetFake({})

      // crit 1 + 2: card vinculado, Rodar, execução na pasta do projeto, fim em In review.
      const r1 = { title: 'Calcular frete', description: 'Somar o frete por região.', criteria: ['Frete por CEP', 'Teste cobrindo 3 regiões'], planText: 'Plano do R1: lote 1 e lote 2.' }
      await seedRunnable(pid, 'R-1', { title: r1.title, description: r1.description, criteria: r1.criteria, proposal: r1.planText })
      await openBacklog(pid)
      await openModal('R-1')
      const button = await runButton()
      check('crit 1: o botão primário do item vinculado diz "Rodar" e está habilitado', button?.text === RUN_LABEL && button.disabled === false, button)
      resetFake({ delayMs: SLOW_MS })
      await clickRun()
      await waitColumn('R-1', 'In progress')
      check('crit 1: ao enviar, o card vai para In progress com a atividade "Execução enviada para Vexa."', (await activityOf('R-1')).includes(SENT_NOTE('Vexa')), await activityOf('R-1'))
      await sleep(SETTLE_MS)
      check('crit 1: durante a execução o botão Rodar fica desabilitado (sem execução dupla)', (await runButton())?.disabled === true && (await isRunning('R-1')) === true, await runButton())
      check('crit 1: In progress já está gravado no banco', (await itemInDb(pid, 'R-1'))?.column === 'In progress', (await itemInDb(pid, 'R-1'))?.column)
      await waitColumn('R-1', 'In review')
      const vexa = callsOf('Vexa')
      check('crit 1: exatamente uma chamada ao agente do plano (Vexa) e nenhuma à Ember', vexa.length === 1 && callsOf('Ember').length === 0, { vexa: vexa.length, ember: callsOf('Ember').length })
      check('crit 1: o agente rodou na pasta do projeto de teste', vexa.length === 1 && norm(vexa[0].cwd) === norm(rootA), vexa[0]?.cwd)
      check('crit 1: o pedido tem título, descrição, critérios, plano e o aviso à Ember, na ordem do contrato', vexa.length === 1 && instructionOf(vexa[0]) === expectedPrompt({ ...r1, plan: r1.planText }), vexa[0] && instructionOf(vexa[0]))
      check('harness: a interceptação do canal IPC registrou o send_request do Rodar com runId', (await runIdOf('Calcular frete')) !== undefined, await sends())
      check('crit 2: fim com sucesso: card em In review com a atividade "Execução concluída por Vexa."', (await activityOf('R-1')).includes(DONE_NOTE('Vexa')), await activityOf('R-1'))
      await sleep(SETTLE_MS * 2)
      const dbR1 = await itemInDb(pid, 'R-1')
      check('crit 2: In review e as duas atividades persistem no banco', dbR1?.column === 'In review' && dbR1.activity.map((entry) => entry.text).join('|') === [SENT_NOTE('Vexa'), DONE_NOTE('Vexa')].join('|'), dbR1 && { column: dbR1.column, activity: dbR1.activity })
      check('crit 2: nunca vai sozinho para Done e o estado de execução foi limpo', (await columnOf('R-1')) !== 'Done' && (await isRunning('R-1')) === false)
      await closeModal()

      // crit 3: sem plano vinculado.
      await invoke('save_backlog_item', { projectId: pid, item: baseItem('N-1', { title: 'Sem plano' }) })
      await invoke('save_backlog_item', { projectId: pid, item: baseItem('N-2', { title: 'Com proposta', state: 'proposto' }) })
      await invoke('save_item_plan', { projectId: pid, itemId: 'N-2', plan: { state: 'proposto', proposal: 'só proposta', agent: 'vexa' } })
      await invoke('save_backlog_item', { projectId: pid, item: baseItem('N-3', { title: 'Em triagem', state: 'triagem' }) })
      await invoke('save_backlog_item', { projectId: pid, item: baseItem('N-4', { title: 'Gerando plano', state: 'gerando' }) })
      await reloadBacklog(pid)
      resetFake({})
      for (const id of ['N-1', 'N-2', 'N-3', 'N-4']) {
        await openModal(id)
        const state = await runButton()
        check(`crit 3: item ${id} sem plano vinculado não mostra "Rodar"`, state !== null && state.text !== RUN_LABEL, state)
        check(`crit 3: item ${id} sem plano vinculado: botão desabilitado`, state?.disabled === true, state)
        await clickRun()
        await sleep(SETTLE_MS * 2)
        check(`crit 3: clicar no botão de ${id} não envia pedido nem move o card`, agentCalls().length === 0 && (await columnOf(id)) === 'Backlog', { calls: agentCalls().length, column: await columnOf(id) })
        await closeModal()
      }
      check('crit 3: canRun é falso para os itens sem plano vinculado', (await evaluate(`['N-1', 'N-2', 'N-3', 'N-4'].map((id) => ${STORE('runItem')}.canRun(id))`)).every((value) => value === false))

      // crit 4: erro da CLI.
      await seedRunnable(pid, 'F-1', { title: `${FAIL_MARK} um` })
      await reloadBacklog(pid)
      resetFake({ fail: { match: FAIL_MARK, text: FAIL_TEXT } })
      await openModal('F-1')
      await clickRun()
      await waitColumn('F-1', 'Ready')
      check('crit 4: erro da CLI: o card volta a Ready com a atividade de falha', (await activityOf('F-1')).includes(FAILED_NOTE), await activityOf('F-1'))
      check('crit 4: o erro aparece no feed', (await feedErrors()).length > 0, await feedErrors())
      await sleep(SETTLE_MS * 2)
      check('crit 4: Ready e a atividade persistem no banco; não fica preso em In progress', (await itemInDb(pid, 'F-1'))?.column === 'Ready', (await itemInDb(pid, 'F-1'))?.column)
      check('crit 4: depois da falha o card pode rodar de novo (botão habilitado, sem estado preso)', (await isRunning('F-1')) === false && (await runButton())?.disabled === false, await runButton())
      await closeModal()

      // crit 5: dois Rodar seguidos (mesmo agente) rodam um de cada vez, resultados em cada card.
      await seedRunnable(pid, 'S-1', { title: 'Sequência um' })
      await seedRunnable(pid, 'S-2', { title: 'Sequência dois' })
      await reloadBacklog(pid)
      resetFake({ delayMs: SLOW_MS })
      await openModal('S-1')
      await clickRun()
      await closeModal()
      await openModal('S-2')
      await clickRun()
      await waitColumn('S-2', 'In progress')
      check('crit 5: o segundo Rodar fica em In progress enquanto o primeiro executa', (await columnOf('S-1')) === 'In progress' && (await columnOf('S-2')) === 'In progress', [await columnOf('S-1'), await columnOf('S-2')])
      await waitUntilTrue(async () => (await queueTexts()).length === 1, 'segundo pedido na fila do front')
      check('crit 5: o segundo pedido espera na fila do front enquanto o primeiro executa', (await queueTexts())[0].text.includes('Sequência dois') && callsOf('Vexa').length <= 1, { queue: await queueTexts(), calls: callsOf('Vexa').length })
      await waitColumn('S-1', 'In review')
      check('crit 5: quando o primeiro termina, o segundo ainda não terminou (um por vez)', (await columnOf('S-2')) === 'In progress', await columnOf('S-2'))
      await waitColumn('S-2', 'In review')
      const order = callsOf('Vexa').map((entry) => /Execute o item "([^"]+)"/.exec(instructionOf(entry))?.[1])
      check('crit 5: os dois rodaram, na ordem dos cliques', JSON.stringify(order) === JSON.stringify(['Sequência um', 'Sequência dois']), order)
      check('crit 5: cada card tem só a própria atividade (resultados não se misturam)', (await activityOf('S-1')).filter((text) => text.startsWith('Execução concluída')).length === 1 && (await activityOf('S-2')).filter((text) => text.startsWith('Execução concluída')).length === 1, [await activityOf('S-1'), await activityOf('S-2')])
      await closeModal()

      // Resultado aplicado ao card certo com agentes diferentes: Ember falha, Vexa tem sucesso, ambos em fila.
      await seedRunnable(pid, 'M-1', { title: `${FAIL_MARK} Ember`, agent: 'ember' })
      await seedRunnable(pid, 'M-2', { title: 'Vexa ok', agent: 'vexa' })
      await reloadBacklog(pid)
      resetFake({ delayMs: 1500, fail: { match: FAIL_MARK, text: FAIL_TEXT } })
      await openModal('M-1')
      await clickRun()
      await closeModal()
      await openModal('M-2')
      await clickRun()
      await closeModal()
      await waitColumn('M-1', 'Ready')
      await waitColumn('M-2', 'In review')
      check('forma de falha: dois Rodar com agentes diferentes: a falha da Ember só afeta M-1 e o sucesso do Vexa só M-2', (await activityOf('M-1')).includes(FAILED_NOTE) && !(await activityOf('M-1')).some((text) => text.startsWith('Execução concluída')) && (await activityOf('M-2')).includes(DONE_NOTE('Vexa')) && !(await activityOf('M-2')).includes(FAILED_NOTE), [await activityOf('M-1'), await activityOf('M-2')])
      check('forma de falha: ninguém ficou marcado como em execução', !(await isRunning('M-1')) && !(await isRunning('M-2')) && !(await isRunning('S-1')) && !(await isRunning('S-2')))

      // crit 6: remover da fila do front devolve a Ready (agente pausado segura o pedido na fila).
      await seedRunnable(pid, 'Q-1', { title: 'Cancelar na fila' })
      await reloadBacklog(pid)
      resetFake({})
      await evaluate(`${STORE('agentControl')}.pause('vexa')`)
      await openModal('Q-1')
      await clickRun()
      await waitColumn('Q-1', 'In progress')
      await waitUntilTrue(async () => (await queueTexts()).length === 1, 'pedido na fila')
      check('crit 6: com o agente pausado o pedido fica na fila e o card em In progress (sem chamada ao agente)', callsOf('Vexa').length === 0 && (await columnOf('Q-1')) === 'In progress', { calls: callsOf('Vexa').length })
      const queued = (await queueTexts())[0]
      await evaluate(`${STORE('team')}.removeQueued(${queued.id})`)
      await waitColumn('Q-1', 'Ready')
      check('crit 6: remover o pedido da fila devolve o card a Ready com "Execução cancelada na fila."', (await activityOf('Q-1')).includes(CANCELLED_NOTE) && (await isRunning('Q-1')) === false, await activityOf('Q-1'))
      // pausado e depois retomado: o pedido volta a andar e termina sozinho.
      await seedRunnable(pid, 'Q-2', { title: 'Retomar depois' })
      await reloadBacklog(pid)
      await closeModal()
      await openModal('Q-2')
      await clickRun()
      await waitUntilTrue(async () => (await queueTexts()).length === 1, 'pedido na fila (Q-2)')
      check('forma de falha: agente pausado segura o card em In progress (não vira erro)', (await columnOf('Q-2')) === 'In progress' && callsOf('Vexa').length === 0)
      await evaluate(`${STORE('agentControl')}.resume('vexa')`)
      await waitColumn('Q-2', 'In review')
      check('forma de falha: ao retomar o agente o card termina em In review (não fica preso)', (await activityOf('Q-2')).includes(DONE_NOTE('Vexa')), await activityOf('Q-2'))
      await closeModal()

      // Pedido não vai para outro projeto por "#nome" no texto do item.
      await seedRunnable(pid, 'P-1', { title: 'Citar outro projeto', description: 'Veja também #Outro projeto e #outro-projeto.' })
      await reloadBacklog(pid)
      resetFake({})
      const selectedBefore = (await invoke('list_projects')).ok.find((entry) => entry.selected)?.id
      await openModal('P-1')
      await clickRun()
      await waitColumn('P-1', 'In review')
      check('forma de falha: "#nome" no texto do item não desvia o pedido (agente rodou na pasta do projeto do card)', callsOf('Vexa').length === 1 && norm(callsOf('Vexa')[0].cwd) === norm(rootA), callsOf('Vexa').map((entry) => entry.cwd))
      check('forma de falha: o projeto selecionado não mudou', (await invoke('list_projects')).ok.find((entry) => entry.selected)?.id === selectedBefore && selectedBefore === pid && other.id !== pid)
      await closeModal()

      // Agente ausente e texto do plano de origem: plano vinculado de outro item, sem agent → Ember.
      await seedRunnable(pid, 'O-1', { title: 'Origem do plano', proposal: 'Texto do plano de origem.', agent: 'vexa' })
      // O plano vinculado precisa estar revisado para rodar: REVIEWED_PLAN_META = 'proposta aceita' (useItemPlan.ts:27, desde 70395c9). Com outro meta, canRun é falso e nada é enviado.
      await seedRunnable(pid, 'O-2', { title: 'Usa plano alheio', proposal: null, agent: null, plan: { id: 'O-1', name: 'Origem do plano', meta: 'proposta aceita' } })
      await reloadBacklog(pid)
      resetFake({})
      await openModal('O-2')
      await clickRun()
      await waitColumn('O-2', 'In review')
      const ember = callsOf('Ember')
      check('forma de falha: plano vinculado de outro item sem agente: executa a Ember (padrão)', ember.length === 1 && callsOf('Vexa').length === 0, { ember: ember.length, vexa: callsOf('Vexa').length })
      check('forma de falha: o texto do plano vem do plano de origem', ember.length === 1 && instructionOf(ember[0]).includes('Plano:' + NL + 'Texto do plano de origem.'), ember[0] && instructionOf(ember[0]))
      check('forma de falha: a atividade cita a Ember', (await activityOf('O-2')).includes(SENT_NOTE('Ember')) && (await activityOf('O-2')).includes(DONE_NOTE('Ember')), await activityOf('O-2'))
      await closeModal()

      // Plano sem proposta e sem origem com texto: usa o nome do plano.
      await seedRunnable(pid, 'T-1', { title: 'Plano só com nome', proposal: null, agent: null, plan: { id: 'sem-origem', name: 'Nome do plano solto', meta: 'proposta aceita' } })
      await reloadBacklog(pid)
      resetFake({})
      await openModal('T-1')
      await clickRun()
      await waitColumn('T-1', 'In review')
      check('forma de falha: sem texto de plano, o pedido usa o nome do plano', callsOf('Ember').length === 1 && instructionOf(callsOf('Ember')[0]).includes('Plano:' + NL + 'Nome do plano solto'), callsOf('Ember')[0] && instructionOf(callsOf('Ember')[0]))
      await closeModal()

      // ---- Fila do agente (revisão da 54): pedido queued espera pelo evento request-settled ----
      // crit 8 + 9: agente ocupado por fluxo fora do drain (send_request direto), Rodar entra na fila do backend.
      await seedRunnable(pid, 'B-1', { title: 'Agente ocupado' })
      await reloadBacklog(pid)
      resetFake({ delayMs: QUEUE_DELAY_MS })
      const busyDirect = invoke('send_request', { text: 'ocupa o Vexa', to: 'vexa', projectId: pid })
      await waitUntilTrue(vexaBusy, 'Vexa ocupado')
      await openModal('B-1')
      await clickRun()
      await waitColumn('B-1', 'In progress')
      await waitUntilTrue(async () => (await activityOf('B-1')).includes(QUEUED_NOTE('Vexa')), 'atividade de fila')
      check('crit 8: agente ocupado: o card fica em In progress com a atividade "Vexa está ocupado; o pedido espera na fila dele."', (await columnOf('B-1')) === 'In progress' && (await activityOf('B-1')).includes(QUEUED_NOTE('Vexa')), await activityOf('B-1'))
      const chips = await moveChips()
      check('crit 9: com o card em execução os chips "Mover para" ficam desabilitados', chips !== null && chips.length > 0 && chips.every((chip) => chip.disabled), chips)
      check('crit 8: o botão Rodar fica desabilitado enquanto o pedido espera na fila', (await runButton())?.disabled === true, await runButton())
      await clickRun()
      await evaluate(`${STORE('runItem')}.run('B-1')`)
      await sleep(SETTLE_MS * 2)
      const runIdB = await runIdOf('Agente ocupado')
      check('crit 8: segundo clique e chamada direta a run() não enviam outro pedido (um só send_request com runId)', (await sends()).filter((entry) => entry.runId !== undefined && entry.text.includes('Agente ocupado')).length === 1 && runIdB !== undefined, await sends())
      await busyDirect
      await waitColumn('B-1', 'In review', 60000)
      const ranB = callsOf('Vexa').filter((entry) => instructionOf(entry).includes('Execute o item "Agente ocupado"'))
      check('crit 8: o pedido enfileirado roda depois, uma única vez, e o card termina em In review', ranB.length === 1, ranB.length)
      check('crit 8: atividades em ordem: enviada, fila, concluída (sem duplicar)', JSON.stringify(await activityOf('B-1')) === JSON.stringify([SENT_NOTE('Vexa'), QUEUED_NOTE('Vexa'), DONE_NOTE('Vexa')]), await activityOf('B-1'))
      await closeModal()

      // Corrida: o evento request-settled chega ANTES da resposta do comando (resposta 'queued' segura por HOLD_MS).
      await seedRunnable(pid, 'E-1', { title: 'Corrida do evento' })
      await reloadBacklog(pid)
      resetFake({ delayMs: SLOW_MS })
      const busyRace = invoke('send_request', { text: 'ocupa o Vexa (corrida)', to: 'vexa', projectId: pid })
      await waitUntilTrue(vexaBusy, 'Vexa ocupado (corrida)')
      await evaluate(`window.__hold = ${HOLD_MS}`)
      await openModal('E-1')
      await clickRun()
      await waitColumn('E-1', 'In review', 60000)
      const heldAt = Date.now()
      check('corrida: o evento terminou o card enquanto a resposta queued ainda estava retida', (await evaluate('window.__hold')) === 0 && (await columnOf('E-1')) === 'In review', await activityOf('E-1'))
      await busyRace
      await sleep(Math.max(0, HOLD_MS - (Date.now() - heldAt)) + SETTLE_MS * 3)
      check('corrida: evento antes da resposta: enviada+concluída apenas, sem nota de fila tardia e sem repetir', JSON.stringify(await activityOf('E-1')) === JSON.stringify([SENT_NOTE('Vexa'), DONE_NOTE('Vexa')]) && (await isRunning('E-1')) === false && callsOf('Vexa').filter((entry) => instructionOf(entry).includes('Corrida do evento')).length === 1, await activityOf('E-1'))
      const raceRun = await runIdOf('Corrida do evento')
      check('corrida: o runId foi enviado no comando', raceRun !== undefined, await sends())
      const errorsBefore = (await feedErrors()).length
      const boardSnapshot = () => evaluate(PLAIN(`${STORE('backlog')}.items.map((entry) => [entry.id, entry.column, entry.activity.length])`)).then(JSON.stringify)
      const snapshotBefore = await boardSnapshot()
      await emitSettled(raceRun, pid, 'failed')
      await sleep(SETTLE_MS * 2)
      check('runId repetido: um segundo evento com o mesmo runId é ignorado (coluna e atividades iguais, sem erro)', (await boardSnapshot()) === snapshotBefore && (await feedErrors()).length === errorsBefore, await activityOf('E-1'))
      await emitSettled(987654, pid, 'finished')
      await sleep(SETTLE_MS * 2)
      check('runId desconhecido: evento ignorado sem erro e sem mexer em nenhum card', (await boardSnapshot()) === snapshotBefore && (await feedErrors()).length === errorsBefore, await feedErrors())
      await closeModal()

      // Dois itens do mesmo agente, os dois na fila do backend: cada evento atualiza só o seu card.
      await seedRunnable(pid, 'F-A', { title: 'Fila A' })
      await seedRunnable(pid, 'F-B', { title: `${FAIL_MARK} Fila B` })
      await reloadBacklog(pid)
      resetFake({ delayMs: QUEUE_DELAY_MS, fail: { match: FAIL_MARK, text: FAIL_TEXT } })
      const busyTwo = invoke('send_request', { text: 'ocupa o Vexa de novo', to: 'vexa', projectId: pid })
      await waitUntilTrue(vexaBusy, 'Vexa ocupado (dois itens)')
      for (const id of ['F-A', 'F-B']) {
        await openModal(id)
        await clickRun()
        await waitUntilTrue(async () => (await activityOf(id)).includes(QUEUED_NOTE('Vexa')), `${id} na fila do backend`)
        await closeModal()
      }
      const runA = await runIdOf('Fila A')
      const runB = await runIdOf('Fila B')
      check('dois itens do mesmo agente: cada um tem o seu runId', runA !== undefined && runB !== undefined && runA !== runB, { runA, runB })
      await busyTwo
      await waitColumn('F-A', 'In review', 60000)
      await waitColumn('F-B', 'Ready', 60000)
      check('dois itens do mesmo agente: o sucesso vai só para F-A e a falha só para F-B', (await activityOf('F-A')).includes(DONE_NOTE('Vexa')) && !(await activityOf('F-A')).includes(FAILED_NOTE) && (await activityOf('F-B')).includes(FAILED_NOTE) && !(await activityOf('F-B')).includes(DONE_NOTE('Vexa')), [await activityOf('F-A'), await activityOf('F-B')])
      check('dois itens do mesmo agente: nenhum ficou marcado como em execução', !(await isRunning('F-A')) && !(await isRunning('F-B')))

      // Card movido por fora enquanto espera: o término só registra atividade.
      await seedRunnable(pid, 'I-1', { title: 'Movido por fora' })
      await reloadBacklog(pid)
      resetFake({ delayMs: SLOW_MS })
      await openModal('I-1')
      await clickRun()
      await waitColumn('I-1', 'In progress')
      await evaluate(`${STORE('backlog')}.moveTo('I-1', 'Ready')`)
      await closeModal()
      check('card movido por fora: o card está em Ready durante a execução (movido por caminho que a UI bloqueia)', (await columnOf('I-1')) === 'Ready')
      await waitUntilTrue(async () => (await activityOf('I-1')).includes(MOVED_NOTE('concluída')), 'término com card movido', 30000)
      check('card movido por fora: o término não muda a coluna e não registra "concluída por"', (await columnOf('I-1')) === 'Ready' && !(await activityOf('I-1')).includes(DONE_NOTE('Vexa')), await activityOf('I-1'))

      // Cancelamento só antes do envio: depois de enviado ao agente, removeQueued não faz nada.
      await seedRunnable(pid, 'C-1', { title: 'Cancelar depois de enviado' })
      await reloadBacklog(pid)
      resetFake({ delayMs: SLOW_MS })
      await openModal('C-1')
      await clickRun()
      await waitUntilTrue(async () => (await queueTexts()).length === 0 && (await vexaBusy()), 'pedido já enviado ao agente')
      const sentRun = await runIdOf('Cancelar depois de enviado')
      await evaluate(`${STORE('team')}.removeQueued(${sentRun})`)
      await sleep(SETTLE_MS * 2)
      check('cancelamento só antes do envio: removeQueued depois do envio não devolve o card a Ready', (await columnOf('C-1')) === 'In progress' && !(await activityOf('C-1')).includes(CANCELLED_NOTE), await activityOf('C-1'))
      await waitColumn('C-1', 'In review')
      check('cancelamento só antes do envio: a execução terminou normalmente, uma vez', callsOf('Vexa').filter((entry) => instructionOf(entry).includes('Cancelar depois de enviado')).length === 1 && (await activityOf('C-1')).includes(DONE_NOTE('Vexa')), await activityOf('C-1'))
      await closeModal()

      // Troca de projeto com o pedido na fila do backend; o mesmo id de item existe no outro projeto.
      await seedRunnable(pid, 'H-1', { title: 'Troca de projeto' })
      await invoke('save_backlog_item', { projectId: other.id, item: baseItem('H-1', { title: 'Mesmo id no outro projeto' }) })
      await reloadBacklog(pid)
      resetFake({ delayMs: QUEUE_DELAY_MS })
      const busySwitch = invoke('send_request', { text: 'ocupa o Vexa para trocar', to: 'vexa', projectId: pid })
      await waitUntilTrue(vexaBusy, 'Vexa ocupado (troca)')
      await openModal('H-1')
      await clickRun()
      await waitUntilTrue(async () => (await activityOf('H-1')).includes(QUEUED_NOTE('Vexa')), 'H-1 na fila do backend')
      await closeModal()
      await selectProject(other.id)
      await waitUntilTrue(async () => (await evaluate(`${STORE('backlog')}.loadedProjectId`)) === other.id, 'backlog do outro projeto carregado')
      check('troca de projeto: o H-1 do outro projeto não é tocado (coluna Backlog, sem atividade)', (await columnOf('H-1')) === 'Backlog' && (await activityOf('H-1')).length === 0, await activityOf('H-1'))
      await busySwitch
      await sleep(QUEUE_DELAY_MS * 2 + 2000)
      check('troca de projeto: depois do término o H-1 do outro projeto segue intacto (tela e banco)', (await columnOf('H-1')) === 'Backlog' && (await itemInDb(other.id, 'H-1'))?.column === 'Backlog' && ((await itemInDb(other.id, 'H-1')).activity ?? []).length === 0, await itemInDb(other.id, 'H-1'))
      await selectProject(pid)
      await waitUntilTrue(async () => (await evaluate(`${STORE('backlog')}.loadedProjectId`)) === pid, 'backlog do projeto original de volta')
      await waitUntilTrue(async () => ['In review', 'Ready'].includes(await columnOf('H-1')), 'H-1 sai de In progress ao voltar', 15000).catch(() => null)
      const returned = { coluna: await columnOf('H-1'), atividade: await activityOf('H-1') }
      check('troca de projeto: ao voltar, o card não fica preso em In progress e tem nota de término ou de interrupção', returned.coluna !== 'In progress' && returned.atividade.some((text) => text === DONE_NOTE('Vexa') || text === FAILED_NOTE || text === INTERRUPTED_NOTE), returned)
      check('troca de projeto: nenhuma execução marcada como em andamento', !(await isRunning('H-1')))


      // Stalled não conta como sucesso: tarefa de contagem em que o agente erra sempre.
      await seedRunnable(pid, 'ST-1', { title: 'conte até 3', agent: 'vexa' })
      await reloadBacklog(pid)
      resetFake({ faults: { Vexa: { 1: { wrong: 99 } }, Ember: { 1: { wrong: 99 } } } })
      await openModal('ST-1')
      await clickRun()
      await waitUntilTrue(async () => ['In review', 'Ready'].includes(await columnOf('ST-1')), 'fim da tarefa travada', 120000)
      const stalledColumn = await columnOf('ST-1')
      check('forma de falha: tarefa que trava (stalled) não conta como sucesso (card não vai a In review)', stalledColumn === 'Ready', { coluna: stalledColumn, atividade: await activityOf('ST-1'), chamadas: agentCalls().length })
      await closeModal()

      // Stalled do pedido enfileirado no backend vira failed no evento request-settled.
      await seedRunnable(pid, 'ST-2', { title: 'conte até 3', agent: 'vexa' })
      await reloadBacklog(pid)
      resetFake({ delayMs: SLOW_MS, faults: { Vexa: { 1: { wrong: 99 } }, Ember: { 1: { wrong: 99 } } } })
      const busyStall = invoke('send_request', { text: 'ocupa o Vexa (travada)', to: 'vexa', projectId: pid })
      await waitUntilTrue(vexaBusy, 'Vexa ocupado (travada)')
      await openModal('ST-2')
      await clickRun()
      await waitUntilTrue(async () => (await activityOf('ST-2')).includes(QUEUED_NOTE('Vexa')), 'ST-2 na fila do backend')
      await closeModal()
      await busyStall
      await waitUntilTrue(async () => ['In review', 'Ready'].includes(await columnOf('ST-2')), 'fim da tarefa travada enfileirada', 180000)
      check('stalled enfileirado: o evento chega como failed e o card vai a Ready (não a In review)', (await columnOf('ST-2')) === 'Ready' && (await activityOf('ST-2')).includes(FAILED_NOTE), { coluna: await columnOf('ST-2'), atividade: await activityOf('ST-2') })
      await closeModal()

      // Callback que lança erro: roda uma vez, vai ao feed e a fila segue sem novo gatilho.
      resetFake({ delayMs: 800 })
      const throwing = await evaluate(`(async () => {
        const team = ${STORE('team')}
        window.__settled = 0
        const sentA = await team.send('primeiro com callback que lança', 'vexa', { projectId: ${pid}, onSettled: () => { window.__settled += 1; throw new Error('boom do callback') } })
        const sentB = await team.send('segundo atrás do primeiro', 'vexa', { projectId: ${pid} })
        return { sentA, sentB }
      })()`)
      check('callback que lança: os dois pedidos entraram na fila', throwing.sentA === true && throwing.sentB === true, throwing)
      await waitUntilTrue(() => evaluate('window.__settled >= 1'), 'callback chamado')
      await waitUntilTrue(() => callsOf('Vexa').some((entry) => entry.message.includes('segundo atrás do primeiro')), 'pedido seguinte processado', 15000).catch(() => null)
      check('callback que lança: roda uma única vez', (await evaluate('window.__settled')) === 1, await evaluate('window.__settled'))
      check('callback que lança: o pedido seguinte da fila é processado sem novo gatilho', callsOf('Vexa').some((entry) => entry.message.includes('segundo atrás do primeiro')), await queueTexts())
      check('callback que lança: o erro vai ao feed e não vira rejeição não tratada', (await feedErrors()).some((message) => message.includes('boom do callback')) && (await evaluate('window.__rejections')).length === 0, { feed: await feedErrors(), rejeicoes: await evaluate('window.__rejections') })


      check('sem rejeições não tratadas no WebView durante a fase', (await evaluate('window.__rejections')).length === 0, await evaluate('window.__rejections'))
    } finally {
      deferRemoval(rootA, rootB)
    }
  },

  async 'recarga-a'() {
    const root = mkdtempSync(join(tmpdir(), 'vokia-e2e54r-recarga-'))
    writeFileSync(FIXTURE_FILE, JSON.stringify({ root }))
    const project = await addProject('Projeto Recarga', root)
    await selectProject(project.id)
    const pid = project.id
    await seedRunnable(pid, 'X-1', { title: 'Em execução', agent: 'ember' })
    await seedRunnable(pid, 'X-2', { title: 'Na fila do front', agent: 'ember' })
    await seedRunnable(pid, 'X-3', { title: 'Na fila do backend', agent: 'vexa' })
    await openBacklog(pid)
    resetFake({ delayMs: 60000 })
    void invoke('send_request', { text: 'ocupa o Vexa', to: 'vexa', projectId: pid })
    await waitUntilTrue(vexaBusy, 'Vexa ocupado')
    await openModal('X-3')
    await clickRun()
    await waitUntilTrue(async () => (await activityOf('X-3')).includes(QUEUED_NOTE('Vexa')), 'X-3 na fila do backend')
    await closeModal()
    await openModal('X-1')
    await clickRun()
    await closeModal()
    await openModal('X-2')
    await clickRun()
    await closeModal()
    await waitUntilTrue(async () => (await queueTexts()).length === 1, 'X-2 na fila do front')
    await sleep(SETTLE_MS * 3)
    const columns = await Promise.all(['X-1', 'X-2', 'X-3'].map(async (id) => (await itemInDb(pid, id))?.column))
    check('crit 7 (preparo): em execução, na fila do front e na fila do backend: os três estão em In progress no banco', columns.every((column) => column === 'In progress'), columns)
  },

  async 'recarga-b'() {
    const project = (await invoke('list_projects')).ok.find((entry) => entry.name === 'Projeto Recarga')
    await selectProject(project.id)
    resetFake({})
    await openBacklog(project.id)
    await waitUntilTrue(async () => (await Promise.all(['X-1', 'X-2', 'X-3'].map(columnOf))).every((column) => column === 'Ready'), 'os três voltam a Ready', 15000).catch(() => null)
    const after = await Promise.all(['X-1', 'X-2', 'X-3'].map(async (id) => ({ id, coluna: await columnOf(id), atividade: await activityOf(id) })))
    check('crit 7: ao reabrir o backlog, os três cards (em execução, fila do front, fila do backend) voltam a Ready', after.every((entry) => entry.coluna === 'Ready'), after)
    check('crit 7: cada um ganha uma única nota "Execução interrompida…"', after.every((entry) => entry.atividade.filter((text) => text === INTERRUPTED_NOTE).length === 1), after)
    await sleep(SETTLE_MS * 8)
    check('crit 7: nenhuma execução fantasma depois de reabrir (CLI falso não foi chamado)', agentCalls().length === 0, agentCalls().length)
    await reloadBacklog(project.id)
    await sleep(SETTLE_MS * 3)
    check('crit 7: recarregar de novo não repete a nota nem muda o estado (idempotente) e o banco tem Ready', (await Promise.all(['X-1', 'X-2', 'X-3'].map(async (id) => (await itemInDb(project.id, id)).column))).every((column) => column === 'Ready') && (await activityOf('X-1')).filter((text) => text === INTERRUPTED_NOTE).length === 1, await activityOf('X-1'))
    await openModal('X-1')
    check('crit 7: depois da reconciliação o Rodar volta a ficar habilitado', (await runButton())?.disabled === false, await runButton())
    await clickRun()
    await waitColumn('X-1', 'In review')
    check('crit 7: rodar de novo funciona e termina em In review (sem estado preso)', (await activityOf('X-1')).includes(DONE_NOTE('Ember')), await activityOf('X-1'))
    await closeModal()
  },

}

const POST = {
  rodar: removePendingRoots,
  'recarga-a': () => {},
  'recarga-b': () => {
    if (existsSync(FIXTURE_FILE)) rmSync(JSON.parse(readFileSync(FIXTURE_FILE, 'utf8')).root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') PRE[PHASE]?.()
else if (MODE === 'post') POST[PHASE]?.()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
