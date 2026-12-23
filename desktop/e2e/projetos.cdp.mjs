// E2E da Etapa 11 (Páginas Projetos e Novo projeto). Uso (via projetos-rodar.sh): node e2e/projetos.cdp.mjs <pre|run|post> <fase>
// Fases: principal (UI + backend), reabrir (persistência), sem-gh (app sem o gh no PATH) e sem-git (app sem o git no PATH). O gh é o falso de e2e/fake-gh.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, parse } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-projetos'
const GH_DIR = process.env.GH_SHIM_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e11'
const SETTLE_MS = 300
const UI_TIMEOUT_MS = 20000
const UI_POLL_MS = 100
const PARALLEL_DELAY_S = 4
const SCHEMA_VERSIONS = [{ version: 1 }, { version: 2 }, { version: 3 }, { version: 4 }]
const SAMPLE_LABEL = 'dados de exemplo'
const SAMPLE_NAMES = ['loja-online', 'app-agenda', 'site-estudio', 'vokia']
const WORKSPACE_CONTEXT = 'Workspace'
const LINKED_LABEL = 'Vinculado ao GitHub'
const LINKED_REPO = 'acme/loja'
const LINKED_URL = 'https://github.com/acme/loja.git'
const LINKED_BADGE = `GitHub · ${LINKED_REPO}`
const SCREENSHOT_LIST = 'projetos-lista.png'
const SCREENSHOT_RAIL = 'trilho-expandido.png'
const WORK = join(tmpdir(), 'vokia-e2e-projetos')
const ACCENT_REPO = 'repo com acento é ação'
const LONG_SEGMENT = 'pasta-com-nome-bem-comprido-para-estourar-o-cartao'
const LONG_DIR = join(WORK, LONG_SEGMENT, LONG_SEGMENT, LONG_SEGMENT)
const ICON_DEFAULT = 'folder'
const ICON_PICKED = 'target'
const ICON_OTHER = 'diamond'
const ICON_KEYS = ['folder', 'target', 'triangle', 'square', 'diamond', 'document', 'diagram', 'whiteboard']
const ICON_PATHS = {
  folder: 'M2 4h4.5L8 5.5h6V13H2z',
  target: 'M8 2.5a5.5 5.5 0 110 11 5.5 5.5 0 010-11zM8 6a2 2 0 110 4 2 2 0 010-4z',
  diamond: 'M8 2l6 6-6 6-6-6z',
}
const ICON_NOT_IN_CATALOG = 'O ícone do projeto não está no catálogo.'
const SAMPLE_REUSE_MODES = ['Reaproveitar um time', 'Usar um modelo', 'Começar vazio']
const NARROW_VIEWPORT = { width: 1000, height: 780 }

const SECTION_BACKEND = 'Backend'
const SECTION_SCREENS = 'Telas'
const PHASE_SECTIONS = {
  principal: SECTION_SCREENS,
  reabrir: `${SECTION_SCREENS} · reabrir o app`,
  'sem-gh': `${SECTION_BACKEND} e ${SECTION_SCREENS} · sem gh no PATH`,
  'sem-git': `${SECTION_BACKEND} e ${SECTION_SCREENS} · sem git no PATH`,
}
const kitFor = (section) => createKit({ identifier: IDENTIFIER, dataDir: DATA_DIR, outDir: OUT_DIR, phase: section, resultPath: 'e2e/RESULTADO-projetos.md', title: 'Etapa 11 · Páginas Projetos e Novo projeto', scriptName: 'projetos.cdp.mjs', runCommand: 'cd desktop && bash e2e/projetos-rodar.sh' })
const kit = kitFor(PHASE)
const { resetDataDir, readDb } = kit
let activeKit = kitFor(PHASE_SECTIONS[PHASE] ?? PHASE)
const useSection = (section) => { activeKit = kitFor(section) }
const check = (name, passed, detail) => activeKit.check(name, passed, detail)

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp

// ---------- fixtures (repositórios fora do repositório do app, senão viram subpasta) ----------
const git = (dir, ...args) => {
  const done = spawnSync('git', ['-C', dir, '-c', 'user.name=e2e', '-c', 'user.email=e2e@example.com', ...args], { encoding: 'utf8' })
  if (done.status !== 0) throw new Error(`git ${args.join(' ')} falhou em ${dir}: ${done.stderr}`)
}
const makeRepo = (name, { commit = true } = {}) => {
  const dir = join(WORK, name)
  mkdirSync(dir, { recursive: true })
  git(dir, 'init', '-b', 'main')
  if (commit) git(dir, 'commit', '--allow-empty', '-m', 'init')
  return dir
}
const addRemote = (dir, name, url) => git(dir, 'remote', 'add', name, url)
const P = (...parts) => join(WORK, ...parts)
const DRIVE_ROOT = parse(WORK).root
const RELATIVE_PATH_MESSAGE = 'Informe o caminho completo da pasta.'
const MISSING_DIR = 'vokia-e2e-inexistente'

// Cada repositório tem os remotos dados e o `githubRepo` esperado do inspect_folder (null = não vincula).
const LINK_CASES = [
  { dir: 'v-https-git', remotes: { origin: LINKED_URL }, expected: LINKED_REPO, label: 'https com .git' },
  { dir: 'v-https', remotes: { origin: 'https://github.com/acme/loja' }, expected: LINKED_REPO, label: 'https sem .git' },
  { dir: 'v-https-barra', remotes: { origin: 'https://github.com/acme/loja/' }, expected: LINKED_REPO, label: 'https com barra final' },
  { dir: 'v-scp', remotes: { origin: 'git@github.com:acme/loja.git' }, expected: LINKED_REPO, label: 'scp git@github.com:' },
  { dir: 'v-ssh', remotes: { origin: 'ssh://git@github.com/acme/loja' }, expected: LINKED_REPO, label: 'ssh://git@github.com/' },
  { dir: 'v-origin-e-upstream', remotes: { origin: LINKED_URL, upstream: 'https://gitlab.com/outro/fork.git' }, expected: LINKED_REPO, label: 'origin GitHub com upstream GitLab' },
  { dir: 'n-http', remotes: { origin: 'http://github.com/acme/loja.git' }, expected: null, label: 'http:// não vincula' },
  { dir: 'n-gitlab', remotes: { origin: 'https://gitlab.com/acme/loja.git' }, expected: null, label: 'GitLab' },
  { dir: 'n-relativo', remotes: { origin: 'a/b' }, expected: null, label: 'remoto relativo a/b' },
  { dir: 'n-relativo-pai', remotes: { origin: '../x' }, expected: null, label: 'remoto relativo ../x' },
  { dir: 'n-so-upstream', remotes: { upstream: LINKED_URL }, expected: null, label: 'só remoto upstream (sem origin)' },
  { dir: 'n-origin-gitlab-upstream-github', remotes: { origin: 'https://gitlab.com/acme/loja.git', upstream: LINKED_URL }, expected: null, label: 'origin GitLab com upstream GitHub' },
]
const NO_GIT_LINKED_DIR = 'sem-git-vinculado'
const NO_GH_LINKED_DIR = 'sem-gh-vinculado'
const UI_LINKED_DIR = 'loja'
const LINKED_SUBDIR = P('v-https-git', 'sub')

function buildFixtures() {
  rmSync(WORK, { recursive: true, force: true })
  mkdirSync(WORK, { recursive: true })
  makeRepo('alpha')
  makeRepo(ACCENT_REPO)
  makeRepo('ui-pasta')
  makeRepo('sem-commits', { commit: false })
  git(makeRepo('detached'), 'checkout', '--detach')
  const main = makeRepo('worktree-principal')
  git(main, 'worktree', 'add', '-b', 'wt', P('worktree-filho'))
  mkdirSync(P('sem-git'))
  mkdirSync(P('corrompido', '.git'), { recursive: true })
  writeFileSync(P('corrompido', '.git', 'HEAD'), 'lixo')
  writeFileSync(P('arquivo.txt'), 'não sou uma pasta')
  mkdirSync(P('alpha', 'sub'))
  mkdirSync(P('parent'))
  mkdirSync(P('parent-existente', 'ja-existe'), { recursive: true })
  mkdirSync(P('parent-existente', 'ocupado'), { recursive: true })
  writeFileSync(P('parent-existente', 'ocupado', 'arquivo.txt'), 'x')
  mkdirSync(LONG_DIR, { recursive: true })
  git(LONG_DIR, 'init', '-b', 'main')
  for (const { dir, remotes } of LINK_CASES) {
    const repo = makeRepo(dir)
    for (const [remote, url] of Object.entries(remotes)) addRemote(repo, remote, url)
  }
  mkdirSync(LINKED_SUBDIR)
  for (const dir of [UI_LINKED_DIR, NO_GIT_LINKED_DIR, NO_GH_LINKED_DIR]) addRemote(makeRepo(dir), 'origin', LINKED_URL)
}

