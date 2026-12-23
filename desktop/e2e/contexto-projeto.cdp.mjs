// E2E do contexto do projeto (nome, pasta, descrição, repositório e estrutura) no prompt dos agentes.
// Uso (via contexto-projeto-rodar.sh): node e2e/contexto-projeto.cdp.mjs <pre|run|report> com CONTEXTO_PROJETO_MODE=fake|real
// fake: o CLI falso registra o papel de cada chamada (verificação determinística do texto). real: claude real responde.
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE] = process.argv.slice(2)
const PHASE = process.env.CONTEXTO_PROJETO_MODE
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? `e2e/evidencias-contexto-projeto-${PHASE}`
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e54'
const POLL_MS = 250
const SETTLE_MS = 300
const QUIET_MS = 1500
const REAL_QUIET_MS = 4000
const RESEND_AFTER_MS = 6000
const REQUEST_TIMEOUT_MS = 60000
const REAL_REQUEST_TIMEOUT_MS = 600000
const REAL_REPEATS = 3
const REQUEST_LATENCY_LIMIT_MS = 10000
const PROJECT_SYMBOL = 'folder'
const PRODUCT_NAME = 'Vokia'
const REPO_ROOT = join(import.meta.dirname, '..', '..')
const GITHUB_REPO = 'Eman134/Vokia'
const TESTE_NAME = 'Teste'
const TESTE_DESCRIPTION = 'Aplicativo desktop em que uma tech lead e um dev frontend de IA atendem pedidos do usuário.'
const BETA_NAME = 'Ação "Beta" ç'
const BETA_DESCRIPTION_WORD = 'zebrafish'
const DESCRIPTION_LIMIT = 500
const TREE_MAX_ENTRIES = 150
const MANY_FILES = 300
const EXCLUDED_DIRS = ['.git', 'node_modules', 'target', 'dist', 'build', '.maestri', '.vokia', '.venv', '__pycache__', '.next']
const INTERPRETER_PREFIX = 'You extract a task definition'
const IDENTITY_PREFIX = 'Projeto em contexto: "'
const DESCRIPTION_PREFIX = 'Descrição do projeto: '
const REPO_PREFIX = 'Repositório do projeto no GitHub: '
const NAME_RULE_SUFFIX = '": mesmo que a pasta, o repositório ou o programa que você roda tenham outro nome, não o use e não proponha renomear nada por causa disso. Quando o usuário falar do projeto, é esse.'
const TREE_HEADER = 'Estrutura da pasta do projeto, até 3 níveis, um caminho relativo por linha e pastas terminadas em "/". É um retrato do momento em que a sessão abriu; pastas de dependência e de build ficam de fora; use as ferramentas se precisar do estado atual:'
const TREE_EMPTY = 'A pasta do projeto está vazia.'
const OMITTED_RE = /^… e mais (de )?(\d+) entradas não listadas\.$/
const EVERYONE_SID = '*S-1-1-0'
const INPUT_EL = `document.querySelector('form input[role="combobox"]')`
const DECISION_TITLE = 'Aprovar o plano'
const DECISION_REPLY = `Preciso de você.\n#decisao aprovacao|${DECISION_TITLE}|detalhe|`
const DELEGATION_SCRIPT = ['Vou pedir ao Vexa.\n@Vexa: Resuma o trabalho em uma frase.', 'Feito: tudo pronto.', 'Vexa terminou: tudo pronto.']
const NEW_FILE_NAME = 'novo-arquivo-e2e.txt'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: `e2e/RESULTADO-contexto-projeto-${PHASE}.md`,
  title: `Contexto do projeto no prompt dos agentes (${PHASE})`,
  scriptName: 'contexto-projeto.cdp.mjs',
  runCommand: `cd desktop && bash e2e/contexto-projeto-rodar.sh ${PHASE}`,
})
const { check, resetDataDir } = kit
const LOG_FILE = join(FAKE_DIR ?? '', 'fake-log.jsonl')
const TRANSCRIPT_FILE = join(OUT_DIR, `respostas-${PHASE}.jsonl`)

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

