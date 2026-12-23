// E2E: revisão de memória pelo app real com o CLI falso no papel do revisor. Uso (via memoria-revisao-rodar.sh):
// node e2e/memoria-revisao.cdp.mjs <pre|run|post|report|restore> <fase>
// Formas de falha cobertas: o revisor rodando na pasta do app e lendo o CLAUDE.md dela (a regra de outro repositório
// vira memória do projeto), a CLI carregando as setting sources do usuário, e a sugestão que só repete o CLAUDE.md
// do projeto. O controle é o fato novo, que precisa continuar virando sugestão.
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createCdp, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio, jsonLines, STEP_TIMEOUT_MS } from './orq-aceite-comum.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2ememrev'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-memoria-revisao'
const FOLDER_NAME = 'vokia-e2e-memrev'
const ACTIVE_MODEL = 'claude-haiku-5-5'
const PROJECT_SYMBOL = 'folder'
const REVIEWER_ROLES = ['revisor silencioso', 'silent reviewer']
const SETTING_SOURCES_FLAG = '--setting-sources'
// A pasta de onde o app roda no E2E fica dentro deste repositório, que tem CLAUDE.md na raiz.
const APP_REPO = resolve('..').toLowerCase()
const RULE = '- `src/api/`: mantenha `tools/list` enxuto. Os agentes pagam esses tokens a cada sessão. Funcionalidade que não precise estar sempre à vista entra por `commands/list` e `commands/call`, não como tool nova. O payload tem teto em bytes (`TOOLS_LIST_MAX_BYTES` em `src/api/tools.ts`).'
const COPIED = 'Projeto: `commands/list` e `commands/call` são o caminho para funcionalidade fora de `tools/list`; tools novas aumentam o payload pago a cada sessão. Teto em bytes em `TOOLS_LIST_MAX_BYTES` (src/api/tools.ts).'
const FRESH = 'O usuário decidiu que cupons expirados continuam visíveis no histórico do cliente, só sem aplicar desconto.'
const REVIEW = JSON.stringify({
  memories: [
    { op: 'add', fact: COPIED, rationale: 'convenção repetida no CLAUDE.md', category: 'convention' },
    { op: 'add', fact: FRESH, rationale: 'decisão do usuário', category: 'decision' },
  ],
  skill: null,
})

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-memoria-revisao.md',
  title: 'Revisão de memória sem instruções alheias nem cópia do CLAUDE.md',
  scriptName: 'memoria-revisao.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/memoria-revisao-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const fakeDir = process.env.FAKE_CLAUDE_DIR
const apoio = createApoio({ cdp, fakeDir, folderName: FOLDER_NAME })
const reviewerCalls = () => jsonLines(join(fakeDir, 'fake-log.jsonl')).filter((entry) => REVIEWER_ROLES.some((role) => entry.role?.includes(role)))

async function setupProject() {
  const folder = join(tmpdir(), `${FOLDER_NAME}-${Date.now()}`)
  mkdirSync(folder, { recursive: true })
  writeFileSync(join(folder, 'CLAUDE.md'), `# Diretrizes\n\n## Arquitetura\n\n${RULE}\n- Commits curtos no imperativo.\n`)
  const created = await apoio.ok('create_project', { input: { name: FOLDER_NAME, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  await apoio.ok('select_project', { id: created.id })
  await apoio.ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  const leader = (await apoio.ok('get_orchestration', { projectId: created.id })).settings.leaderAgent
  return { projectId: created.id, leader, folder }
}

async function review() {
  const { projectId, leader, folder } = await setupProject()
  // A primeira chamada é o turno do líder; as seguintes são do revisor (a cadência do app pode disparar uma antes da manual).
  apoio.prepareFake()
  writeFileSync(join(fakeDir, 'fake-config.json'), JSON.stringify({ script: ['Combinado: cupons expirados ficam no histórico, sem desconto.', REVIEW, REVIEW, REVIEW] }))
  await apoio.sendAndWait(projectId, leader, 'cupom expirado some do histórico? Prefiro que continue lá, sem desconto.')
  // Instalação nova não tem modelo "básico" em nenhum provedor (o catálogo vem do CLI real): sem isto o seletor do
  // revisor pula o claude. Os outros ficam desligados para só o CLI falso responder.
  for (const provider of await apoio.ok('list_providers', {})) {
    if (provider.id === 'claude') await apoio.ok('save_provider', { config: { ...provider, tiers: { ...provider.tiers, basic: ACTIVE_MODEL } } })
    else await apoio.ok('set_provider_enabled', { id: provider.id, enabled: false, reason: null })
  }
  const usage = await apoio.ok('get_plan_usage', {})
  writeFileSync(join(OUT_DIR, 'uso-antes-da-revisao.json'), JSON.stringify(usage, null, 2))
  const outcome = await apoio.ok('run_memory_review', { args: { projectId, trigger: 'manual' } })
  const pending = await waitUntil(async () => {
    const list = await apoio.ok('list_learning_suggestions', { args: { projectId, status: 'pending' } })
    return list.length > 0 ? list : null
  }, STEP_TIMEOUT_MS) ?? []

  const call = reviewerCalls()[0] ?? { cwd: '', argv: [] }
  const flag = call.argv.indexOf(SETTING_SOURCES_FLAG)
  check('revisor roda fora do repositório do app e fora do projeto', call.cwd !== '' && !call.cwd.toLowerCase().startsWith(APP_REPO) && !call.cwd.toLowerCase().startsWith(folder.toLowerCase()), { cwd: call.cwd, appRepo: APP_REPO, outcome, usage: usage.providers?.map((p) => [p.providerId, p.all?.length ?? null]) })
  check('revisor roda sem setting sources (nem CLAUDE.md nem memória do usuário)', flag >= 0 && call.argv[flag + 1] === '', call.argv)
  const contents = pending.map((suggestion) => suggestion.content)
  check('a repetição do CLAUDE.md do projeto não vira sugestão', !contents.includes(COPIED), contents)
  check('o fato novo, decidido pelo usuário, continua virando sugestão', contents.length === 1 && contents[0] === FRESH, contents)
}

async function main() {
  if (COMMAND === 'report') return kit.report()
  if (COMMAND === 'restore' || COMMAND === 'post') return
  if (COMMAND === 'pre') {
    resetDataDir()
    apoio.prepareFake()
    return
  }
  try {
    await cdp.connect()
    await cdp.waitForAppMount()
    await apoio.installEventCapture()
    await review()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