// ---------- gh falso ----------
const setScenario = (scenario) => writeFileSync(join(GH_DIR, 'scenario.txt'), scenario)
const readCalls = () => (existsSync(join(GH_DIR, 'calls.log')) ? readFileSync(join(GH_DIR, 'calls.log'), 'utf8').split('\n').filter(Boolean) : [])
const clearCalls = () => rmSync(join(GH_DIR, 'calls.log'), { force: true })
const callsMatching = (text) => readCalls().filter((line) => line.includes(text))

// ---------- helpers de UI ----------
const sel = (testid) => `[data-testid="${testid}"]`
const q = (testid) => `document.querySelector('${sel(testid)}')`
const bodyText = () => evaluate('document.body.innerText')

async function waitFor(expression, what) {
  const deadline = Date.now() + UI_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(`Boolean(${expression})`)) return
    await sleep(UI_POLL_MS)
  }
  throw new Error(`tempo esgotado esperando: ${what}`)
}

const pageIs = (page) => evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').page === ${JSON.stringify(page)}`)
const goTo = (page) => evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').goTo(${JSON.stringify(page)})`)
const wizardState = () => evaluate(`(() => {
  const store = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('newProject')
  return { step: store.step, originKind: store.originKind, path: store.path, repo: store.repo, linkedRepo: store.linkedRepo, name: store.name, symbol: store.symbol, busy: store.busy }
})()`)

async function setField(testid, value) {
  await evaluate(`(() => {
    const input = document.querySelector('${sel(testid)} input') ?? document.querySelector('${sel(testid)}')
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set
    setter.call(input, ${JSON.stringify(value)})
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await sleep(50)
}
const fieldValue = (testid) => evaluate(`document.querySelector('${sel(testid)} input')?.value ?? null`)
const click = (testid) => clickElement(q(testid))
const isDisabled = (testid) => evaluate(`(() => { const el = ${q(testid)}; return el ? el.disabled || el.getAttribute('aria-disabled') === 'true' : null })()`)
const fieldAlert = (testid) => evaluate(`${q(testid)}?.querySelector('[role="alert"]')?.textContent.trim() ?? null`)
const titleText = () => evaluate("document.querySelector('h1')?.textContent.trim() ?? null")
const contextText = (testid = 'context-label') => evaluate(`${q(testid)}?.textContent.replace(/\\s+/g, ' ').trim() ?? null`)
const wizardContext = () => contextText('sample-label')
const cards = () => evaluate(`[...document.querySelectorAll('${sel('project-card')}')].map((card) => ({
  name: card.querySelector('b')?.textContent.trim(),
  iconPath: card.querySelector('[data-testid="project-card-icon"] path')?.getAttribute('d') ?? null,
  path: card.querySelector('.font-mono')?.textContent.trim(),
  badge: [...card.querySelectorAll('span')].map((span) => span.textContent.trim()).find((text) => text === 'Pasta' || text.startsWith('GitHub')) ?? null,
}))`)
const previewIconPath = () => evaluate(`document.querySelector('${sel('preview-icon')} path')?.getAttribute('d') ?? null`)
const iconChecked = (key) => evaluate(`${q(`project-icon-${key}`)}?.getAttribute('aria-checked') ?? null`)
const railCurrent = () => evaluate(`[...document.querySelectorAll('nav[aria-label="Workspace"] [aria-current="page"]')].map((el) => el.getAttribute('aria-label'))`)
const expectedRail = (rows) => rows.map((row) => ({ name: row.name, iconPath: ICON_PATHS[row.symbol || ICON_DEFAULT] ?? null }))
const railProjects = () => evaluate(`[...document.querySelectorAll('nav[aria-label="Projetos"] > div > button')].map((button) => ({
  name: button.getAttribute('aria-label'),
  iconPath: button.querySelector('svg path')?.getAttribute('d') ?? null,
}))`)
const linkedLabel = () => evaluate(`${q('linked-repo')}?.textContent.replace(/\\s+/g, ' ').trim() ?? null`)
const projectsDb = () => readDb('SELECT id, name, path, selected, symbol, description, origin_kind, origin_repo FROM projects ORDER BY id')

async function shoot(fileName, elementJs = null) {
  const clip = elementJs === null ? undefined : await evaluate(`(() => { const box = ${elementJs}.getBoundingClientRect(); return { x: box.left, y: box.top, width: box.width, height: box.height, scale: 1 } })()`)
  const { data } = await send('Page.captureScreenshot', { format: 'png', ...(clip && { clip }) })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, fileName), Buffer.from(data, 'base64'))
}
const railToggle = (label) => `document.querySelector('button[aria-label="${label}"]')`
const expandRail = async () => {
  await clickElement(railToggle('Expandir menu'))
  await waitFor(railToggle('Recolher menu'), 'trilho expandido')
  await sleep(SETTLE_MS)
}
const collapseRail = async () => {
  await clickElement(railToggle('Recolher menu'))
  await waitFor(railToggle('Expandir menu'), 'trilho recolhido')
}

async function openWizard() {
  await goTo('projetos')
  await waitFor(q('new-project'), 'botão + Novo projeto')
  await click('new-project')
  await waitFor(q('step-choose'), 'passo 1 do assistente')
}
async function backToList() {
  await goTo('projetos')
  await waitFor(`${q('new-project')} && document.querySelector('${sel('project-card')}')`, 'lista de projetos')
}
async function wizardReset() {
  await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('newProject').reset()`)
}
async function fillFolderStep(path, icon = null) {
  await setField('field-path', path)
  if (icon !== null) await click(`project-icon-${icon}`)
  await click('step-choose')
}
async function fillGithubStep({ repo, mode = 'link', parent, branch = '' }) {
  await click('origin-github')
  await waitFor(q('field-repo'), 'campos do GitHub')
  await setField('field-repo', repo)
  await click(mode === 'fork' ? 'mode-fork' : 'mode-link')
  await setField('field-parent', parent)
  await setField('field-branch', branch)
  await click('step-choose')
}
const goToStep3 = async () => {
  await waitFor(q('step-continue'), 'passo 2')
  await click('step-continue')
  await waitFor(q('step-create'), 'passo 3')
}
const createAndWait = async () => {
  await click('step-create')
  await waitFor(`${q('create-error')} || document.querySelector('${sel('project-card')}')`, 'resultado da criação')
}
const wizardCreate = async (origin, expectError) => {
  await openWizard()
  if (origin.kind === 'folder') await fillFolderStep(origin.path, origin.icon)
  else await fillGithubStep(origin)
  await goToStep3()
  await click('step-create')
  if (expectError) {
    await waitFor(q('create-error'), 'erro de criação no passo 3')
    return bodyText()
  }
  await waitFor(`${q('new-project')}`, 'volta para Projetos')
  return null
}

const folderInput = (path, name = 'Projeto', symbol = ICON_DEFAULT) => ({ input: { name, symbol, description: '', origin: { kind: 'folder', path } } })
const githubInput = ({ repo, mode = 'link', parent, branch = null, name = 'Repo', symbol = ICON_DEFAULT }) => ({
  input: { name, symbol, description: '', origin: { kind: 'github', repo, mode, parentDir: parent, branch } },
})
const errCode = (result) => result.err?.code
const isGitRepo = (dir) => existsSync(join(dir, '.git'))

// ---------- fases ----------
const PRE = {
  principal() {
    resetDataDir()
    buildFixtures()
    mkdirSync(GH_DIR, { recursive: true })
    rmSync(join(GH_DIR, 'calls.log'), { force: true })
    setScenario('ok')
  },
  reabrir() {},
  'sem-gh'() {},
  'sem-git'() {},
}
const POST = { principal() {}, reabrir() {}, 'sem-gh'() {}, 'sem-git'() {} }

