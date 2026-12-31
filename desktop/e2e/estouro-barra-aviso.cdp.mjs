// E2E de estouro: decisão inline na barra estreita e botões do post-it "Limite esgotado". Uso (via estouro-barra-aviso-rodar.sh): node e2e/estouro-barra-aviso.cdp.mjs <pre|run|post|report> <fake>
// Os eventos entram pelo canal do Tauri; as medidas saem do DOM real. Falhas cobertas: botões saindo do bloco amarelo ou
// cobrindo o telefone, quarto botão ("Sempre git *"), e botão do post-it saindo do cartão com rótulo longo.
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, dismissCornerOverlays, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-estouro-barra-aviso'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eestouro'

const VOKIA_EVENT = 'vokia://event'
const SETTLE_MS = 500
const UI_TIMEOUT_MS = 8000
const PERMISSION_LIMIT_MS = 300000
const EDGE_TOLERANCE_PX = 1
const VIEWPORT_HEIGHT = 760
const WIDE = 1400
const WIDTHS = [WIDE, 820, 660]
const LONG_LABEL = 'Provedor personalizado com um nome comprido demais para caber numa linha'
const ASKING_AGENT = 'lumen'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-estouro-barra-aviso.md',
  title: 'Sem estouro na decisão inline da barra e no post-it de limite esgotado',
  scriptName: 'estouro-barra-aviso.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/estouro-barra-aviso-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, waitForAppMount } = cdp

let projectId = null
const emit = async (payload) => {
  await evaluate(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', ${JSON.stringify({ event: VOKIA_EVENT, payload })})`)
  await sleep(SETTLE_MS)
}

const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}

async function resize(width) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: VIEWPORT_HEIGHT, deviceScaleFactor: 1, mobile: false })
  await sleep(SETTLE_MS * 2)
}

// Botões que saem da caixa do bloco, controles da barra cobertos por eles e o que sobra para fora da pílula.
const inlineLayout = () => evaluate(`(() => {
  const inline = document.querySelector('[data-testid="permission-inline"]')
  if (!inline) return null
  const pill = inline.closest('form')
  // A inclinação do post-it infla a caixa medida: mede reto e devolve.
  inline.style.rotate = '0deg'
  const rect = (el) => el.getBoundingClientRect()
  const outside = (el, box) => {
    const r = rect(el)
    return r.left < box.left - ${EDGE_TOLERANCE_PX} || r.right > box.right + ${EDGE_TOLERANCE_PX} || r.top < box.top - ${EDGE_TOLERANCE_PX} || r.bottom > box.bottom + ${EDGE_TOLERANCE_PX}
  }
  const overlaps = (a, b) => a.left < b.right - ${EDGE_TOLERANCE_PX} && b.left < a.right - ${EDGE_TOLERANCE_PX} && a.top < b.bottom - ${EDGE_TOLERANCE_PX} && b.top < a.bottom - ${EDGE_TOLERANCE_PX}
  const inside = [...inline.querySelectorAll('button')]
  const others = [...pill.querySelectorAll('button')].filter((b) => !inline.contains(b) && rect(b).width > 0)
  const label = (b) => b.textContent.trim() || b.getAttribute('aria-label')
  const layout = {
    buttons: inside.map(label),
    outsideInline: inside.filter((b) => outside(b, rect(inline))).map(label),
    covered: others.filter((o) => inside.some((b) => overlaps(rect(b), rect(o)))).map(label),
    outsidePill: [inline, ...inside, ...others].filter((el) => outside(el, rect(pill))).map(label),
    inlineHeight: inline.offsetHeight,
    pill: { width: Math.round(rect(pill).width), height: Math.round(rect(pill).height) },
  }
  inline.style.rotate = ''
  return layout
})()`)

const clean = (layout) => layout !== null && layout.outsideInline.length === 0 && layout.covered.length === 0 && layout.outsidePill.length === 0