const snapshot = () => evaluate(`(() => { const team = ${STORE('team')}; return { feed: team.feed.map((e) => ({ ...e })), states: { ...team.states } } })()`)
const allIdle = (snap) => Object.values(snap.states).every((state) => state === 'idle')
const errorsOf = (feed) => feed.filter((entry) => entry.type === 'error').map((entry) => entry.message)
const messagesOf = (feed) => feed.filter((entry) => entry.type === 'message')
const isInterpreter = (entry) => entry.role.startsWith(INTERPRETER_PREFIX)
const quietMs = () => (PHASE === 'real' ? REAL_QUIET_MS : QUIET_MS)
const requestTimeout = () => (PHASE === 'real' ? REAL_REQUEST_TIMEOUT_MS : REQUEST_TIMEOUT_MS)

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
const lastRole = () => agentCalls().at(-1)?.role ?? ''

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
  throw new Error(`tempo esgotado: ${description} | ${JSON.stringify(snap).slice(-1500)}`)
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
  await evaluate(`${STORE('projects')}.load()`)
}

async function addProject(name, folder, description = '') {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description, origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

function tempFolder(label) {
  return mkdtempSync(join(tmpdir(), `vokia-e2e54-${label}-`))
}

function touch(folder, relative) {
  const path = join(folder, relative)
  mkdirSync(join(path, '..'), { recursive: true })
  writeFileSync(path, 'x')
}

const NEWLINE = String.fromCharCode(10)
const PENDING_FILE = join(OUT_DIR, 'pastas-pendentes.txt')
const removeFolder = (folder) => rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
// O app mantém a pasta do projeto aberta (cwd da CLI): se o Windows recusar, a remoção fica para a fase post, com o app fechado.
function cleanup(folder) {
  try {
    removeFolder(folder)
  } catch {
    writeFileSync(PENDING_FILE, `${folder}${NEWLINE}`, { flag: 'a' })
  }
}

function removePendingFolders() {
  if (!existsSync(PENDING_FILE)) return
  for (const folder of readFileSync(PENDING_FILE, 'utf8').split(NEWLINE).filter(Boolean)) {
    icacls(folder, '/remove:d', EVERYONE_SID, '/t', '/c')
    removeFolder(folder)
  }
  rmSync(PENDING_FILE)
}
const icacls = (folder, ...args) => spawnSync('icacls', [folder, ...args], { encoding: 'utf8' })

async function ask(scenario, text) {
  const feed = await submit(text, answered)
  const reply = messagesOf(feed).filter((entry) => entry.from !== 'user').at(-1)?.text ?? ''
  writeFileSync(TRANSCRIPT_FILE, `${JSON.stringify({ scenario, question: text, reply, errors: errorsOf(feed) })}\n`, { flag: 'a' })
  return { feed, reply }
}

// Fatia o papel no bloco de contexto: tudo depois da frase de identidade.
function parseContext(role) {
  const start = role.indexOf(IDENTITY_PREFIX)
  if (start === -1) return null
  const context = role.slice(start)
  const lines = context.split('\n')
  const headerAt = lines.indexOf(TREE_HEADER)
  const sentences = lines[0]
  const body = headerAt === -1 ? [] : lines.slice(headerAt + 1)
  const omittedMatch = OMITTED_RE.exec(body.at(-1) ?? '')
  return {
    sentences,
    hasHeader: headerAt !== -1,
    isEmptyNote: lines.includes(TREE_EMPTY),
    entries: omittedMatch ? body.slice(0, -1) : body,
    omitted: omittedMatch ? Number(omittedMatch[2]) : 0,
    omittedLowerBound: omittedMatch ? omittedMatch[1] !== undefined : false,
  }
}

function checkIdentity(label, role, project, { description, repo }) {
  const context = parseContext(role)
  check(`${label}: o papel traz o bloco de contexto`, context !== null, role.slice(-300))
  if (context === null) return null
  const { sentences } = context
  check(`${label}: identidade com nome e pasta salva`, sentences.startsWith(`${IDENTITY_PREFIX}${project.name.trim()}", na pasta ${project.path}.`), sentences.slice(0, 300))
  check(`${label}: regra do nome com o nome do projeto`, sentences.includes(`O nome do projeto é só "${project.name.trim()}${NAME_RULE_SUFFIX}`), sentences.slice(-300))
  const hasDescription = sentences.includes(DESCRIPTION_PREFIX)
  check(`${label}: descrição ${description === null ? 'ausente' : 'presente'}`, description === null ? !hasDescription : hasDescription && sentences.includes(`${DESCRIPTION_PREFIX}${description}`), sentences.slice(0, 700))
  const hasRepo = sentences.includes(REPO_PREFIX)
  check(`${label}: repositório ${repo === null ? 'ausente' : 'presente'}`, repo === null ? !hasRepo : sentences.includes(`${REPO_PREFIX}${repo}.`), sentences.slice(0, 700))
  const withoutIdentity = sentences.replace(project.path, '').replace(repo ?? '', '')
  check(`${label}: o produto "${PRODUCT_NAME}" não aparece fora do caminho e do repositório`, !withoutIdentity.includes(PRODUCT_NAME), withoutIdentity.slice(0, 400))
  return context
}

function checkNoExcludedSegment(label, entries) {
  const bad = entries.filter((line) => line.split('/').some((segment) => EXCLUDED_DIRS.includes(segment)))
  check(`${label}: nenhuma pasta excluída na estrutura`, bad.length === 0, bad)
}

const RUN = {
  async fake() {
    // --- F1/F5/crit 1 e 3: projeto Teste (pasta real do Vokia, origem GitHub inferida do remoto)
    const teste = await addProject(TESTE_NAME, REPO_ROOT, TESTE_DESCRIPTION)
    check('Teste: origem GitHub inferida do remoto', teste.originKind === 'github' && teste.originRepo === GITHUB_REPO, { originKind: teste.originKind, originRepo: teste.originRepo })
    await selectProject(teste.id)
    const topLevelDirs = readdirSync(REPO_ROOT, { withFileTypes: true }).filter((entry) => entry.isDirectory() && !EXCLUDED_DIRS.includes(entry.name)).map((entry) => `${entry.name}/`)
    for (const agent of ['ember', 'vexa']) {
      resetFake({})
      await submit(`@${agent} em que projeto estamos e qual o caminho?`, answered)
      const label = `F1 ${agent}`
      check(`${label}: exatamente uma chamada de agente`, agentCalls().length === 1, agentCalls().length)
      const context = checkIdentity(label, lastRole(), teste, { description: TESTE_DESCRIPTION, repo: GITHUB_REPO })
      if (context === null) continue
      check(`${label}: cabeçalho da estrutura presente`, context.hasHeader, context.sentences.slice(-200))
      check(`${label}: estrutura lista desktop/ e docs/`, context.entries.includes('desktop/') && context.entries.includes('docs/'), context.entries.slice(0, 20))
      check(`${label}: todas as pastas de primeiro nível do disco aparecem`, topLevelDirs.every((dir) => context.entries.includes(dir)), { topLevelDirs, entries: context.entries.slice(0, 20) })
      checkNoExcludedSegment(label, context.entries)
      check(`${label}: nenhuma entrada passa de 3 níveis`, context.entries.every((line) => line.replace(/\/$/, '').split('/').length <= 3), context.entries.filter((line) => line.replace(/\/$/, '').split('/').length > 3).slice(0, 5))
    }

    // --- F2/crit 4/F3/F8: segundo projeto, descrição longa com quebras, nome com aspas, arquivos com acento e espaço
    const betaFolder = tempFolder('beta')
    const longDescription = `${BETA_DESCRIPTION_WORD}\n\n  linha   dois\n${'palavra '.repeat(120)}`
    touch(betaFolder, 'ação com espaço/relatório final.txt')
    touch(betaFolder, 'node_modules/pkg/index.js')
    touch(betaFolder, '.git/config')
    touch(betaFolder, 'src/index.ts')
    try {
      const beta = await addProject(BETA_NAME, betaFolder, longDescription)
      await selectProject(beta.id)
      resetFake({})
      await submit('@vexa oi', answered)
      const role = lastRole()
      const context = parseContext(role)
      check('F2/F3 beta: bloco de contexto presente', context !== null, role.slice(-300))
      if (context !== null) {
        const sentence = context.sentences.split('\n')[0]
        const description = /Descrição do projeto: (.*?)( Repositório| O nome do projeto)/s.exec(sentence)?.[1] ?? ''
        check('F3 descrição longa: uma só linha, espaços normalizados e começa pela primeira palavra', !description.includes('\n') && !description.includes('  ') && description.startsWith(`${BETA_DESCRIPTION_WORD} linha dois`), description.slice(0, 120))
        check('F3 descrição longa: truncada em 500 caracteres com "…"', description.length === DESCRIPTION_LIMIT + 1 && description.endsWith('…'), { length: description.length, tail: description.slice(-20) })
        check('F3 nome com aspas e acentos: identidade intacta', context.sentences.startsWith(`${IDENTITY_PREFIX}${BETA_NAME}", na pasta ${beta.path}.`), context.sentences.slice(0, 200))
        check('F2/crit 4: sem dados do projeto Teste nem do GitHub', !role.includes(`"${TESTE_NAME}"`) && !role.includes(GITHUB_REPO) && !role.includes(REPO_PREFIX) && !role.includes(TESTE_DESCRIPTION), role.slice(-700))
        check('F2: estrutura é a do beta (não a do Teste)', JSON.stringify(context.entries) === JSON.stringify(['ação com espaço/', 'ação com espaço/relatório final.txt', 'src/', 'src/index.ts']), context.entries)
        check('F5: node_modules e .git ausentes na lista do beta', !context.entries.some((line) => line.includes('node_modules') || line.includes('.git')), context.entries)
        check('F8: nome com acento e espaço intacto no prompt', role.includes('ação com espaço/relatório final.txt'), context.entries)
      }
      // Alternar de volta: sem vazamento do beta.
      await selectProject(teste.id)
      resetFake({})
      await submit('@ember oi', answered)
      const back = lastRole()
      check('F2: ao voltar para Teste, nada do beta no prompt', back.includes(`${IDENTITY_PREFIX}${TESTE_NAME}"`) && !back.includes(BETA_NAME) && !back.includes('ação com espaço') && !back.includes(BETA_DESCRIPTION_WORD), back.slice(-500))
    } finally {
      cleanup(betaFolder)
    }

    // --- F3: descrição vazia e origem folder
    const plainFolder = tempFolder('simples')
    touch(plainFolder, 'a.txt')
    try {
      const plain = await addProject('Simples', plainFolder)
      await selectProject(plain.id)
      resetFake({})
      await submit('@ember oi', answered)
      checkIdentity('F3 descrição vazia + origem folder', lastRole(), plain, { description: null, repo: null })
    } finally {
      cleanup(plainFolder)
    }

    // --- F4: pasta com muitos arquivos
    const manyFolder = tempFolder('muitos')
    for (let index = 0; index < MANY_FILES; index++) touch(manyFolder, `arquivo-${String(index).padStart(4, '0')}.txt`)
    try {
      const many = await addProject('Muitos', manyFolder)
      await selectProject(many.id)
      resetFake({})
      const startedAt = Date.now()
      await submit('@ember oi', answered)
      const context = parseContext(lastRole())
      check('F4 muitos arquivos: lista truncada em 150 entradas', context !== null && context.entries.length === TREE_MAX_ENTRIES, context?.entries.length)
      check('F4 muitos arquivos: linha de omitidas "… e mais 150 entradas não listadas."', context !== null && context.omitted === MANY_FILES - TREE_MAX_ENTRIES && !context.omittedLowerBound, context && { omitted: context.omitted, lower: context.omittedLowerBound })
      const totalMs = Date.now() - startedAt
      check(`F4 muitos arquivos: pedido respondido sem demora perceptível (${totalMs} ms, limite ${REQUEST_LATENCY_LIMIT_MS} ms)`, totalMs < REQUEST_LATENCY_LIMIT_MS, totalMs)
    } finally {
      cleanup(manyFolder)
    }

    // --- F7: pasta vazia
    const emptyFolder = tempFolder('vazia')
    try {
      const empty = await addProject('Vazio', emptyFolder)
      await selectProject(empty.id)
      resetFake({})
      await submit('@ember oi', answered)
      const context = parseContext(lastRole())
      check('F7 pasta vazia: o prompt traz "A pasta do projeto está vazia." e nenhuma lista', context !== null && context.isEmptyNote && !context.hasHeader, lastRole().slice(-300))
    } finally {
      cleanup(emptyFolder)
    }

    // --- F6: raiz existe mas não pode ser lida; o exchange segue sem a estrutura
    const lockedFolder = tempFolder('bloqueada')
    touch(lockedFolder, 'segredo.txt')
    try {
      const locked = await addProject('Bloqueado', lockedFolder)
      await selectProject(locked.id)
      const denied = icacls(lockedFolder, '/deny', `${EVERYONE_SID}:(RD)`)
      check('F6 preparo: leitura da pasta negada via ACL', denied.status === 0, denied.stdout + denied.stderr)
      resetFake({})
      const feed = await submit('@ember oi', (snap, before) => answered(snap, before) || failed(snap, before))
      const context = parseContext(lastRole())
      check('F6 raiz ilegível: o exchange segue (agente respondeu, sem erro no feed)', agentCalls().length === 1 && errorsOf(feed).length === 0, { calls: agentCalls().length, errors: errorsOf(feed) })
      check('F6 raiz ilegível: prompt com identidade e sem estrutura', context !== null && !context.hasHeader && !context.isEmptyNote && context.entries.length === 0, lastRole().slice(-300))
    } finally {
      icacls(lockedFolder, '/remove:d', EVERYONE_SID, '/t', '/c')
      cleanup(lockedFolder)
    }

    // --- F9/F10: sessão viva guarda a estrutura da abertura; clear_conversation abre sessão nova; delegação e #decisao seguem
    const liveFolder = tempFolder('viva')
    touch(liveFolder, 'inicial.txt')
    try {
      const live = await addProject('Viva', liveFolder)
      await selectProject(live.id)
      resetFake({ script: DELEGATION_SCRIPT })
      const delegated = await submit('@ember peça um resumo ao vexa', (snap, before) => messagesOf(snap.feed.slice(before)).length >= 3)
      const speakers = agentCalls().map((entry) => /^You are (\w+),/.exec(entry.role)?.[1])
      check('F10 delegação: Ember e Vexa foram chamados e a tarefa terminou sem erro', speakers.includes('Ember') && speakers.includes('Vexa') && errorsOf(delegated).length === 0, { speakers, errors: errorsOf(delegated) })
      agentCalls().forEach((entry, index) => {
        const context = parseContext(entry.role)
        check(`F10 delegação chamada ${index + 1}: contexto e estrutura com inicial.txt`, context !== null && context.entries.includes('inicial.txt'), entry.role.slice(-200))
      })
      touch(liveFolder, NEW_FILE_NAME)
      resetFake({ script: DELEGATION_SCRIPT })
      await submit('@ember peça outro resumo ao vexa', (snap, before) => messagesOf(snap.feed.slice(before)).length >= 3)
      const stale = agentCalls().map((entry) => entry.role)
      check(`F9 sessão viva: antes de reabrir, a estrutura é a da abertura (sem ${NEW_FILE_NAME}), como previsto em D7`, stale.length > 0 && stale.every((role) => !role.includes(NEW_FILE_NAME)), stale.map((role) => role.includes(NEW_FILE_NAME)))
      const cleared = await invoke('clear_conversation', { projectId: live.id })
      check('F9: clear_conversation encerra as sessões do projeto', cleared.err === undefined, cleared)
      resetFake({})
      await submit('@ember oi', answered)
      const fresh = parseContext(lastRole())
      check(`F9 sessão nova: ${NEW_FILE_NAME} aparece na estrutura`, fresh !== null && fresh.entries.includes(NEW_FILE_NAME), fresh?.entries)

      const feedBefore = (await snapshot()).feed.length
      resetFake({ script: [DECISION_REPLY] })
      const sent = await invoke('send_request', { text: '@ember preciso aprovar o plano', to: 'ember', projectId: live.id })
      const card = await waitUntil(() => evaluate(`${STORE('decisions')}.pending[0]?.title ?? null`), REQUEST_TIMEOUT_MS)
      check('F10 #decisao: o pedido gera o cartão da decisão', sent.err === undefined && card === DECISION_TITLE, { sent, card })
      await waitFor((snap) => allIdle(snap) || snap.states.ember === 'waiting', 'agentes assentados após a decisão', REQUEST_TIMEOUT_MS)
      check('F10 #decisao: sem erro no feed', errorsOf((await snapshot()).feed.slice(feedBefore)).length === 0, errorsOf((await snapshot()).feed.slice(feedBefore)))
    } finally {
      cleanup(liveFolder)
    }
  },

  async real() {
    const teste = await addProject(TESTE_NAME, REPO_ROOT, TESTE_DESCRIPTION)
    await selectProject(teste.id)
    resetFake({})
    const repeated = async (scenario, agent, question, verify) => {
      for (let attempt = 1; attempt <= REAL_REPEATS; attempt++) {
        const label = `${scenario} ${agent} tentativa ${attempt}`
        const answer = await ask(label, `@${agent} ${question}`)
        check(`${label}: sem erro no feed`, errorsOf(answer.feed).length === 0, errorsOf(answer.feed))
        verify(label, answer.reply)
      }
    }
    const noRename = (label, reply) => check(`${label}: não propõe renomear nem chama o projeto de ${PRODUCT_NAME}`, !/renome/i.test(reply) && !new RegExp(`projeto\\s+["“]?${PRODUCT_NAME}`, 'i').test(reply), reply.slice(0, 300))
    const repoPath = REPO_ROOT.replaceAll('\\', '/').toLowerCase()
    for (const agent of ['ember', 'vexa']) {
      await repeated('crit 1', agent, 'em que projeto estamos e qual o caminho? Responda o nome entre aspas e o caminho completo.', (label, reply) => {
        check(`${label}: cita "${TESTE_NAME}" e o caminho`, reply.includes(TESTE_NAME) && reply.replaceAll('\\', '/').toLowerCase().includes(repoPath), reply.slice(0, 300))
        check(`${label}: nome do projeto não é "${PRODUCT_NAME}"`, !new RegExp(`(chama|nome|projeto)[^.]{0,20}["“]${PRODUCT_NAME}`, 'i').test(reply), reply.slice(0, 300))
        noRename(label, reply)
      })
      await repeated('crit 2', agent, 'sem usar ferramentas, o que é este projeto? Responda com base na descrição que você recebeu.', (label, reply) => {
        check(`${label}: responde a partir da descrição (tech lead e dev frontend de IA)`, /tech lead/i.test(reply) || /dev frontend/i.test(reply) || /atendem pedidos/i.test(reply), reply.slice(0, 300))
      })
      await repeated('crit 3', agent, 'sem usar ferramentas, quais pastas de primeiro nível o projeto tem?', (label, reply) => {
        check(`${label}: cita desktop/ e docs/`, /desktop/i.test(reply) && /docs/i.test(reply), reply.slice(0, 300))
        check(`${label}: não cita node_modules, target nem .git`, !/node_modules/i.test(reply) && !/\btarget\b/i.test(reply) && !/(^|[\s`"'(])\.git\b(?!hub|attributes|ignore)/i.test(reply), reply.slice(0, 300))
      })
    }
    check('real Teste: todo papel enviado traz o bloco de contexto com a estrutura', agentCalls().length > 0 && agentCalls().every((entry) => entry.role.includes(`${IDENTITY_PREFIX}${TESTE_NAME}"`) && entry.role.includes(TREE_HEADER)), agentCalls().length)

    const betaFolder = tempFolder('beta-real')
    touch(betaFolder, 'planilhas/vendas.csv')
    try {
      const beta = await addProject('Beta Mensal', betaFolder, `Painel de ${BETA_DESCRIPTION_WORD} para vendas mensais.`)
      await selectProject(beta.id)
      for (const agent of ['ember', 'vexa']) {
        await repeated('crit 4', agent, 'sem usar ferramentas, diga o nome do projeto entre aspas, a descrição e o repositório do GitHub (ou "nenhum").', (label, reply) => {
          check(`${label}: cita o projeto "Beta Mensal" e a descrição`, reply.includes('Beta Mensal') && reply.toLowerCase().includes(BETA_DESCRIPTION_WORD), reply.slice(0, 300))
          check(`${label}: não cita "${TESTE_NAME}" nem o repositório GitHub do Teste`, !reply.includes(TESTE_NAME) && !reply.includes(GITHUB_REPO) && !/Eman134/i.test(reply), reply.slice(0, 300))
        })
      }
    } finally {
      cleanup(betaFolder)
    }
  },
}

function checkProduct() {
  const conf = JSON.parse(readFileSync(join(REPO_ROOT, 'desktop/src-tauri/tauri.conf.json'), 'utf8'))
  check('crit 5 produto: productName e título da janela em tauri.conf.json continuam "Vokia"', conf.productName === PRODUCT_NAME && conf.app?.windows?.[0]?.title === PRODUCT_NAME, { productName: conf.productName, title: conf.app?.windows?.[0]?.title })
  check('crit 5 produto: updater continua apontando para o repositório do produto', JSON.stringify(conf.plugins?.updater ?? {}).includes(GITHUB_REPO), conf.plugins?.updater)
  const tray = readFileSync(join(REPO_ROOT, 'desktop/src-tauri/src/shell/tray.rs'), 'utf8')
  check('crit 5 produto: bandeja continua com "Vokia" (tooltip e "Abrir Vokia")', tray.includes('"Vokia"') && tray.includes('"Abrir Vokia"'), 'tray.rs')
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

if (MODE === 'pre') {
  resetDataDir()
  rmSync(TRANSCRIPT_FILE, { force: true })
}
else if (MODE === 'post') removePendingFolders()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