const RUN = {
  async principal() {
    await listaInicial()
    await assistentePasso1Erros()
    await assistenteFluxoPasta()
    await seletorDePasta()
    useSection(SECTION_BACKEND)
    await backendPasta()
    await backendGithub()
    await backendVinculo()
    useSection(SECTION_SCREENS)
    await uiGithub()
    await uiVinculo()
    await listaFinal()
  },

  async reabrir() {
    await goTo('projetos')
    await waitFor(q('new-project'), 'lista de projetos')
    const listed = await cards()
    const db = await projectsDb()
    check('reabrir: os cartões reais da UI são os do banco, na mesma ordem', sameJson(listed.map((card) => card.name), db.map((row) => row.name)), listed)
    const created = listed.find((card) => card.name === ACCENT_REPO)
    check('reabrir: o projeto criado pela pasta com acento persiste com ícone e caminho', created?.iconPath === ICON_PATHS[ICON_PICKED] && created.path === P(ACCENT_REPO) && created.badge === 'Pasta', created)
    const github = listed.find((card) => card.name === 'hello')
    check('reabrir: o projeto GitHub persiste com selo "GitHub · octo/hello"', github?.badge === 'GitHub · octo/hello', github)
    const linked = listed.find((card) => card.name === UI_LINKED_DIR)
    check(`reabrir: o projeto vinculado pela pasta persiste com selo "${LINKED_BADGE}" e o ícone escolhido`, linked?.badge === LINKED_BADGE && linked.iconPath === ICON_PATHS[ICON_PICKED] && linked.path === P(UI_LINKED_DIR), linked)
    const rail = await railProjects()
    check('reabrir: o trilho lê os projetos do banco, com o ícone de cada um, sem nenhum de exemplo', sameJson(rail, expectedRail(db)) && rail.some((item) => item.name === UI_LINKED_DIR && item.iconPath === ICON_PATHS[ICON_PICKED]), rail)
    const linkedRow = db.find((row) => row.path === P(UI_LINKED_DIR))
    check('reabrir: o banco guarda origem github e acme/loja para a pasta vinculada', linkedRow?.origin_kind === 'github' && linkedRow.origin_repo === LINKED_REPO, linkedRow)
    const versions = readDb('SELECT version FROM schema_version')
    check('reabrir: migrações não reaplicadas (schema_version com as quatro linhas)', sameJson(versions, SCHEMA_VERSIONS), versions)
    const columns = readDb("SELECT name FROM pragma_table_info('projects')").map((row) => row.name)
    check('banco: colunas da migração v3 existem', ['symbol', 'description', 'origin_kind', 'origin_repo'].every((name) => columns.includes(name)), columns)
  },

  async 'sem-gh'() {
    const inspect = await invoke('inspect_github_repo', { repo: 'octo/hello' })
    check('sem gh no PATH: inspect_github_repo devolve GhNotInstalled', errCode(inspect) === 'GhNotInstalled' && inspect.err.message.includes('GitHub CLI'), inspect)
    const create = await invoke('create_project', githubInput({ repo: 'octo/hello', parent: P('parent') }))
    check('sem gh no PATH: create_project GitHub devolve GhNotInstalled e não cria pasta', errCode(create) === 'GhNotInstalled' && !existsSync(P('parent', 'hello')), create)
    await openWizard()
    await fillGithubStep({ repo: 'octo/hello', parent: P('parent') })
    await waitFor(`${q('field-repo')}?.querySelector('[role="alert"]')`, 'erro sob o campo repositório')
    const alert = await fieldAlert('field-repo')
    check('sem gh no PATH: a tela mostra a mensagem do gh ausente sob o campo e não avança', alert?.includes('GitHub CLI') && (await wizardState()).step === 1, alert)
    await wizardReset()
    const folder = await invoke('inspect_folder', { path: P('alpha') })
    check('sem gh no PATH: o fluxo por pasta continua funcionando', folder.ok?.name === 'alpha', folder)
    const linked = await invoke('inspect_folder', { path: P(NO_GH_LINKED_DIR) })
    check(`sem gh no PATH: pasta com origin do GitHub continua vinculada (${LINKED_REPO}), porque o vínculo é local`, linked.ok?.githubRepo === LINKED_REPO && linked.ok.remoteUrl === LINKED_URL, linked)
    const created = await invoke('create_project', folderInput(P(NO_GH_LINKED_DIR), 'Sem gh vinculado'))
    const row = (await projectsDb()).find((item) => item.path === P(NO_GH_LINKED_DIR))
    check('sem gh no PATH: create_project da pasta vinculada grava github/acme/loja', created.ok?.originKind === 'github' && created.ok.originRepo === LINKED_REPO && row?.origin_kind === 'github' && row.origin_repo === LINKED_REPO, { created, row })
  },

  async 'sem-git'() {
    const control = await invoke('inspect_folder', { path: P('alpha') })
    check('sem git no PATH: controle — repositório com branch main aparece sem branch, ou seja, o app não enxerga o git', control.ok?.name === 'alpha' && control.ok.branch === null && control.ok.remoteUrl === null, control)
    const linked = await invoke('inspect_folder', { path: P(NO_GIT_LINKED_DIR) })
    check('sem git no PATH: pasta com origin do GitHub é aceita, sem erro e sem vínculo (githubRepo e remoteUrl nulos)', linked.ok?.name === NO_GIT_LINKED_DIR && linked.ok.githubRepo === null && linked.ok.remoteUrl === null && linked.err === undefined, linked)
    await openWizard()
    await fillFolderStep(P(NO_GIT_LINKED_DIR), ICON_PICKED)
    await waitFor(q('step-continue'), 'passo 2 sem git')
    check('sem git no PATH: o assistente avança para o passo 2 sem erro e sem rótulo de vínculo', (await wizardState()).step === 2 && (await fieldAlert('field-path')) === null && (await linkedLabel()) === null, await wizardState())
    await goToStep3()
    check('sem git no PATH: o passo 3 não mostra "Vinculado ao GitHub"', (await linkedLabel()) === null && !(await bodyText()).includes(LINKED_LABEL))
    await createAndWait()
    await waitFor(q('new-project'), 'volta para Projetos')
    const row = (await projectsDb()).find((item) => item.path === P(NO_GIT_LINKED_DIR))
    check('sem git no PATH: criar pela tela grava origem pasta, origin_repo nulo e o ícone escolhido', row?.origin_kind === 'folder' && row.origin_repo === null && row.symbol === ICON_PICKED, row)
    const listed = await cards()
    check('sem git no PATH: o cartão novo mostra o selo "Pasta" e o trilho mostra o projeto com o ícone', listed.find((card) => card.name === NO_GIT_LINKED_DIR)?.badge === 'Pasta' && (await railProjects()).some((item) => item.name === NO_GIT_LINKED_DIR && item.iconPath === ICON_PATHS[ICON_PICKED]), listed)
  },
}

// ---------- cenários da fase principal ----------
async function listaInicial() {
  await goTo('projetos')
  await waitFor(q('new-project'), 'lista de projetos')
  const label = await contextText()
  check('lista: contexto "Workspace" sem o marcador de dados de exemplo', label === WORKSPACE_CONTEXT, label)
  check('lista: título "Seus projetos"', (await titleText()) === 'Seus projetos')
  const text = await bodyText()
  check('lista: subtítulo do protótipo', text.includes('Cada projeto tem um símbolo e o seu próprio mapa do time, backlog, conversas, artefatos e memória. Um agente pode trabalhar em mais de um.'))
  const real = await cards()
  check('lista: um cartão real (projeto padrão) com "Sem pasta definida", ícone padrão e selo Pasta', sameJson(real, [{ name: 'Projeto padrão', iconPath: ICON_PATHS[ICON_DEFAULT], path: 'Sem pasta definida', badge: 'Pasta' }]), real)
  const sampleCards = await evaluate(`document.querySelectorAll('${sel('sample-project-card')}').length`)
  const leaked = [...SAMPLE_NAMES, 'trabalhando', SAMPLE_LABEL].filter((word) => text.includes(word))
  check('lista: nenhum cartão de exemplo, nem nome de exemplo, contagem "trabalhando" ou marcador "dados de exemplo" na tela', sampleCards === 0 && leaked.length === 0, { sampleCards, leaked })
  const db = await projectsDb()
  const rail = await railProjects()
  check('trilho: lista exatamente os projetos do banco, na ordem, cada um com o ícone gravado em symbol', sameJson(rail, expectedRail(db)) && rail.length === 1, { rail, db })
  check('trilho: sem os projetos fixos de exemplo', SAMPLE_NAMES.every((name) => rail.every((item) => !item.name.startsWith(name))), rail)
  const columns = await evaluate(`getComputedStyle(document.querySelector('${sel('project-card')}').parentElement).gridTemplateColumns.split(' ').length`)
  check('lista: grade com colunas automáticas (≥ 1 coluna em 1440)', columns >= 1, columns)
  const overflow = await evaluate('document.documentElement.scrollWidth - window.innerWidth')
  check('lista: sem rolagem horizontal na janela atual', overflow <= 0, overflow)
  await send('Emulation.setDeviceMetricsOverride', { ...NARROW_VIEWPORT, deviceScaleFactor: 1, mobile: false })
  await sleep(SETTLE_MS)
  const narrow = await evaluate('document.documentElement.scrollWidth - window.innerWidth')
  const narrowCols = await evaluate(`getComputedStyle(document.querySelector('${sel('project-card')}').parentElement).gridTemplateColumns.split(' ').length`)
  check('lista: abaixo de 1200 px a grade cai para 1 coluna sem estourar a janela', narrow <= 0 && narrowCols === 1, { narrow, narrowCols })
  await send('Emulation.clearDeviceMetricsOverride')
  await sleep(SETTLE_MS)
  const selectedBefore = (await invoke('list_projects')).ok.filter((project) => project.selected).map((project) => project.id)
  await click('project-card-open')
  await waitFor("document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').page === 'work-hub'", 'navegação para conversas')
  const selectedAfter = (await invoke('list_projects')).ok.filter((project) => project.selected).map((project) => project.id)
  check('"Abrir" do cartão real chama select_project e vai para Conversas (projeto 1 segue selecionado)', sameJson(selectedBefore, [1]) && sameJson(selectedAfter, [1]) && (await pageIs('work-hub')), { selectedBefore, selectedAfter })
}

