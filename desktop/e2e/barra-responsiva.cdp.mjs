// E2E: balões da barra e coluna de canais/threads conforme a largura da janela. Uso (via barra-responsiva-rodar.sh):
// node e2e/barra-responsiva.cdp.mjs <pre|run|post|report|restore> <fase>
// Formas de falha cobertas: o painel de decisões cortado na borda direita da janela estreita, o balão de memória
// coberto pelo painel que recuou para caber, e a coluna
// de canais/threads larga demais em janela estreita ou sem crescer quando a janela aumenta.
import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, dismissCornerOverlays, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio, STEP_TIMEOUT_MS } from './orq-aceite-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2ebarresp'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-barra-responsiva'
const FOLDER_NAME = 'vokia-e2e-barresp'
const ACTIVE_MODEL = 'claude-haiku-5-5'
const SIDEBAR_WIDTH_KEY = 'vokia:team-sidebar-width'
const WIDE = 1400
const NARROW = 940
const MID = 1100
const NARROWEST = 760
const VIEWPORT_HEIGHT = 760
const SETTLE_MS = 400
const EDGE_TOLERANCE_PX = 1
const SIDEBAR_MIN_PX = 160
// Na janela estreita a coluna fica no mínimo ou logo acima dele (22% da página, sem a navegação lateral).
const SIDEBAR_NARROW_MAX_PX = 172
const SIDEBAR_MAX_PX = 256
const DECISION = { kind: 'escolha', title: 'Banco do cache', detail: 'Escolha o banco do cache local.', options: ['SQLite', 'Arquivo JSON'] }
const REVIEW = JSON.stringify({ memories: [{ op: 'add', fact: 'O usuário decidiu guardar o cache local em SQLite, não em arquivo JSON.', rationale: 'decisão do usuário', category: 'decision' }], skill: null })
const DECISIONS_PANEL = '[data-testid="decision-panel"]'
const MEMORY_POPOVER = '[data-testid="memory-suggestions-popover"]'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-barra-responsiva.md',
  title: 'Balões da barra e coluna de canais responsivos',
  scriptName: 'barra-responsiva.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/barra-responsiva-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, send, clickElement } = cdp
const fakeDir = process.env.FAKE_CLAUDE_DIR
const apoio = createApoio({ cdp, fakeDir, folderName: FOLDER_NAME })

// Uma decisão pendente do líder e uma sugestão de memória da revisão real, os dois pelo CLI falso.
async function setupPending() {
  const folder = join(tmpdir(), `${FOLDER_NAME}-${Date.now()}`)
  mkdirSync(folder, { recursive: true })
  const created = await apoio.ok('create_project', { input: { name: FOLDER_NAME, symbol: 'folder', description: '', origin: { kind: 'folder', path: folder } } })
  const projectId = created.id
  await apoio.ok('select_project', { id: projectId })
  await apoio.ok('set_active_llm', { cli: 'claude', model: ACTIVE_MODEL })
  for (const provider of await apoio.ok('list_providers', {})) {
    if (provider.id === 'claude') await apoio.ok('save_provider', { config: { ...provider, tiers: { ...provider.tiers, basic: ACTIVE_MODEL } } })
    else await apoio.ok('set_provider_enabled', { id: provider.id, enabled: false, reason: null })
  }
  const leader = (await apoio.ok('get_orchestration', { projectId })).settings.leaderAgent
  apoio.prepareFake()
  writeFileSync(join(fakeDir, 'fake-config.json'), JSON.stringify({ script: [`ferramentas ${JSON.stringify([['request_decision', DECISION]])}`, REVIEW, REVIEW, REVIEW] }))
  await apoio.sendAndWait(projectId, leader, 'qual banco uso para o cache local?')
  await apoio.ok('run_memory_review', { args: { projectId, trigger: 'manual' } })
  await evaluate(`${STORE('appPreferences')}.setActionBarMode('always-open')`)
  await evaluate(`localStorage.removeItem('${SIDEBAR_WIDTH_KEY}')`)
  await dismissCornerOverlays(evaluate)
  await evaluate(`(async () => { const projects = ${STORE('projects')}; await projects.load(); await projects.select(${projectId}); ${STORE('navigation')}.openConversation() })()`)
  const onPage = await waitUntil(() => evaluate(`!!document.querySelector('[role="separator"][aria-orientation="vertical"]')`), STEP_TIMEOUT_MS)
  check('preparo: página de conversas com a coluna de canais/threads', onPage === true, { onPage })
  const ready = await waitUntil(() => evaluate(`${STORE('learningSuggestions')}.pendingCount > 0 && ${STORE('decisions')}.pendingCount > 0`), STEP_TIMEOUT_MS)
  check('preparo: decisão e sugestão de memória pendentes', ready === true, { ready })
}

