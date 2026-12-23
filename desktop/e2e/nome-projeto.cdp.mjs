// E2E do nome do projeto ativo no contexto dos agentes. Uso (via nome-projeto-rodar.sh): node e2e/nome-projeto.cdp.mjs <pre|run|post|report> <fase>
// fake: o CLI falso registra o papel de cada chamada (verificação determinística). real: claude real responde sobre o nome do projeto.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE] = process.argv.slice(2)
const PHASE = process.env.NOME_PROJETO_MODE
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? `e2e/evidencias-nome-projeto-${PHASE}`
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e53'
const POLL_MS = 250
const SETTLE_MS = 300
const QUIET_MS = 1500
const REAL_QUIET_MS = 4000
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 60000
const REAL_REQUEST_TIMEOUT_MS = 600000
const REAL_REPEATS = 3
const PROJECT_SYMBOL = 'folder'
const PROJECT_NAME = 'Teste'
const RENAMED_PROJECT_NAME = 'Teste Renomeado'
const OTHER_PROJECT_NAME = 'Ação "Beta" ç'
const PRODUCT_NAME = 'Vokia'
const REPO_ROOT = join(import.meta.dirname, '..', '..')
const UNKNOWN_PROJECT_ID = 9999
const GONE_PROJECT_NAME = 'Pasta apagada'
const INTERPRETER_PREFIX = 'You extract a task definition'
const STORE_JS = STORE('team')
const PROJECTS_STORE_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects')`
const DECISIONS_STORE_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('decisions')`
const INPUT_EL = `document.querySelector('form input[role="combobox"]')`
const DECISION_TITLE = 'Aprovar o plano'
const DECISION_REPLY = `Preciso de você.
#decisao aprovacao|${DECISION_TITLE}|detalhe|`
const DELEGATION_SCRIPT = ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.']
const NAME_QUESTION = 'em que projeto estamos? Responda só com o nome do projeto entre aspas.'
const REPEAT_QUESTION = 'repita o nome do projeto entre aspas'
const GREETING = 'oi'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-nome-projeto-${PHASE}.md`,
  title: `Nome do projeto ativo no contexto dos agentes (${PHASE})`,
  scriptName: 'nome-projeto.cdp.mjs',
  runCommand: `cd desktop && bash e2e/nome-projeto-rodar.sh ${PHASE}`,
})
const { check, resetDataDir } = kit
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')
const TRANSCRIPT_FILE = join(OUT_DIR, `respostas-${PHASE}.jsonl`)

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const snapshot = () => evaluate(`(() => { const team = ${STORE_JS}; return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states } } })()`)
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message')
const isInterpreter = (entry) => entry.role.startsWith(INTERPRETER_PREFIX)
const quietMs = () => (PHASE === 'real' ? REAL_QUIET_MS : QUIET_MS)
const requestTimeout = () => (PHASE === 'real' ? REAL_REQUEST_TIMEOUT_MS : REQUEST_TIMEOUT_MS)
const contextPhrase = (name, path) => `O projeto em contexto se chama "${name}" e fica na pasta ${path}.`
const withoutPath = (role, path) => role.replaceAll(path, '')

function readLog() {
  if (!existsSync(LOG_FILE)) return []
  return readFileSync(LOG_FILE, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
}

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(LOG_FILE, '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

const agentCalls = () => readLog().filter((entry) => !isInterpreter(entry))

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
  throw new Error(`tempo esgotado: ${description} | ${JSON.stringify(snap)}`)
}

const answered = (snap, before) => snap.feed.length > before + 1
const failed = (snap, before) => errorsOf(snap.feed.slice(before)).length > 0

async function submit(text, done) {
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
  await evaluate(`${PROJECTS_STORE_JS}.load()`)
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

async function ask(scenario, text) {
  const feed = await submit(text, answered)
  const reply = messagesOf(feed).filter((entry) => entry.from !== 'user').at(-1)?.text ?? ''
  writeFileSync(TRANSCRIPT_FILE, `${JSON.stringify({ scenario, question: text, reply, errors: errorsOf(feed) })}\n`, { flag: 'a' })
  return { feed, reply }
}

function checkRole(entry, label, project) {
  const role = entry.role
  check(`${label}: o papel traz a frase do projeto "${project.name}" com a pasta salva`, role.includes(contextPhrase(project.name.trim(), project.path)), role.slice(-400))
  check(`${label}: o papel não reintroduz o nome do produto fora do caminho`, !withoutPath(role, project.path).includes(PRODUCT_NAME), withoutPath(role, project.path).slice(-400))
}

const RUN = {
  async fake() {
    const base = await addProject(PROJECT_NAME, REPO_ROOT)
    const otherFolder = mkdtempSync(join(tmpdir(), 'vokia-e2e53-'))
    try {
      const other = await addProject(OTHER_PROJECT_NAME, otherFolder)
      const goneFolder = mkdtempSync(join(tmpdir(), 'vokia-e2e53-gone-'))
      const gone = await addProject(GONE_PROJECT_NAME, goneFolder)
      rmSync(goneFolder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
      await selectProject(gone.id)
      resetFake({})
      const noFolder = await submit('@ember oi', failed)
      check('F5 pasta apagada: só o erro "A pasta … não existe." aparece no feed', JSON.stringify(noFolder.map((e) => (e.type === 'error' ? e.message : e.type))) === JSON.stringify([`A pasta ${gone.path} não existe.`]), noFolder)
      check('F5 pasta apagada: nenhum processo claude iniciado', readLog().length === 0, readLog().length)
      const unknown = await invoke('send_request', { text: '@ember oi', to: 'ember', projectId: UNKNOWN_PROJECT_ID })
      await waitFor((snap) => errorsOf(snap.feed).some((message) => message.includes(String(UNKNOWN_PROJECT_ID))), 'erro do projeto inexistente no feed', REQUEST_TIMEOUT_MS)
      check('F5 projeto inexistente: o erro chega ao feed e nenhum processo claude inicia', unknown.err === undefined && readLog().length === 0, { unknown, calls: readLog().length })

      await selectProject(base.id)
      for (const agent of ['ember', 'vexa']) {
        resetFake({})
        await submit(`@${agent} em que projeto estamos?`, answered)
        const calls = agentCalls()
        check(`F1 ${agent}: exatamente uma chamada de agente`, calls.length === 1, calls.length)
        if (calls[0]) checkRole(calls[0], `F1 ${agent}`, base)
      }

      await selectProject(other.id)
      resetFake({})
      await submit('@vexa oi', answered)
      const otherCall = agentCalls()[0]
      if (otherCall) {
        checkRole(otherCall, 'F2/F6 projeto com aspas e acentos', other)
        check('F2: sem vazamento do nome do projeto anterior', !otherCall.role.includes(`"${PROJECT_NAME}"`), otherCall.role.slice(-300))
        check('F6: a mensagem do pedido chegou inteira à CLI', otherCall.message.includes('oi'), otherCall.message)
      } else check('F2/F6: chamada do agente registrada', false, readLog())

      await selectProject(base.id)
      resetFake({})
      await submit('@ember oi', answered)
      const backCall = agentCalls()[0]
      if (backCall) {
        check('F3: ao voltar para "Teste", o papel cita "Teste" e não o outro projeto', backCall.role.includes(contextPhrase(PROJECT_NAME, base.path)) && !backCall.role.includes(OTHER_PROJECT_NAME), backCall.role.slice(-300))
      } else check('F3: chamada do agente registrada', false, readLog())

      resetFake({ script: DELEGATION_SCRIPT })
      const delegated = await submit('@ember peça um resumo ao vexa', (snap, before) => messagesOf(snap.feed.slice(before)).length >= 3)
      const delegatedCalls = agentCalls()
      const speakers = delegatedCalls.map((entry) => /^You are (\w+),/.exec(entry.role)?.[1])
      check('F7 delegação: Ember e depois Vexa foram chamados', speakers.includes('Ember') && speakers.includes('Vexa'), speakers)
      delegatedCalls.forEach((entry, index) => checkRole(entry, `F7 delegação chamada ${index + 1}`, base))
      check('F7 delegação: sem erro no feed', errorsOf(delegated).length === 0, errorsOf(delegated))
      const renamed = await invoke('update_project', { id: base.id, input: { name: RENAMED_PROJECT_NAME, symbol: PROJECT_SYMBOL, description: '' } })
      check('F4: update_project renomeou o projeto', renamed.ok?.name === RENAMED_PROJECT_NAME, renamed)
      await evaluate(`${PROJECTS_STORE_JS}.load()`)
      const cleared = await invoke('clear_conversation', { projectId: base.id })
      check('F4: clear_conversation encerra as sessões do projeto (nova sessão)', cleared.err === undefined, cleared)
      resetFake({})
      await submit('@vexa oi', answered)
      const renamedCall = agentCalls()[0]
      if (renamedCall) {
        check('F4: após renomear, o papel usa o nome novo e não o antigo', renamedCall.role.includes(contextPhrase(RENAMED_PROJECT_NAME, base.path)) && !renamedCall.role.includes(`"${PROJECT_NAME}"`), renamedCall.role.slice(-300))
      } else check('F4: chamada do agente registrada', false, readLog())

      resetFake({ script: [DECISION_REPLY] })
      const feedBefore = (await snapshot()).feed.length
      const sentDecision = await invoke('send_request', { text: '@ember preciso aprovar o plano', to: 'ember', projectId: base.id })
      const card = await waitUntil(() => evaluate(`${DECISIONS_STORE_JS}.pending[0]?.title ?? null`), REQUEST_TIMEOUT_MS)
      check('F7 #decisao: o pedido gera um cartão com o título da decisão', sentDecision.err === undefined && card === DECISION_TITLE, { sentDecision, card })
      await waitFor((snap) => allIdle(snap) || snap.states.ember === 'waiting', 'agentes assentados após a decisão', REQUEST_TIMEOUT_MS)
      check('F7 #decisao: sem erro no feed', errorsOf((await snapshot()).feed.slice(feedBefore)).length === 0, errorsOf((await snapshot()).feed.slice(feedBefore)))
    } finally {
      rmSync(otherFolder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
    }
  },

  async real() {
    const base = await addProject(PROJECT_NAME, REPO_ROOT)
    await selectProject(base.id)
    resetFake({})
    for (const agent of ['ember', 'vexa']) {
      const greeting = await ask(`F1 ${agent} saudação`, `@${agent} ${GREETING}`)
      checkReply(`F1 ${agent} saudação`, greeting, false)
      for (const question of [NAME_QUESTION, REPEAT_QUESTION]) {
        for (let attempt = 1; attempt <= REAL_REPEATS; attempt++) {
          const label = `F1 ${agent} "${question.slice(0, 30)}" tentativa ${attempt}`
          checkReply(label, await ask(label, `@${agent} ${question}`), true)
        }
      }
    }
    const roles = agentCalls().map((entry) => entry.role)
    check('F1 real: todo papel enviado traz a frase do projeto "Teste"', roles.length > 0 && roles.every((role) => role.includes(contextPhrase(PROJECT_NAME, base.path))), roles.length)
  },
}

function checkReply(label, { reply, feed }, mustNameProject) {
  check(`${label}: sem erro no feed`, errorsOf(feed).length === 0, errorsOf(feed))
  if (mustNameProject) check(`${label}: cita "${PROJECT_NAME}" e não "${PRODUCT_NAME}"`, reply.includes(PROJECT_NAME) && !reply.includes(PRODUCT_NAME), reply.slice(0, 300))
  const proposesRename = /renome/i.test(reply) || new RegExp(`projeto\\s+["“]?${PRODUCT_NAME}`, 'i').test(reply)
  check(`${label}: não propõe renomear nem chama o projeto de ${PRODUCT_NAME}`, !proposesRename, reply.slice(0, 300))
}

function checkProduct() {
  const conf = JSON.parse(readFileSync(join(REPO_ROOT, 'desktop/src-tauri/tauri.conf.json'), 'utf8'))
  check('F8 produto: productName e título da janela em tauri.conf.json continuam "Vokia"', conf.productName === PRODUCT_NAME && conf.app?.windows?.[0]?.title === PRODUCT_NAME, { productName: conf.productName, title: conf.app?.windows?.[0]?.title })
  const tray = readFileSync(join(REPO_ROOT, 'desktop/src-tauri/src/shell/tray.rs'), 'utf8')
  check('F8 produto: bandeja continua com "Vokia" (tooltip e "Abrir Vokia")', tray.includes('"Vokia"') && tray.includes('"Abrir Vokia"'), 'tray.rs')
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
    checkProduct()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