async function checkInline(rootCommand, id) {
  await emit({
    type: 'permission', id, projectId, agent: ASKING_AGENT, tool: 'Bash', detail: 'git tag etiqueta-lenta',
    expiresAt: Date.now() + PERMISSION_LIMIT_MS, approvedBefore: 0, ...(rootCommand && { rootCommand }),
  })
  const variant = rootCommand ? 'com "Sempre git *"' : 'com três botões'
  for (const width of WIDTHS) {
    await resize(width)
    await waitUntil(() => evaluate(`!!document.querySelector('[data-testid="permission-inline"]')`), UI_TIMEOUT_MS)
    const layout = await inlineLayout()
    check(`${width}px ${variant}: nada sai do bloco nem da pílula, e nada é coberto`, clean(layout), layout)
    if (width === WIDE) check(`${width}px ${variant}: com espaço, o bloco segue em uma linha`, layout !== null && layout.inlineHeight <= 40, layout)
    await screenshot(`inline-${width}${rootCommand ? '-raiz' : ''}.png`)
  }
  await emit({ type: 'permission-closed', id, projectId, outcome: 'allowed' })
}

const balloonLayout = () => evaluate(`(() => {
  const close = document.querySelector('[data-testid="balloon-close"]')
  const card = close?.closest('[role="status"]')
  if (!card) return null
  const box = card.getBoundingClientRect()
  const buttons = [...card.querySelectorAll('button')].filter((b) => b !== close)
  return {
    labels: buttons.map((b) => b.textContent.trim()),
    outside: buttons.filter((b) => { const r = b.getBoundingClientRect(); return r.left < box.left - ${EDGE_TOLERANCE_PX} || r.right > box.right + ${EDGE_TOLERANCE_PX} }).map((b) => b.textContent.trim()),
  }
})()`)

async function exhaust(agent) {
  await dismissCornerOverlays(evaluate)
  await evaluate(`${STORE('balloons')}.dismissAll()`)
  await emit({ type: 'usage-limit', agent, projectId, window: 'five-hour', resetsAt: 0, runId: null })
  await waitUntil(() => evaluate(`!!document.querySelector('[data-testid="balloon-close"]')`), UI_TIMEOUT_MS)
  return balloonLayout()
}

async function checkBalloon() {
  await resize(WIDE)
  const layout = await exhaust(ASKING_AGENT)
  check('post-it: o botão de migrar diz só "Continuar com X"', layout !== null && layout.labels.some((l) => l.startsWith('Continuar com ')) && !layout.labels.some((l) => l.includes('temporariamente')), layout)
  check('post-it: nenhum botão sai do cartão', layout !== null && layout.outside.length === 0, layout)
  await screenshot('postit-limite.png')

  await evaluate(`${STORE('roster')}.presets.forEach((preset) => { preset.label = '${LONG_LABEL}' })`)
  const long = await exhaust('ember')
  check('post-it: nome de provedor comprido é cortado dentro do cartão', long !== null && long.labels.some((l) => l.includes(LONG_LABEL)) && long.outside.length === 0, long)
  await screenshot('postit-limite-nome-longo.png')
}

const RUN = {
  async fake() {
    await emit({ type: 'agent-state', agent: ASKING_AGENT, state: 'waiting', projectId })
    await checkInline(null, 'e1')
    await checkInline('git', 'e2')
    await checkBalloon()
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'pre') return resetDataDir()
  if (MODE === 'restore' || MODE === 'post') return
  const step = RUN[PHASE]
  if (step === undefined) throw new Error(`fase desconhecida: ${PHASE}`)
  await cdp.connect()
  const folder = createGitRepo('vokia-e2e-estouro-', { 'README.md': '# e2e\n' }, {})
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await selectFolderProject(evaluate, { name: 'Estouro E2E', folder, storeJs: STORE })
    projectId = await evaluate(`${STORE('projects')}.selected.id`)
    await evaluate(`${STORE('navigation')}.goTo('backlog')`)
    await dismissCornerOverlays(evaluate)
    await sleep(SETTLE_MS)
    await step()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
    await screenshot('falha.png')
  } finally {
    await send('Emulation.clearDeviceMetricsOverride').catch(() => {})
    cdp.close()
    rmSync(folder, { recursive: true, force: true })
  }
}

await main()