async function assistentePasso1Erros() {
  await goTo('projetos')
  await waitFor(q('new-project'), 'lista')
  await click('new-project')
  await waitFor(q('step-choose'), 'passo 1')
  check('assistente: "+ Novo projeto" abre o passo 1 "Novo projeto"', (await titleText()) === 'Novo projeto' && (await pageIs('novo-projeto')))
  check('assistente: contexto "Projetos › Novo projeto · dados de exemplo" no passo 1', (await wizardContext()) === `Projetos › Novo projeto · ${SAMPLE_LABEL}`, await wizardContext())
  check('assistente: Projetos ativo no trilho dentro do assistente', sameJson(await railCurrent(), ['Projetos']), await railCurrent())
  const rows = [
    ['pasta inexistente', P('nao-existe'), 'FolderNotFound', `A pasta ${P('nao-existe')} não existe.`],
    ['caminho relativo', 'pasta/relativa', 'FolderNotFound', RELATIVE_PATH_MESSAGE],
    ['arquivo, não pasta', P('arquivo.txt'), 'NotADirectory', `${P('arquivo.txt')} não é uma pasta.`],
  ]
  for (const [label, path, , message] of rows) {
    await setField('field-path', path)
    await click('step-choose')
    await waitFor(`${q('field-path')}?.querySelector('[role="alert"]')`, `erro de ${label}`)
    const alert = await fieldAlert('field-path')
    const state = await wizardState()
    check(`passo 1, ${label}: mensagem exata sob o campo e o assistente não avança`, alert === message && state.step === 1, { alert, step: state.step })
  }
  await setField('field-path', P('alpha'))
  const cleared = await fieldAlert('field-path')
  check('passo 1: o erro some ao corrigir o campo', cleared === null, cleared)
  const acceptedFolders = [['pasta sem git', P('sem-git'), 'sem-git'], ['.git corrompido', P('corrompido'), 'corrompido'], ['subpasta de repositório', P('alpha', 'sub'), 'sub'], ['raiz de unidade', DRIVE_ROOT, DRIVE_ROOT]]
  for (const [label, path, name] of acceptedFolders) {
    await setField('field-path', path)
    await click('step-choose')
    await waitFor(q('step-continue'), `passo 2 com ${label}`)
    const accepted = await wizardState()
    check(`passo 1, ${label}: é aceita como pasta do projeto, avança para o passo 2 e sugere o nome da pasta`, accepted.step === 2 && accepted.path === path && accepted.name === name, accepted)
    await click('step-back')
  }
  await wizardReset()
}

async function assistenteFluxoPasta() {
  await wizardReset()
  await setField('field-path', `${P(ACCENT_REPO)}\\`)
  const defaults = await wizardState()
  const checkedByDefault = await Promise.all(ICON_KEYS.map(async (key) => [key, await iconChecked(key)]))
  check('ícones: os 8 do catálogo aparecem e só "folder" vem marcado por padrão', sameJson(checkedByDefault, ICON_KEYS.map((key) => [key, key === ICON_DEFAULT ? 'true' : 'false'])) && defaults.symbol === ICON_DEFAULT, checkedByDefault)
  check('ícones: a prévia mostra o ícone padrão (pasta)', (await previewIconPath()) === ICON_PATHS[ICON_DEFAULT], await previewIconPath())
  await click(`project-icon-${ICON_PICKED}`)
  const picked = await wizardState()
  check('ícones: escolher "target" muda o estado, o marcado e a prévia', picked.symbol === ICON_PICKED && (await iconChecked(ICON_PICKED)) === 'true' && (await iconChecked(ICON_DEFAULT)) === 'false' && (await previewIconPath()) === ICON_PATHS[ICON_PICKED], { picked, preview: await previewIconPath() })
  await click(`project-icon-${ICON_OTHER}`)
  check('ícones: trocar de novo desmarca o anterior e a prévia acompanha', (await iconChecked(ICON_PICKED)) === 'false' && (await previewIconPath()) === ICON_PATHS[ICON_OTHER], await previewIconPath())
  await click(`project-icon-${ICON_PICKED}`)
  await click('step-choose')
  await waitFor(q('step-continue'), 'passo 2')
  const state = await wizardState()
  check('pasta com acento, espaço e barra final: "Escolher" avança, normaliza o caminho, sugere o nome e mantém o ícone escolhido', state.step === 2 && state.path === P(ACCENT_REPO) && state.name === ACCENT_REPO && state.symbol === ICON_PICKED, state)
  check('passo 2: título "Montar o time" e marcador de exemplo', (await titleText()) === 'Montar o time' && (await wizardContext()) === `Projetos › Novo projeto · ${SAMPLE_LABEL}`)
  const step2 = await evaluate(`(() => {
    const form = document.querySelector('${sel('step-continue')}').closest('div[aria-disabled="true"]')
    const buttons = [...form.querySelectorAll('button')].filter((button) => !button.matches('${sel('step-back')}, ${sel('step-continue')}'))
    return { total: buttons.length, enabled: buttons.filter((button) => !button.disabled).length, aside: document.querySelector('aside')?.innerText ?? '' }
  })()`)
  check('passo 2: controles de exemplo desabilitados (nenhum habilitado além de Voltar e Continuar)', step2.total > 0 && step2.enabled === 0, step2)
  check('passo 2: coluna de prévia com "Prévia do mapa" e "Agentes compartilhados"', step2.aside.includes('Prévia do mapa') && step2.aside.includes('Agentes compartilhados'), step2.aside)
  const step2Text = await bodyText()
  const step2Prototype = [...SAMPLE_REUSE_MODES, 'Como reaproveitar', 'Orquestração', 'Camadas', 'Continuar para o pedido']
  check('passo 2: coluna de formulário com os textos do protótipo (modos de time, orquestração, camadas, "Continuar para o pedido")', step2Prototype.every((text) => step2Text.includes(text)), step2Prototype.filter((text) => !step2Text.includes(text)))
  await click('step-continue')
  await waitFor(q('step-create'), 'passo 3')
  const step3 = await evaluate(`({ aside: document.querySelector('aside')?.innerText ?? '', sendDisabled: [...document.querySelectorAll('button')].find((button) => button.textContent.trim() === 'Criar projeto e planejar')?.disabled ?? null })`)
  check('passo 3: título "Primeiro pedido", resumo na prévia e marcador de exemplo', (await titleText()) === 'Primeiro pedido' && step3.aside.includes('Resumo do projeto') && step3.aside.includes(ACCENT_REPO) && (await wizardContext()) === `Projetos › Novo projeto · ${SAMPLE_LABEL}`, step3.aside)
  const step3Text = await bodyText()
  const step3Prototype = ['Ember', 'Sugestões a partir do repositório', 'Issues abertas · kayke/portal-clientes', 'Contexto', 'Quando começar', 'O que acontece em seguida', 'Criar sem pedido']
  check('passo 3: coluna de formulário com os textos do protótipo (destinatário, sugestões, issues, contexto, "Quando começar", "O que acontece em seguida")', step3Prototype.every((text) => step3Text.includes(text)), step3Prototype.filter((text) => !step3Text.includes(text)))
  check('passo 3: envio do pedido ("Criar projeto e planejar") desabilitado e campo do pedido desabilitado', step3.sendDisabled === true && (await evaluate('document.querySelector("textarea")?.disabled')) === true)
  await click('step-back')
  await click('step-back')
  const back = await wizardState()
  check('Voltar percorre 3 → 2 → 1 e preserva o estado do passo 1', back.step === 1 && back.path === P(ACCENT_REPO) && back.name === ACCENT_REPO, back)
  await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').openConversation()`)
  await goTo('novo-projeto')
  const kept = await wizardState()
  check('sair pelo trilho e voltar ao assistente preserva o estado', kept.path === P(ACCENT_REPO) && kept.step === 1 && kept.symbol === ICON_PICKED, kept)
  await click('step-back')
  await waitFor(q('new-project'), 'lista após Cancelar')
  const reset = await wizardState()
  check('Cancelar no passo 1 volta para Projetos e zera o assistente', (await pageIs('projetos')) && reset.path === '' && reset.step === 1 && reset.name === '', reset)

  // criação real por pasta (com clique duplo)
  await openWizard()
  await fillFolderStep(P(ACCENT_REPO), ICON_PICKED)
  await goToStep3()
  await evaluate(`(() => { const button = ${q('step-create')}; button.click(); button.click() })()`)
  await waitFor(q('new-project'), 'volta para Projetos após criar')
  await waitFor(`document.querySelectorAll('${sel('project-card')}').length >= 2`, 'cartão novo')
  const listed = await cards()
  const db = await projectsDb()
  const rowsOfPath = db.filter((row) => row.path === P(ACCENT_REPO))
  check('"Criar sem pedido" (com clique duplo) grava uma só linha e volta para Projetos', rowsOfPath.length === 1 && (await pageIs('projetos')), db)
  check('o cartão novo aparece depois do projeto padrão, com nome, ícone escolhido, caminho e selo Pasta', sameJson(listed.at(-1), { name: ACCENT_REPO, iconPath: ICON_PATHS[ICON_PICKED], path: P(ACCENT_REPO), badge: 'Pasta' }), listed)
  check('criar não seleciona o projeto automaticamente', rowsOfPath[0].selected === 0 && db[0].selected === 1, db.map((row) => [row.id, row.selected]))
  check('banco: origem pasta, origin_repo nulo, chave do ícone gravada em symbol', rowsOfPath[0].origin_kind === 'folder' && rowsOfPath[0].origin_repo === null && rowsOfPath[0].symbol === ICON_PICKED, rowsOfPath[0])

  // duplicidade
  const dupText = await wizardCreate({ kind: 'folder', path: P(ACCENT_REPO) }, true)
  const afterDup = await projectsDb()
  check('mesma pasta duas vezes: o passo 3 mostra "Já existe um projeto na pasta …" e não duplica', dupText.includes(`Já existe um projeto na pasta ${P(ACCENT_REPO)}.`) && afterDup.filter((row) => row.path === P(ACCENT_REPO)).length === 1 && (await wizardState()).step === 3, dupText.slice(-200))
  await click('step-back')
  await click('step-back')
  await setField('field-path', P('ui-pasta'))
  await evaluate("document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('newProject').setSymbol('inexistente')")
  await click('step-choose')
  await goToStep3()
  await click('step-create')
  await waitFor(q('create-error'), 'erro de ícone fora do catálogo')
  const iconText = await bodyText()
  check('ícone fora do catálogo na criação: o passo 3 mostra o erro previsto e não grava', iconText.includes(ICON_NOT_IN_CATALOG) && (await projectsDb()).every((row) => row.path !== P('ui-pasta')) && (await wizardState()).step === 3, iconText.slice(-160))
  await click('step-back')
  await click('step-back')
  await setField('field-path', P('ui-pasta'))
  check('erro de criação some ao corrigir o caminho no passo 1', (await evaluate(`${q('create-error')} === null`)) === true)
  await wizardReset()

  // abrir cartão real
  await backToList()
  await waitFor(`document.querySelectorAll('${sel('project-card')}').length >= 2`, 'cartões reais carregados')
  await evaluate(`[...document.querySelectorAll('${sel('project-card')}')].at(-1).querySelector('${sel('project-card-open')}').click()`)
  await waitFor("document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').page === 'work-hub'", 'conversas')
  const selected = (await invoke('list_projects')).ok.filter((project) => project.selected).map((project) => project.path)
  check('"Abrir" do cartão real selecionado chama select_project do projeto certo e navega para Conversas', sameJson(selected, [P(ACCENT_REPO)]), selected)
  await invoke('select_project', { id: 1 })
}

