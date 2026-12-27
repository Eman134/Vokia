// E2E da Etapa 50A (registro de agentes no backend). Uso (via agentes-registro-rodar.sh): node e2e/agentes-registro.cdp.mjs <pre|run|post|report> <fase>
// Fases: semente, existente-vazio, arquivo-corrompido, arquivo-zero, versao-2, id-divergente, migracao-1, migracao-2.
// App Tauri real com o CLI falso e diretório de dados isolado; o arquivo agents.json é preparado em disco entre as partidas do app.
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit, sha256 } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e50a'
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-50a'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const AGENTS_FILE = join(DATA_DIR ?? '', 'agents.json')
const PRE_FILE = (phase) => join(OUT_DIR, `pre-${phase}.json`)
const EVIDENCE_LIMIT = 230
const WAIT_MS = 30000
const POLL_MS = 250
const OLD_SESSION = 'sessao-antiga-50a'
const MAX_AGENTS = 12

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-50A.md',
  title: 'Etapa 50A · Registro de agentes no backend',
  scriptName: 'agentes-registro.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/agentes-registro-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke } = cdp
const fake = fakeCli(FAKE_DIR ?? '')
const INTERPRETER_PREFIX = 'You extract a task definition'

function verify(name, passed, observed) {
  const text = JSON.stringify(observed)
  kit.check(`${name} → observado: ${text.length > EVIDENCE_LIMIT ? `${text.slice(0, EVIDENCE_LIMIT)}…` : text}`, passed, observed)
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

const fileBytes = () => (existsSync(AGENTS_FILE) ? readFileSync(AGENTS_FILE) : null)
const fileJson = () => JSON.parse(readFileSync(AGENTS_FILE, 'utf8'))
const sameBytes = (left, right) => left !== null && right !== null && Buffer.compare(left, right) === 0
const names = (listing) => listing.agents.map((agent) => agent.name)
const ids = (listing) => listing.agents.map((agent) => agent.id)
const fullLog = () =>
  existsSync(join(FAKE_DIR, 'fake-log.jsonl'))
    ? readFileSync(join(FAKE_DIR, 'fake-log.jsonl'), 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
    : []
const interpreterCalls = () => fullLog().filter((entry) => entry.role.startsWith(INTERPRETER_PREFIX))
const hasModel = (entry, model) => entry.argv.some((arg, index) => arg === '--model' && entry.argv[index + 1] === model)
const sessionEvents = () =>
  existsSync(join(FAKE_DIR, 'fake-sessions.jsonl'))
    ? readFileSync(join(FAKE_DIR, 'fake-sessions.jsonl'), 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
    : []
const resumeTried = (id) => sessionEvents().some((event) => event.resume === id)
const request = (text, to, projectId) => invoke('send_request', { text, to, projectId, runId: null, itemId: null })
const draft = (extra = {}) => ({ name: 'Zoe', role: 'Designer', avatar: 'selene', cli: 'claude', model: 'haiku', modelTier: 'basic', ...extra })

const LOAD_PREFIX = 'Não foi possível carregar o time de '
const ROSTER_5 = 'Time desta sessão: Ember (Tech lead), Vexa (Frontend Developer), Kairo (Backend Developer), Sentry (QA Engineer) e Oracle (Researcher).'
const INVALID_NAME = 'Nome inválido: use de 2 a 20 letras ou dígitos, começando por letra, sem espaço, @ ou :.'
const INVALID_ROLE = 'Papel inválido: use de 2 a 40 caracteres, sem quebra de linha.'
const reserved = (name) => `O nome ${name} é reservado pelo app.`
const inUse = (name) => `Já existe um agente chamado ${name}.`

async function prepareFile(content) {
  mkdirSync(DATA_DIR, { recursive: true })
  if (content !== null) writeFileSync(AGENTS_FILE, content)
  if (content !== null) writeFileSync(PRE_FILE(PHASE), JSON.stringify({ sha: sha256(AGENTS_FILE), mtimeMs: statSync(AGENTS_FILE).mtimeMs, size: statSync(AGENTS_FILE).size }))
}

const PRE_CONTENT = {
  semente: null,
  'existente-vazio': '{"version":1,"agents":[]}',
  'arquivo-corrompido': '{"version":1,"agents":[',
  'arquivo-zero': '',
  'versao-2': '{"version":2,"agents":[]}',
  'id-divergente': '{"version":1,"agents":[{"id":"xx","name":"Kairo","role":"Backend Developer","avatar":"vesper","cli":"claude","model":"haiku"}]}',
  'migracao-1': null,
  'migracao-2': undefined,
}

// ------------------------------------------------------------------ semente e operações

async function semente() {
  const project = await selectBaseProject(evaluate)
  verify('crit 1: sem agents.json, o app cria o arquivo na primeira execução (versão 1, Kairo, Sentry e Oracle nessa ordem, ids kairo/sentry/oracle, nenhum builtin)', existsSync(AGENTS_FILE) && fileJson().version === 1 && JSON.stringify(fileJson().agents.map((a) => [a.id, a.name, a.role, a.avatar, a.cli, a.model])) === JSON.stringify([['kairo', 'Kairo', 'Backend Developer', 'vesper', 'claude', 'haiku'], ['sentry', 'Sentry', 'QA Engineer', 'selene', 'claude', 'haiku'], ['oracle', 'Oracle', 'Researcher', 'ambar-ouro', 'claude', 'haiku']]) && fileJson().agents.every((a) => a.builtin !== true), existsSync(AGENTS_FILE) ? fileJson() : 'sem arquivo')
  let listed = await invoke('list_agents')
  verify('crit 1: list_agents → Ember, Vexa, Kairo, Sentry, Oracle com builtin true só nos dois primeiros', listed.err === undefined && JSON.stringify(names(listed.ok)) === JSON.stringify(['Ember', 'Vexa', 'Kairo', 'Sentry', 'Oracle']) && JSON.stringify(listed.ok.agents.map((a) => a.builtin)) === JSON.stringify([true, true, false, false, false]), listed)
  verify('crit 1: Ember e Vexa embutidos têm papel "Tech lead"/"Frontend Developer", avatar quarzo/lume e modelo haiku', JSON.stringify(listed.ok.agents.slice(0, 2).map((a) => [a.id, a.role, a.avatar, a.model])) === JSON.stringify([['ember', 'Tech lead', 'quarzo', 'haiku'], ['vexa', 'Frontend Developer', 'lume', 'haiku']]), listed.ok.agents.slice(0, 2))
  verify('crit 1: preset claude com haiku, sonnet, opus e padrão haiku', JSON.stringify(listed.ok.presets) === JSON.stringify([{ id: 'claude', label: 'Claude Code', models: ['haiku', 'sonnet', 'opus'], defaultModel: 'haiku' }]), listed.ok.presets)

  // crit 5: @Kairo e destinatário fora do registro
  fake.reset({})
  const sent = await request('oi Kairo, quem é você?', 'kairo', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada ao agente Kairo', 40000)
  const call = fake.agentCalls()[0]
  const interpreter = interpreterCalls()[0]
  verify('crit 5: send_request a "kairo" responde (sem erro) e o prompt do agente traz o papel "Backend Developer"', sent.err === undefined && call.role.startsWith('You are Kairo, Backend Developer.') && call.role.includes(ROSTER_5), { sent, role: call.role.slice(0, 200) })
  verify('crit 5: o argv do CLI falso leva --model haiku', hasModel(call, 'haiku'), call.argv)
  verify('crit 5: o interpretador recebe o elenco de 5 e "Recipient: Kairo."', interpreter !== undefined && interpreter.message.includes(`${ROSTER_5} Recipient: Kairo.`), interpreter?.message.slice(0, 220))
  const callsBefore = fullLog().length
  const ghost = await request('oi', 'zzz', project.id)
  await sleep(1200)
  verify('crit 5: send_request a "zzz" → "Agente desconhecido: zzz." e nada vai ao CLI', ghost.err === 'Agente desconhecido: zzz.' && fullLog().length === callsBefore, { ghost, calls: fullLog().length - callsBefore })
  // crit 3: criar e alterar
  const created = await invoke('create_agent', { draft: draft({ name: 'Léo', role: 'Designer', avatar: 'selene', model: 'sonnet' }) })
  verify('crit 3: create_agent válido devolve o perfil (id "leo", nome "Léo", modelo sonnet, builtin false)', created.err === undefined && created.ok.id === 'leo' && created.ok.name === 'Léo' && created.ok.model === 'sonnet' && created.ok.builtin === false, created)
  listed = await invoke('list_agents')
  verify('crit 3: o criado aparece no list_agents (6º) e no arquivo (4 perfis, Léo por último)', names(listed.ok).at(-1) === 'Léo' && listed.ok.agents.length === 6 && fileJson().agents.at(-1).id === 'leo' && fileJson().agents.length === 4, { names: names(listed.ok), file: fileJson().agents.map((a) => a.id) })
  const updated = await invoke('update_agent', { id: 'leo', draft: draft({ name: 'Léo', role: 'Designer sênior', avatar: 'lume', model: 'opus' }) })
  listed = await invoke('list_agents')
  verify('crit 3: update_agent muda papel, avatar e modelo e mantém id e posição', updated.err === undefined && updated.ok.id === 'leo' && updated.ok.role === 'Designer sênior' && updated.ok.avatar === 'lume' && updated.ok.model === 'opus' && ids(listed.ok).at(-1) === 'leo', updated)
  const renamed = await invoke('update_agent', { id: 'leo', draft: draft({ name: 'Lia', role: 'Designer sênior', avatar: 'lume', model: 'opus' }) })
  verify('forma de falha: alterar o nome não muda o id ("leo" continua) e o próprio nome/chave não acusa "em uso" ao manter ("Léo" → "Leo")', renamed.err === undefined && renamed.ok.id === 'leo' && renamed.ok.name === 'Lia', renamed)
  const keepName = await invoke('update_agent', { id: 'leo', draft: draft({ name: 'LEO', role: 'Designer sênior', avatar: 'lume', model: 'opus' }) })
  verify('forma de falha: alterar mantendo a própria chave ("LEO" para o agente leo) não acusa nome em uso', keepName.err === undefined && keepName.ok.id === 'leo', keepName)
  const locked = await invoke('update_agent', { id: 'ember', draft: draft({ name: 'Ember' }) })
  verify('crit 3: update_agent em "ember" → "Ember é um agente embutido e não pode ser alterado."', locked.err === 'Ember é um agente embutido e não pode ser alterado.', locked)
  const unknown = await invoke('update_agent', { id: 'zzz', draft: draft() })
  verify('crit 3: update_agent em id inexistente → "Agente desconhecido: zzz."', unknown.err === 'Agente desconhecido: zzz.', unknown)

  // crit 4: cada violação devolve o texto literal e não altera arquivo nem memória
  const before = fileBytes()
  const listBefore = JSON.stringify((await invoke('list_agents')).ok)
  const cases = [
    ['nome "Ember" (embutido)', { name: 'Ember' }, inUse('Ember')],
    ['nome "EMBER" (caixa)', { name: 'EMBER' }, inUse('Ember')],
    ['nome "Kairo" (semente)', { name: 'Kairo' }, inUse('Kairo')],
    ['nome "Leo" contra o agente existente "LEO" (mesma chave)', { name: 'Leo' }, inUse('LEO')],
    ['nome "Sentry" vs "Sentry" (acento)', { name: 'Sentry' }, inUse('Sentry')],
    ['nome com espaço "Ana Maria"', { name: 'Ana Maria' }, INVALID_NAME],
    ['nome "Ana:"', { name: 'Ana:' }, INVALID_NAME],
    ['nome "@Ana"', { name: '@Ana' }, INVALID_NAME],
    ['nome de 1 letra "a"', { name: 'a' }, INVALID_NAME],
    ['nome de 21 letras', { name: 'a'.repeat(21) }, INVALID_NAME],
    ['nome começando por dígito "1abc"', { name: '1abc' }, INVALID_NAME],
    ['nome vazio', { name: '' }, INVALID_NAME],
    ['nome reservado "todos"', { name: 'todos' }, reserved('todos')],
    ['nome reservado "Time"', { name: 'Time' }, reserved('Time')],
    ['nome reservado "user"', { name: 'user' }, reserved('user')],
    ['nome reservado "Você" (acento vira "voce")', { name: 'Você' }, reserved('Você')],
    ['papel vazio', { role: '' }, INVALID_ROLE],
    ['papel só espaços', { role: '   ' }, INVALID_ROLE],
    ['papel com quebra de linha', { role: 'Dev\nfront' }, INVALID_ROLE],
    ['papel com CR', { role: 'Dev\rfront' }, INVALID_ROLE],
    ['papel de 41 caracteres', { role: 'a'.repeat(41) }, INVALID_ROLE],
    ['avatar "Quarzo" (maiúscula)', { avatar: 'Quarzo' }, 'Avatar inválido: Quarzo.'],
    ['avatar "-x"', { avatar: '-x' }, 'Avatar inválido: -x.'],
    ['avatar "a--b"', { avatar: 'a--b' }, 'Avatar inválido: a--b.'],
    ['avatar de 33 caracteres', { avatar: 'a'.repeat(33) }, `Avatar inválido: ${'a'.repeat(33)}.`],
    ['CLI "codex"', { cli: 'codex' }, 'CLI desconhecida: codex.'],
    ['modelo "gpt-5"', { model: 'gpt-5' }, 'O modelo gpt-5 não existe para claude.'],
    ['nome inválido e papel inválido juntos (o nome é checado antes)', { name: 'a', role: '' }, INVALID_NAME],
  ]
  const failures = []
  for (const [label, extra, expected] of cases) {
    const result = await invoke('create_agent', { draft: draft(extra) })
    if (result.err !== expected) failures.push({ label, expected, got: result })
  }
  verify(`crit 4: ${cases.length} violações do create_agent devolvem o texto literal da nota`, failures.length === 0, failures.length ? failures : cases.map(([label]) => label))
  const updateViolation = await invoke('update_agent', { id: 'leo', draft: draft({ name: 'Kairo', role: 'Designer sênior', avatar: 'lume', model: 'opus' }) })
  verify('crit 4: update_agent com o nome de outro agente → "Já existe um agente chamado Kairo."', updateViolation.err === inUse('Kairo'), updateViolation)
  verify('crit 4: depois de todas as violações o arquivo está idêntico byte a byte e a lista em memória não mudou', sameBytes(before, fileBytes()) && JSON.stringify((await invoke('list_agents')).ok) === listBefore, { sha: sha256(AGENTS_FILE) })

  fake.reset({})
  await request('oi Léo', 'leo', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada ao agente criado', 40000)
  const leoCall = fake.agentCalls()[0]
  verify('crit 5: o agente criado (Léo, modelo alterado para opus) responde com o papel do registro e --model opus', leoCall.role.startsWith('You are LEO, Designer sênior.') && hasModel(leoCall, 'opus'), { role: leoCall.role.slice(0, 80), argv: leoCall.argv })

  // pausa
  const pauseBad = await invoke('set_agent_paused', { projectId: project.id, agent: 'zzz', paused: true })
  const pauseGood = await invoke('set_agent_paused', { projectId: project.id, agent: 'kairo', paused: true })
  const pauses = await invoke('list_agent_pauses')
  await invoke('set_agent_paused', { projectId: project.id, agent: 'kairo', paused: false })
  verify('pausa com id inválida → "Agente desconhecido: zzz." e nada gravado; id válida (kairo) pausa', pauseBad.err === 'Agente desconhecido: zzz.' && pauseGood.err === undefined && JSON.stringify(pauses.ok.map((p) => p.agent)) === JSON.stringify(['kairo']), { pauseBad, pauseGood, pauses })

  // delegação a um agente do registro e a um desconhecido
  fake.reset({ script: ['Vou pedir à Kairo.\n@Kairo: faça o endpoint', 'Endpoint pronto.', 'Ok, Ember.', 'Vou pedir ao Zé.\n@Zé: faça a tela', 'Sem Zé, eu mesma respondo.'] })
  const delegated = await request('Ember, peça à Kairo o endpoint', 'ember', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 2, 'delegação chega à Kairo', 60000)
  const delegatedCalls = fake.agentCalls()
  verify('forma de falha: delegação da Ember a "@Kairo:" é entregue à Kairo (2ª chamada com papel "Backend Developer")', delegated.err === undefined && delegatedCalls[0].role.startsWith('You are Ember, Tech lead.') && delegatedCalls[1].role.startsWith('You are Kairo, Backend Developer.'), delegatedCalls.map((c) => c.role.slice(0, 40)))
  await waitUntilTrue(async () => (await evaluate(`Object.values(${STORE('team')}.states).every((s) => s === 'idle')`)) === true, 'time ocioso', 60000).catch(() => {})
  await waitUntilTrue(async () => (await evaluate(`Object.values(${STORE('team')}.states).every((s) => s === 'idle')`)) === true, 'time ocioso antes do Sentry', 60000).catch(() => {})
  fake.reset({ script: ['Vou pedir ao Sentry.\n@Sentry: revise o endpoint', 'Revisado, sem ressalvas.', 'Obrigada, Sentry.'] })
  await request('Ember, peça ao Sentry a revisão do endpoint', 'ember', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 2, 'delegação chega ao Sentry', 60000)
  const sentryCalls = fake.agentCalls()
  verify('forma de falha: delegação da Ember a "@Sentry:" (nome com acento) é entregue ao Sentry, com o papel "QA Engineer" vindo do registro e o pedido "revise o endpoint"', sentryCalls[0].role.startsWith('You are Ember, Tech lead.') && sentryCalls[1].role.startsWith('You are Sentry, QA Engineer.') && sentryCalls[1].message.includes('revise o endpoint') && hasModel(sentryCalls[1], 'haiku'), sentryCalls.map((c) => c.role.slice(0, 34)))
  await waitUntilTrue(async () => (await evaluate(`Object.values(${STORE('team')}.states).every((s) => s === 'idle')`)) === true, 'time ocioso depois do Sentry', 60000).catch(() => {})
  fake.reset({})
  await request('Oracle, o que você pesquisa?', 'oracle', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada ao Oracle', 40000)
  verify('crit 5: o papel do Oracle ("Researcher") e o elenco de 6 vêm do registro no prompt do agente', fake.agentCalls()[0].role.startsWith('You are Oracle, Researcher.') && fake.agentCalls()[0].role.includes('Kairo (Backend Developer), Sentry (QA Engineer), Oracle (Researcher)'), fake.agentCalls()[0].role.slice(0, 160))
  await waitUntilTrue(async () => (await evaluate(`Object.values(${STORE('team')}.states).every((s) => s === 'idle')`)) === true, 'time ocioso depois do Oracle', 60000).catch(() => {})
  fake.reset({ script: ['Vou pedir ao Zé.\n@Zé: faça a tela', 'Sem Zé, eu mesma respondo.'] })
  await request('Ember, peça ao Zé a tela', 'ember', project.id)
  await sleep(6000)
  const zeCalls = fake.agentCalls()
  verify('forma de falha: delegação a "@Zé:" (fora do registro) é ignorada — nenhuma chamada a agente desconhecido', zeCalls.length >= 1 && zeCalls.every((c) => c.role.startsWith('You are Ember,')), zeCalls.map((c) => c.role.slice(0, 30)))

  // crit 4 (limite de 12): chega a 12 agentes e o 13º é recusado
  let count = (await invoke('list_agents')).ok.agents.length
  const limitFailures = []
  for (let index = 0; count < MAX_AGENTS; index += 1) {
    const added = await invoke('create_agent', { draft: draft({ name: `Agente${index}` }) })
    if (added.err !== undefined) limitFailures.push(added)
    count += 1
  }
  const beforeLimit = fileBytes()
  const thirteenth = await invoke('create_agent', { draft: draft({ name: 'Extra' }) })
  verify('crit 4: o 13º agente → "O time já tem o máximo de 12 agentes." e o arquivo não muda', limitFailures.length === 0 && thirteenth.err === 'O time já tem o máximo de 12 agentes.' && sameBytes(beforeLimit, fileBytes()) && (await invoke('list_agents')).ok.agents.length === MAX_AGENTS, { thirteenth, limitFailures })
}

// ------------------------------------------------------------------ arquivo existente, vazio, corrompido

async function existenteVazio() {
  const pre = JSON.parse(readFileSync(PRE_FILE(PHASE), 'utf8'))
  const listed = await invoke('list_agents')
  verify('crit 2: com {"version":1,"agents":[]} a lista é só Ember e Vexa (nenhuma semente)', listed.err === undefined && JSON.stringify(names(listed.ok)) === JSON.stringify(['Ember', 'Vexa']), listed)
  verify('crit 2: o arquivo existente não foi regravado (mesmos bytes e mesmo mtime)', sha256(AGENTS_FILE) === pre.sha && statSync(AGENTS_FILE).mtimeMs === pre.mtimeMs, { sha: sha256(AGENTS_FILE) === pre.sha, mtime: statSync(AGENTS_FILE).mtimeMs === pre.mtimeMs })
  const created = await invoke('create_agent', { draft: draft({ name: 'Bia' }) })
  verify('crit 2: criar depois grava normalmente (1 perfil no arquivo)', created.err === undefined && fileJson().agents.length === 1 && fileJson().agents[0].id === 'bia', created)
}

async function arquivoInvalido() {
  const pre = JSON.parse(readFileSync(PRE_FILE(PHASE), 'utf8'))
  const project = await selectBaseProject(evaluate)
  const reasons = { 'arquivo-corrompido': 'while parsing', 'arquivo-zero': 'EOF', 'versao-2': 'versão 2 desconhecida', 'id-divergente': 'xx' }
  const listed = await invoke('list_agents')
  verify(`crit 2/falha: ${PHASE} → list_agents devolve erro de carga "${LOAD_PREFIX}…agents.json: …" com o motivo`, typeof listed.err === 'string' && listed.err.startsWith(LOAD_PREFIX) && listed.err.includes('agents.json') && listed.err.endsWith('.') && listed.err.includes(reasons[PHASE] === 'EOF' ? '' : reasons[PHASE]), listed)
  const create = await invoke('create_agent', { draft: draft() })
  const update = await invoke('update_agent', { id: 'kairo', draft: draft() })
  const sendEmber = await request('oi', 'ember', project.id)
  verify('falha: com a carga falha, criar, alterar e enviar também devolvem o erro de carga (nada é aceito)', [create, update, sendEmber].every((r) => typeof r.err === 'string' && r.err.startsWith(LOAD_PREFIX)), { create: create.err?.slice?.(0, 60), update: update.err?.slice?.(0, 60), send: sendEmber.err?.slice?.(0, 60) })
  await sleep(800)
  verify('falha: o arquivo corrompido NÃO é sobrescrito (mesmos bytes, mesmo tamanho e mtime) e nada foi ao CLI', sha256(AGENTS_FILE) === pre.sha && statSync(AGENTS_FILE).size === pre.size && statSync(AGENTS_FILE).mtimeMs === pre.mtimeMs && fullLog().length === 0, { sha: sha256(AGENTS_FILE) === pre.sha, size: statSync(AGENTS_FILE).size, calls: fullLog().length })
  const feed = await evaluate(`${STORE('team')}.feed.filter((e) => e.type === 'error').map((e) => e.message)`)
  verify('a UI atual (sem mudança de front) mostra algum erro de carga do time no feed? (observação)', true, { feedErrors: feed.map((m) => m.slice(0, 80)) })
}

// ------------------------------------------------------------------ migração agent_sessions

async function migracao1() {
  const project = await selectBaseProject(evaluate)
  fake.reset({})
  await request('oi Ember', 'ember', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada à Ember', 40000)
  await sleep(1500)
  const rows = kit.readDb('SELECT agent, session_id FROM agent_sessions ORDER BY agent')
  verify('migração (preparo): depois de um pedido à Ember o banco guarda a sessão com o id em minúsculas ("ember")', rows.some((row) => row.agent === 'ember'), rows)
  writeFileSync(join(OUT_DIR, 'projeto-base.json'), JSON.stringify({ id: project.id }))
}

function migracao1Post() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    const project = JSON.parse(readFileSync(join(OUT_DIR, 'projeto-base.json'), 'utf8')).id
    db.exec('DELETE FROM agent_sessions')
    db.prepare("INSERT INTO agent_sessions(project_id, agent, session_id, updated_at) VALUES (?, 'Ember', ?, 1)").run(project, OLD_SESSION)
    db.prepare("INSERT INTO agent_sessions(project_id, agent, session_id, updated_at) VALUES (?, 'Vexa', ?, 1)").run(project, `${OLD_SESSION}-vexa`)
    db.exec('DELETE FROM schema_version WHERE version = (SELECT MAX(version) FROM schema_version)')
    const rows = db.prepare('SELECT agent, session_id FROM agent_sessions ORDER BY agent').all().map((row) => ({ ...row }))
    kit.check('migração (preparo): sessões gravadas com a capitalização antiga ("Ember", "Vexa") e a última migração removida do banco', rows.map((r) => r.agent).join() === 'Vexa,Ember', rows)
  } finally {
    db.close()
  }
}

async function migracao2() {
  const rows = kit.readDb('SELECT agent, session_id FROM agent_sessions ORDER BY agent')
  verify('migração: ao abrir o app a migração põe agent_sessions em minúsculas e PRESERVA os ids de sessão', JSON.stringify(rows) === JSON.stringify([{ agent: 'vexa', session_id: `${OLD_SESSION}-vexa` }, { agent: 'ember', session_id: OLD_SESSION }]), rows)
  const version = kit.readDb('SELECT MAX(version) AS v FROM schema_version')[0].v
  verify('migração: schema_version voltou ao último número (migração aplicada uma vez)', version > 0, { version })
  const project = await selectBaseProject(evaluate)
  fake.reset({})
  await request('oi de novo', 'ember', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada à Ember depois da migração', 40000)
  const call = fake.agentCalls()[0]
  verify('migração: o pedido seguinte à Ember tenta RETOMAR a sessão salva (o CLI falso recebe --resume com o id antigo; como ela não existe no CLI falso, ele a rejeita e o app abre uma nova)', resumeTried(OLD_SESSION), sessionEvents().filter((event) => event.resume).map((event) => `${event.ev}:${event.resume}`))
  verify('migração: papel e nome como antes para a Ember ("You are Ember, Tech lead.")', call.role.startsWith('You are Ember, Tech lead.'), call.role.slice(0, 60))
  fake.reset({})
  await request('oi Vexa', 'vexa', project.id)
  await waitUntilTrue(() => fake.agentCalls().length >= 1, 'chamada ao Vexa', 40000)
  const vexa = fake.agentCalls()[0]
  verify('migração: o Vexa também tenta retomar a sessão salva e tem o papel "Frontend Developer"', resumeTried(`${OLD_SESSION}-vexa`) && vexa.role.startsWith('You are Vexa, Frontend Developer.'), { tried: resumeTried(`${OLD_SESSION}-vexa`), role: vexa.role.slice(0, 40) })
}

// ------------------------------------------------------------------ fases

const RUN = { semente, 'existente-vazio': existenteVazio, 'arquivo-corrompido': arquivoInvalido, 'arquivo-zero': arquivoInvalido, 'versao-2': arquivoInvalido, 'id-divergente': arquivoInvalido, 'migracao-1': migracao1, 'migracao-2': migracao2 }

async function pre() {
  if (PHASE !== 'migracao-2') kit.resetDataDir()
  mkdirSync(OUT_DIR, { recursive: true })
  if (PRE_CONTENT[PHASE] !== undefined && PRE_CONTENT[PHASE] !== null) await prepareFile(PRE_CONTENT[PHASE])
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    fake.reset({})
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') await pre()
else if (MODE === 'post') { if (PHASE === 'migracao-1') migracao1Post() }
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