async function resize(width) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: VIEWPORT_HEIGHT, deviceScaleFactor: 1, mobile: false })
  await sleep(SETTLE_MS)
}

const box = (selector) => `(() => { const el = document.querySelector('${selector}'); if (!el) return null; const r = el.getBoundingClientRect(); return { left: r.left, right: r.right } })()`

async function layout() {
  return evaluate(`({
    viewport: window.innerWidth,
    decisions: ${box(DECISIONS_PANEL)},
    memory: ${box(MEMORY_POPOVER)},
    sidebar: document.querySelector('[role="separator"][aria-orientation="vertical"]')?.closest('aside')?.getBoundingClientRect().width ?? null,
  })`)
}

async function open(button, selector) {
  if (await evaluate(`!!document.querySelector('${selector}')`)) return
  await clickElement(`document.querySelector('[data-testid="${button}"]')`)
  await sleep(SETTLE_MS)
}

const inside = (rect, viewport) => rect === null || (rect.left >= -EDGE_TOLERANCE_PX && rect.right <= viewport + EDGE_TOLERANCE_PX)
const overlap = (a, b) => a !== null && b !== null && a.left < b.right - EDGE_TOLERANCE_PX && b.left < a.right - EDGE_TOLERANCE_PX

async function popovers() {
  await resize(WIDE)
  await open('memory-suggestions-button', MEMORY_POPOVER)
  await open('decisions-button', DECISIONS_PANEL)
  const wide = await layout()
  check(`${WIDE}px: painel de decisões aberto, balões dentro da janela e sem se cobrir`, wide.decisions !== null && inside(wide.decisions, wide.viewport) && inside(wide.memory, wide.viewport) && !overlap(wide.decisions, wide.memory), wide)

  await resize(NARROWEST)
  const narrow = await layout()
  check(`${NARROWEST}px: o painel de decisões recua para dentro da janela e não cobre o balão de memória`, narrow.decisions !== null && inside(narrow.decisions, narrow.viewport) && inside(narrow.memory, narrow.viewport) && !overlap(narrow.decisions, narrow.memory), narrow)

  await open('memory-suggestions-button', MEMORY_POPOVER)
  const memoryFirst = await layout()
  check(`${NARROWEST}px: abrir a memória com o painel recuado fecha o painel, e o balão fica dentro da janela`, memoryFirst.memory !== null && inside(memoryFirst.memory, memoryFirst.viewport) && !overlap(memoryFirst.decisions, memoryFirst.memory), memoryFirst)
}

async function sidebar() {
  const widths = {}
  for (const width of [NARROW, MID, WIDE]) {
    await resize(width)
    widths[width] = (await layout()).sidebar
  }
  check(`${NARROW}px: coluna de canais/threads retraída, no mínimo ou logo acima`, widths[NARROW] >= SIDEBAR_MIN_PX - EDGE_TOLERANCE_PX && widths[NARROW] <= SIDEBAR_NARROW_MAX_PX, widths)
  check('coluna cresce com a janela até o tamanho normal, sem passar dele', widths[NARROW] < widths[MID] && widths[MID] < widths[WIDE] && Math.abs(widths[WIDE] - SIDEBAR_MAX_PX) <= EDGE_TOLERANCE_PX, widths)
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
    await setupPending()
    await popovers()
    await sidebar()
    await resize(NARROW)
    await send('Page.captureScreenshot', { format: 'png' }).then(({ data }) => writeFileSync(join(OUT_DIR, `janela-${NARROW}.png`), Buffer.from(data, 'base64')))
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    cdp.close()
  }
}

await main()