// O diálogo nativo não é automatizável: a resposta do comando pick_folder é dada pelo próprio CDP (Fetch.fulfillRequest) na camada IPC.
let pickAnswer = null
let pickRequests = 0
async function interceptPickFolder() {
  cdp.on('Fetch.requestPaused', ({ requestId, request }) => {
    if (!request.url.includes('pick_folder')) {
      void send('Fetch.continueRequest', { requestId })
      return
    }
    const cors = [
      { name: 'Access-Control-Allow-Origin', value: '*' },
      { name: 'Access-Control-Allow-Headers', value: '*' },
      { name: 'Access-Control-Allow-Methods', value: '*' },
    ]
    if (request.method === 'OPTIONS') {
      void send('Fetch.fulfillRequest', { requestId, responseCode: 204, responseHeaders: cors })
      return
    }
    pickRequests += 1
    void send('Fetch.fulfillRequest', {
      requestId,
      responseCode: 200,
      responseHeaders: [...cors, { name: 'Access-Control-Expose-Headers', value: 'Tauri-Response' }, { name: 'Content-Type', value: 'application/json' }, { name: 'Tauri-Response', value: 'ok' }],
      body: Buffer.from(JSON.stringify(pickAnswer)).toString('base64'),
    })
  })
  await send('Fetch.enable', { patterns: [{ urlPattern: '*pick_folder*', requestStage: 'Request' }] })
}

async function seletorDePasta() {
  await interceptPickFolder()
  await openWizard()
  await setField('field-path', P('alpha'))
  pickAnswer = P('ui-pasta')
  await click('pick-folder')
  await waitFor(`document.querySelector('${sel('field-path')} input').value === ${JSON.stringify(P('ui-pasta'))}`, 'campo preenchido pelo seletor')
  check('"Escolher pasta" chama pick_folder e preenche o campo com a pasta escolhida', (await fieldValue('field-path')) === P('ui-pasta') && pickRequests === 1, { value: await fieldValue('field-path'), pickRequests })
  pickAnswer = null
  await click('pick-folder')
  await sleep(SETTLE_MS * 2)
  check('cancelar o diálogo (pick_folder devolve nulo) não altera o campo', (await fieldValue('field-path')) === P('ui-pasta') && pickRequests === 2, { value: await fieldValue('field-path'), pickRequests })
  await click('origin-github')
  await waitFor(q('field-parent'), 'campos GitHub')
  pickAnswer = P('parent')
  await evaluate(`[...document.querySelectorAll('button')].filter((button) => button.textContent.trim() === 'Escolher pasta').at(-1).click()`)
  await waitFor(`document.querySelector('${sel('field-parent')} input').value === ${JSON.stringify(P('parent'))}`, 'pasta de destino preenchida')
  check('"Escolher pasta" do destino GitHub preenche a pasta de destino', (await fieldValue('field-parent')) === P('parent'), await fieldValue('field-parent'))
  await send('Fetch.disable')
  await wizardReset()
}

async function backendPasta() {
  const alpha = await invoke('inspect_folder', { path: P('alpha') })
  check('inspect_folder: repositório comum devolve nome, branch main e remoteUrl nulo', alpha.ok?.name === 'alpha' && alpha.ok.branch === 'main' && alpha.ok.remoteUrl === null && alpha.ok.path === P('alpha'), alpha)
  const slash = await invoke('inspect_folder', { path: `${P('alpha')}/` })
  check('inspect_folder: barra final é normalizada', slash.ok?.path === P('alpha'), slash)
  const noCommits = await invoke('inspect_folder', { path: P('sem-commits') })
  check('inspect_folder: repositório sem commits devolve a branch main', noCommits.ok?.branch === 'main', noCommits)
  const detached = await invoke('inspect_folder', { path: P('detached') })
  check('inspect_folder: HEAD destacado devolve branch nula', detached.ok !== undefined && detached.ok.branch === null, detached)
  const worktree = await invoke('inspect_folder', { path: P('worktree-filho') })
  check('inspect_folder: worktree (.git é arquivo) é aceito, branch wt', worktree.ok?.branch === 'wt', worktree)
  const dotdot = await invoke('inspect_folder', { path: `${P('alpha', 'sub')}\\..` })
  check('inspect_folder: caminho com ".." que resolve para a raiz do repositório devolve o caminho normalizado, sem ".."', dotdot.ok?.path === P('alpha'), dotdot)
  const rootInspect = await invoke('inspect_folder', { path: DRIVE_ROOT })
  check('inspect_folder: raiz de unidade é aceita como pasta (sem "Informe o caminho completo"), preserva a barra final e não tem branch nem remoto', rootInspect.ok?.path === DRIVE_ROOT && rootInspect.ok.name === DRIVE_ROOT && rootInspect.ok.branch === null && rootInspect.ok.remoteUrl === null, rootInspect)
  const plainFolders = [['pasta sem git', P('sem-git'), 'sem-git'], ['pasta com .git corrompido', P('corrompido'), 'corrompido'], ['subpasta de repositório', P('alpha', 'sub'), 'sub']]
  for (const [label, path, name] of plainFolders) {
    const plain = await invoke('inspect_folder', { path })
    check(`inspect_folder: ${label} é aceita, com nome da pasta, sem branch e sem remoto`, plain.ok?.path === path && plain.ok.name === name && plain.ok.branch === null && plain.ok.remoteUrl === null, plain)
  }
  const missingDotdot = await invoke('inspect_folder', { path: `${DRIVE_ROOT}${MISSING_DIR}\\sub\\..` })
  check('inspect_folder: caminho com ".." sob a raiz da unidade normaliza para a pasta pai (o erro traz o caminho sem "..")', errCode(missingDotdot) === 'FolderNotFound' && missingDotdot.err.path === `${DRIVE_ROOT}${MISSING_DIR}`, missingDotdot)
  const gone = await invoke('inspect_folder', { path: P('nao-existe') })
  check('inspect_folder: FolderNotFound com path', errCode(gone) === 'FolderNotFound' && gone.err.path === P('nao-existe'), gone)

  const empty = await invoke('create_project', folderInput(P('alpha'), '   '))
  check('create_project: nome vazio devolve "O nome do projeto não pode ser vazio."', errCode(empty) === 'Db' && empty.err.message === 'O nome do projeto não pode ser vazio.', empty)
  const badIcons = []
  for (const icon of ['', 'ABC', 'A', 'Folder', 'folder ', 'inexistente']) {
    const result = await invoke('create_project', folderInput(P('alpha'), 'Alpha', icon))
    badIcons.push([icon, errCode(result), result.err?.message])
  }
  check('create_project: chave fora do catálogo (vazia, letras, caixa diferente, espaço, desconhecida) é recusada com o erro previsto', badIcons.every(([, code, message]) => code === 'InvalidIcon' && message === ICON_NOT_IN_CATALOG), badIcons)
  const badIconGithub = await invoke('create_project', githubInput({ repo: 'octo/semicone', parent: P('parent'), symbol: 'inexistente' }))
  check('create_project GitHub com ícone fora do catálogo falha antes do clone', errCode(badIconGithub) === 'InvalidIcon' && badIconGithub.err.message === ICON_NOT_IN_CATALOG && !existsSync(P('parent', 'semicone')), badIconGithub)
  check('ícone/nome inválidos não gravam linha', (await projectsDb()).length === 2, await projectsDb())
  const ok = await invoke('create_project', folderInput(P('alpha'), 'Alpha', ICON_OTHER))
  check('create_project: pasta válida grava com a chave do ícone e origem pasta', ok.ok?.name === 'Alpha' && ok.ok.symbol === ICON_OTHER && ok.ok.originKind === 'folder' && ok.ok.originRepo === null && ok.ok.selected === false, ok)
  const dup = await invoke('create_project', folderInput(`${P('alpha')}\\`, 'Alpha 2'))
  check('create_project: mesma pasta com barra final é ProjectAlreadyAdded', errCode(dup) === 'ProjectAlreadyAdded' && dup.err.path === P('alpha'), dup)
  const dupAlias = await invoke('create_project', folderInput(`${P('alpha', 'sub')}\\..`, 'Alpha alias'))
  const alphaRows = (await projectsDb()).filter((row) => row.path === P('alpha'))
  check('create_project: a mesma pasta escrita com ".." é a mesma linha (ProjectAlreadyAdded com o caminho normalizado, sem duplicar)', errCode(dupAlias) === 'ProjectAlreadyAdded' && dupAlias.err.path === P('alpha') && alphaRows.length === 1, { dupAlias, alphaRows })
  const long = await invoke('create_project', folderInput(LONG_DIR, 'Comprido'))
  check('create_project: caminho longo é aceito', long.ok !== undefined, long)
  const plainCreate = await invoke('create_project', folderInput(P('sem-git'), 'Sem git'))
  check('create_project: pasta comum (sem git) é aceita e grava com origem pasta', plainCreate.ok?.path === P('sem-git') && plainCreate.ok.originKind === 'folder' && (await projectsDb()).filter((row) => row.path === P('sem-git')).length === 1, plainCreate)

  const parallelA = invoke('create_project', githubInput({ repo: 'octo/lento', parent: P('parent') }))
  setScenario(`demora:${PARALLEL_DELAY_S}`)
  const parallelB = await invoke('create_project', githubInput({ repo: 'octo/outro', parent: P('parent') }))
  check('dois create_project ao mesmo tempo: o segundo recebe CreateInProgress', errCode(parallelB) === 'CreateInProgress', parallelB)
  const resolvedA = await parallelA
  check('o primeiro create_project termina bem e a pasta do primeiro continua lá', resolvedA.ok?.originRepo === 'octo/lento' && isGitRepo(P('parent', 'lento')) && !existsSync(P('parent', 'outro')), resolvedA)
  setScenario('ok')
}

async function backendGithub() {
  clearCalls()
  setScenario('ok')
  for (const [ref, full] of [
    ['octo/hello', 'octo/hello'],
    ['https://github.com/octo/hello', 'octo/hello'],
    ['https://github.com/octo/hello.git', 'octo/hello'],
    ['https://github.com/octo/hello/', 'octo/hello'],
    ['git@github.com:octo/hello.git', 'octo/hello'],
  ]) {
    const info = await invoke('inspect_github_repo', { repo: ref })
    check(`inspect_github_repo: referência "${ref}"`, info.ok?.fullName === full && info.ok.name === 'hello' && info.ok.defaultBranch === 'main' && info.ok.isFork === false && info.ok.url === 'https://github.com/octo/hello', info)
  }
  const empty = await invoke('inspect_github_repo', { repo: 'octo/vazio' })
  check('inspect_github_repo: repositório vazio (defaultBranchRef nulo) devolve defaultBranch nulo', empty.ok?.defaultBranch === null, empty)
  clearCalls()
  for (const bad of ['-x/y', 'a b/c', 'a/b;c', 'a/..', 'só-um-nome', '', '-rf/x', 'a/b c', 'a/$(x)']) {
    const result = await invoke('inspect_github_repo', { repo: bad })
    check(`inspect_github_repo: referência inválida ${JSON.stringify(bad)} é InvalidRepoRef`, errCode(result) === 'InvalidRepoRef', result)
  }
  check('nenhuma referência inválida chegou ao "gh repo view"', callsMatching('repo view').length === 0, readCalls())
  setScenario('sem-login')
  const login = await invoke('inspect_github_repo', { repo: 'octo/hello' })
  check('inspect_github_repo: gh sem login é GhNotAuthenticated', errCode(login) === 'GhNotAuthenticated', login)
  setScenario('repo-inexistente')
  const missing = await invoke('inspect_github_repo', { repo: 'octo/hello' })
  check('inspect_github_repo: repositório inexistente ou privado é RepoNotFound com repo', errCode(missing) === 'RepoNotFound' && missing.err.repo === 'octo/hello', missing)
  setScenario('gh-falha')
  const failed = await invoke('inspect_github_repo', { repo: 'octo/hello' })
  check('inspect_github_repo: falha qualquer do gh é GhFailed com o stderr', errCode(failed) === 'GhFailed' && failed.err.message.includes('erro interno simulado'), failed)
  setScenario('ok')

  clearCalls()
  const link = await invoke('create_project', githubInput({ repo: 'octo/hello', parent: P('parent'), name: 'Hello' }))
  const linkDir = P('parent', 'hello')
  check('GitHub link: clona em parentDir/<nome>, grava com origem github e origin_repo', link.ok?.path === linkDir && link.ok.originKind === 'github' && link.ok.originRepo === 'octo/hello' && isGitRepo(linkDir), link)
  check('GitHub link: o gh recebeu "repo clone owner/nome <destino>"', callsMatching(`repo clone octo/hello ${linkDir}`).length === 1, readCalls())
  const withBranch = await invoke('create_project', githubInput({ repo: 'octo/ramo', parent: P('parent'), branch: 'feature' }))
  const branchNow = spawnSync('git', ['-C', P('parent', 'ramo'), 'branch', '--show-current'], { encoding: 'utf8' }).stdout.trim()
  check('GitHub link com branch: o clone fica na branch informada', withBranch.ok !== undefined && branchNow === 'feature', { withBranch, branchNow })
  clearCalls()
  const fork = await invoke('create_project', githubInput({ repo: 'octo/forked', mode: 'fork', parent: P('parent'), name: 'Forked' }))
  check('GitHub fork: grava o clone local em parentDir/<nome> com origem github', fork.ok?.path === P('parent', 'forked') && fork.ok.originRepo === 'octo/forked' && isGitRepo(P('parent', 'forked')), fork)
  check('GitHub fork: o gh recebeu "repo fork owner/nome --clone" com a pasta de destino como diretório atual', callsMatching(`${P('parent')}|repo fork octo/forked --clone`).length === 1, readCalls())

  const before = (await projectsDb()).length
  const exists = await invoke('create_project', githubInput({ repo: 'octo/ja-existe', parent: P('parent-existente') }))
  const occupied = await invoke('create_project', githubInput({ repo: 'octo/ocupado', parent: P('parent-existente') }))
  check('destino existente (pasta vazia e pasta não vazia): DestinationExists sem mexer na pasta', errCode(exists) === 'DestinationExists' && errCode(occupied) === 'DestinationExists' && existsSync(P('parent-existente', 'ocupado', 'arquivo.txt')) && existsSync(P('parent-existente', 'ja-existe')), { exists, occupied })
  const noParent = await invoke('create_project', githubInput({ repo: 'octo/x', parent: P('nao-existe') }))
  const fileParent = await invoke('create_project', githubInput({ repo: 'octo/x', parent: P('arquivo.txt') }))
  check('pasta de destino inexistente e arquivo: FolderNotFound e NotADirectory', errCode(noParent) === 'FolderNotFound' && errCode(fileParent) === 'NotADirectory', { noParent, fileParent })
  clearCalls()
  const noName = await invoke('create_project', githubInput({ repo: 'octo/semnome', parent: P('parent'), name: '  ' }))
  check('nome vazio no GitHub falha antes do clone, sem diretório', errCode(noName) === 'Db' && !existsSync(P('parent', 'semnome')) && callsMatching('repo clone').length === 0, noName)
  const badBranches = []
  for (const branch of ['nope', '-x', 'a b']) {
    const result = await invoke('create_project', githubInput({ repo: 'octo/rb', parent: P('parent'), branch }))
    badBranches.push([branch, errCode(result), result.err?.branch, existsSync(P('parent', 'rb'))])
  }
  check('branch inexistente, com "-" inicial ou com espaço: BranchNotFound e destino removido', badBranches.every(([, code, branch, dir]) => code === 'BranchNotFound' && branch !== undefined && dir === false), badBranches)
  check('branch com "-" ou espaço nem chega a clonar (só "nope" clona)', callsMatching('repo clone octo/rb').length === 1, readCalls())
  setScenario('clone-falha')
  const cloneFail = await invoke('create_project', githubInput({ repo: 'octo/quebra', parent: P('parent') }))
  check('falha de clone: CloneFailed com o stderr e sem diretório residual', errCode(cloneFail) === 'CloneFailed' && cloneFail.err.message.includes('Could not resolve host') && !existsSync(P('parent', 'quebra')), cloneFail)
  setScenario('ok')
  const invalidRef = await invoke('create_project', githubInput({ repo: '-x/y', parent: P('parent') }))
  check('create_project revalida: referência inválida é InvalidRepoRef sem chamar o gh de clone', errCode(invalidRef) === 'InvalidRepoRef', invalidRef)
  const sameHello = await invoke('create_project', githubInput({ repo: 'octo/hello', parent: P('parent') }))
  check('create_project no mesmo destino de um projeto já criado: DestinationExists', errCode(sameHello) === 'DestinationExists', sameHello)
  rmSync(linkDir, { recursive: true, force: true })
  const taken = await invoke('create_project', githubInput({ repo: 'octo/hello', parent: P('parent') }))
  check('falha do banco depois do clone (caminho já cadastrado): ProjectAlreadyAdded e o clone novo é removido', errCode(taken) === 'ProjectAlreadyAdded' && !existsSync(linkDir), taken)
  const total = (await projectsDb()).length
  check('erros do GitHub não gravaram linhas novas além dos projetos criados com sucesso', total === before, { before, total })
}

async function backendVinculo() {
  clearCalls()
  for (const { dir, remotes, expected, label } of LINK_CASES) {
    const info = await invoke('inspect_folder', { path: P(dir) })
    const origin = remotes.origin ?? null
    check(`inspect_folder, ${label}: githubRepo ${JSON.stringify(expected)} e remoteUrl ${JSON.stringify(origin)}`, info.ok?.githubRepo === expected && info.ok.remoteUrl === origin, info)
  }
  const sub = await invoke('inspect_folder', { path: LINKED_SUBDIR })
  check('inspect_folder, subpasta de repositório com origin GitHub: não vincula (githubRepo, remoteUrl e branch nulos)', sub.ok?.githubRepo === null && sub.ok.remoteUrl === null && sub.ok.branch === null, sub)
  for (const { dir, expected, label } of LINK_CASES) {
    const created = await invoke('create_project', folderInput(P(dir), dir))
    const row = (await projectsDb()).find((item) => item.path === P(dir))
    const kind = expected === null ? 'folder' : 'github'
    check(`create_project, ${label}: grava ${kind}/${JSON.stringify(expected)} no banco`, created.ok?.originKind === kind && created.ok.originRepo === expected && row?.origin_kind === kind && row.origin_repo === expected, { created, row })
  }
  const subCreated = await invoke('create_project', folderInput(LINKED_SUBDIR, 'sub'))
  const subRow = (await projectsDb()).find((item) => item.path === LINKED_SUBDIR)
  check('create_project, subpasta do repositório vinculado: grava folder/NULL', subCreated.ok?.originKind === 'folder' && subRow?.origin_kind === 'folder' && subRow.origin_repo === null, { subCreated, subRow })
  const again = await invoke('create_project', folderInput(`${P('v-https-git')}\\`, 'Repetida'))
  const rows = (await projectsDb()).filter((item) => item.path === P('v-https-git'))
  check('mesma pasta vinculada duas vezes: ProjectAlreadyAdded e a linha github/acme/loja segue única', errCode(again) === 'ProjectAlreadyAdded' && rows.length === 1 && rows[0].origin_kind === 'github' && rows[0].origin_repo === LINKED_REPO, { again, rows })
  check('vínculo é local: nenhuma chamada ao gh (nem rede) para inspecionar ou criar pastas', readCalls().length === 0, readCalls())
}

async function uiVinculo() {
  await wizardReset()
  await openWizard()
  await setField('field-path', P(UI_LINKED_DIR))
  check('vínculo na tela, passo 1: sem rótulo antes de escolher a pasta', (await linkedLabel()) === null)
  await click('step-choose')
  await waitFor(q('step-continue'), 'passo 2 da pasta vinculada')
  check('vínculo na tela: "Escolher" guarda acme/loja como repositório vinculado', (await wizardState()).linkedRepo === LINKED_REPO, await wizardState())
  await click('step-back')
  check(`vínculo na tela, passo 1: mostra "${LINKED_LABEL} · ${LINKED_REPO}"`, (await linkedLabel()) === `${LINKED_LABEL} · ${LINKED_REPO}`, await linkedLabel())
  await setField('field-path', P('alpha'))
  check('trocar a pasta no passo 1 apaga o rótulo de vínculo', (await linkedLabel()) === null && (await wizardState()).linkedRepo === null, await wizardState())
  await click('step-choose')
  await goToStep3()
  check('pasta sem remoto no passo 3: sem rótulo de vínculo', (await linkedLabel()) === null)
  await click('step-back')
  await click('step-back')
  await setField('field-path', P(UI_LINKED_DIR))
  await click('step-choose')
  await goToStep3()
  check(`vínculo na tela, passo 3: mostra "${LINKED_LABEL} · ${LINKED_REPO}"`, (await linkedLabel()) === `${LINKED_LABEL} · ${LINKED_REPO}`, await linkedLabel())
  await click('step-back')
  await click('step-back')
  check('voltar ao passo 1 com a mesma pasta mantém o rótulo', (await linkedLabel()) === `${LINKED_LABEL} · ${LINKED_REPO}`, await linkedLabel())
  await fillGithubStep({ repo: 'octo/hello', parent: P('parent-ui') })
  await goToStep3()
  const stale = await wizardState()
  check('trocar a origem para GitHub não deixa o rótulo da pasta antiga: sem linked-repo, sem "Vinculado ao GitHub" e linkedRepo nulo', (await linkedLabel()) === null && !(await bodyText()).includes(LINKED_LABEL) && stale.originKind === 'github' && stale.linkedRepo === null, stale)
  await click('step-back')
  await click('step-back')
  await click('origin-folder')
  check('voltar de GitHub para Pasta não ressuscita o rótulo antigo', (await linkedLabel()) === null, await linkedLabel())
  await wizardReset()

  clearCalls()
  const railBefore = (await railProjects()).map((item) => item.name)
  await openWizard()
  await fillFolderStep(P(UI_LINKED_DIR), ICON_PICKED)
  await goToStep3()
  await createAndWait()
  await waitFor(`${q('new-project')} && [...document.querySelectorAll('${sel('project-card')}')].some((card) => card.querySelector('b')?.textContent.trim() === '${UI_LINKED_DIR}')`, 'cartão do projeto vinculado')
  const created = (await cards()).find((card) => card.name === UI_LINKED_DIR)
  check(`vínculo na tela: o cartão novo mostra nome, ícone escolhido, caminho e selo "${LINKED_BADGE}"`, sameJson(created, { name: UI_LINKED_DIR, iconPath: ICON_PATHS[ICON_PICKED], path: P(UI_LINKED_DIR), badge: LINKED_BADGE }), created)
  const row = (await projectsDb()).find((item) => item.path === P(UI_LINKED_DIR))
  check('vínculo na tela: o banco grava origem github, origin_repo acme/loja e o ícone escolhido', row?.origin_kind === 'github' && row.origin_repo === LINKED_REPO && row.symbol === ICON_PICKED, row)
  const rail = await railProjects()
  check('trilho: antes de criar não tinha o projeto; depois, sem reiniciar o app, mostra "loja" com o ícone escolhido', !railBefore.includes(UI_LINKED_DIR) && sameJson(rail.find((item) => item.name === UI_LINKED_DIR), { name: UI_LINKED_DIR, iconPath: ICON_PATHS[ICON_PICKED] }), { railBefore, rail })
  check('vínculo na tela funciona sem gh nem rede: nenhuma chamada ao gh falso', readCalls().length === 0, readCalls())
  const regression = (await cards()).find((card) => card.name === 'hello')
  check('regressão do clone GitHub: o projeto clonado segue com origem github e selo "GitHub · octo/hello"', regression?.badge === 'GitHub · octo/hello' && (await projectsDb()).find((item) => item.path === P('parent-ui', 'hello'))?.origin_kind === 'github', regression)
}

async function uiGithub() {
  mkdirSync(P('parent-ui'), { recursive: true })
  clearCalls()
  setScenario('ok')
  await openWizard()
  await click('origin-github')
  await waitFor(q('field-repo'), 'campos do GitHub')
  const fields = await evaluate(`['field-repo', 'mode-link', 'mode-fork', 'field-parent', 'field-branch', 'field-name', 'field-symbol', 'field-description', ...${JSON.stringify(ICON_KEYS.map((key) => `project-icon-${key}`))}].every((id) => document.querySelector('[data-testid="' + id + '"]') !== null) && document.body.innerText.includes('Começar de')`)
  check('GitHub: campos repositório, Link/Fork, destino, branch, nome, ícones, descrição e "Começar de" presentes', fields === true)
  await setField('field-repo', 'octo/hello')
  await click('step-choose')
  await waitFor(`${q('field-parent')}?.querySelector('[role="alert"]')`, 'erro de destino obrigatório')
  check('GitHub: sem pasta de destino, "Escolher" mostra "Escolha a pasta de destino." e não avança', (await fieldAlert('field-parent')) === 'Escolha a pasta de destino.' && (await wizardState()).step === 1, await fieldAlert('field-parent'))
  const uiErrors = [
    ['gh não autenticado', 'sem-login', 'octo/hello', 'O GitHub CLI não está autenticado. Rode gh auth login.'],
    ['referência inválida', 'ok', 'a b/c', 'Referência de repositório inválida: use owner/nome ou o link do GitHub.'],
    ['repositório inexistente', 'repo-inexistente', 'octo/hello', 'O repositório octo/hello não existe ou você não tem acesso.'],
  ]
  for (const [label, scenario, repo, message] of uiErrors) {
    setScenario(scenario)
    await setField('field-repo', repo)
    await setField('field-parent', P('parent-ui'))
    await click('step-choose')
    await waitFor(`${q('field-repo')}?.querySelector('[role="alert"]')`, `erro: ${label}`)
    const alert = await fieldAlert('field-repo')
    check(`GitHub na tela, ${label}: mensagem sob o campo repositório e sem avançar`, alert === message && (await wizardState()).step === 1, alert)
  }
  setScenario('ok')

  // link com sucesso
  await setField('field-repo', 'octo/hello')
  await setField('field-parent', P('parent-ui'))
  await click('step-choose')
  await waitFor(q('step-continue'), 'passo 2 do GitHub')
  const state = await wizardState()
  check('GitHub: "Escolher" avança e sugere o nome "hello" e usa o ícone padrão', state.step === 2 && state.name === 'hello' && state.symbol === ICON_DEFAULT, state)
  await goToStep3()
  const summary = await evaluate('document.querySelector("aside")?.innerText ?? ""')
  check('passo 3 (GitHub): resumo mostra repositório, destino e tipo GitHub', summary.includes('octo/hello') && summary.includes(P('parent-ui')) && summary.includes('GitHub'), summary)
  await click('step-create')
  await waitFor(`${q('new-project')} && document.querySelectorAll('${sel('project-card')}').length > 0`, 'lista após clonar')
  const listed = await cards()
  const hello = listed.find((card) => card.path === P('parent-ui', 'hello'))
  check('GitHub link: o cartão mostra nome, ícone padrão, caminho do clone e selo "GitHub · octo/hello"', sameJson(hello, { name: 'hello', iconPath: ICON_PATHS[ICON_DEFAULT], path: P('parent-ui', 'hello'), badge: 'GitHub · octo/hello' }), hello)
  check('GitHub link pela tela: pasta clonada existe e é repositório git', isGitRepo(P('parent-ui', 'hello')))

  // erro de criação (destino existente) fica no passo 3, sem diretório novo
  const text = await wizardCreate({ kind: 'github', repo: 'octo/hello', parent: P('parent-ui') }, true)
  check('GitHub: destino existente na criação mostra erro específico no passo 3 e mantém o assistente', text.includes(`A pasta de destino ${P('parent-ui', 'hello')} já existe.`) && (await wizardState()).step === 3, text.slice(-160))
  await wizardReset()
  setScenario('clone-falha')
  const failText = await wizardCreate({ kind: 'github', repo: 'octo/quebra', parent: P('parent-ui') }, true)
  check('GitHub: falha de clone mostra o erro no passo 3 e não deixa diretório', failText.includes('Não foi possível clonar octo/quebra') && !existsSync(P('parent-ui', 'quebra')), failText.slice(-200))
  setScenario('ok')
  await wizardReset()
  const branchText = await wizardCreate({ kind: 'github', repo: 'octo/rb2', parent: P('parent-ui'), branch: 'nope' }, true)
  check('GitHub: branch inexistente mostra "A branch nope não existe em octo/rb2." e remove o clone', branchText.includes('A branch nope não existe em octo/rb2.') && !existsSync(P('parent-ui', 'rb2')), branchText.slice(-160))
  await wizardReset()
  clearCalls()
  await wizardCreate({ kind: 'github', repo: 'octo/forkui', mode: 'fork', parent: P('parent-ui') }, false)
  check('GitHub fork pela tela: executa "repo fork" e grava o clone local', callsMatching('repo fork octo/forkui --clone').length === 1 && isGitRepo(P('parent-ui', 'forkui')), readCalls())
  await wizardCreate({ kind: 'github', repo: 'octo/ramoui', parent: P('parent-ui'), branch: 'feature' }, false)
  const uiBranch = spawnSync('git', ['-C', P('parent-ui', 'ramoui'), 'branch', '--show-current'], { encoding: 'utf8' }).stdout.trim()
  check('GitHub link com branch pela tela: o clone fica na branch informada', uiBranch === 'feature', uiBranch)
  await wizardReset()
}

async function listaFinal() {
  await backToList()
  const listed = await cards()
  const db = await projectsDb()
  check('lista: um cartão por linha do banco, na mesma ordem', sameJson(listed.map((card) => card.path === 'Sem pasta definida' ? '' : card.path), db.map((row) => row.path)), listed.map((card) => card.name))
  const overflow = await evaluate('document.documentElement.scrollWidth - window.innerWidth')
  const pathOverflow = await evaluate(`[...document.querySelectorAll('${sel('project-card')}')].some((card) => card.scrollWidth > card.clientWidth + 1)`)
  check('lista com caminho longo: o cartão não estoura a janela nem a própria largura', overflow <= 0 && pathOverflow === false, { overflow, pathOverflow })
  const sampleCards = await evaluate(`document.querySelectorAll('${sel('sample-project-card')}').length`)
  check('lista: nenhum cartão de exemplo depois dos reais', sampleCards === 0, sampleCards)
  const rail = await railProjects()
  check('trilho: um item por linha do banco, na mesma ordem, com o ícone gravado em symbol', sameJson(rail, expectedRail(db)), { rail, db: db.map((row) => [row.name, row.symbol]) })
  const cardOf = `[...document.querySelectorAll('${sel('project-card')}')].find((card) => card.querySelector('b')?.textContent.trim() === '${UI_LINKED_DIR}')`
  await evaluate(`${cardOf}.scrollIntoView({ block: 'center' })`)
  await sleep(SETTLE_MS)
  await shoot(SCREENSHOT_LIST)
  await expandRail()
  await evaluate(`document.querySelector('nav[aria-label="Projetos"] button[aria-label="${UI_LINKED_DIR}"]').scrollIntoView({ block: 'center' })`)
  await sleep(SETTLE_MS)
  await shoot(SCREENSHOT_RAIL, `document.querySelector('nav[aria-label="Workspace"]').parentElement`)
  await collapseRail()
  const logs = await evaluate('window.__e2eErrors ?? []')
  check('console: nenhum erro de página durante o roteiro', sameJson(logs, []), logs)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return undefined
  const table = { pre: PRE, post: POST, run: RUN }[MODE]
  const step = table?.[PHASE]
  if (step === undefined) throw new Error(`modo/fase desconhecidos: ${MODE} ${PHASE}`)
  if (MODE !== 'run') return step()
  await cdp.connect()
  try {
    await waitForAppMount()
    await evaluate(`window.__e2eErrors = []; window.addEventListener('error', (event) => window.__e2eErrors.push(event.message)); window.addEventListener('unhandledrejection', (event) => window.__e2eErrors.push(String(event.reason?.message ?? event.reason)))`)
    await sleep(SETTLE_MS * 2)
    await step()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
