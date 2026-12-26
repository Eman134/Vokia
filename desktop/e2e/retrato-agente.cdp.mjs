// E2E do item-50 (retrato do agente) no app Tauri real. Uso: bash e2e/time-dinamico-app.sh start && node e2e/retrato-agente.cdp.mjs
// Confirma o AgentPortrait (e não a inicial) no pedido de permissão (inline e card), na fila (entrada e popover) e na aba de decisões,
// com agente do elenco (Vexa) e com cópia (vexa-2, que usa o retrato do agente base). Só mexe no estado em memória dos stores.
import { mkdirSync, writeFileSync } from 'node:fs'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const OUT_DIR = 'e2e/evidencias-retrato'
const SETTLE_MS = 400
const UI_TIMEOUT_MS = 5000
const COPY_ID = 'vexa-2'
const COPY_NAME = 'Vexa 2'
const PILL = `document.querySelector('form:has(input[role="combobox"])')`
const PORTRAIT = 'svg[role="img"][aria-label^="Avatar de"]'
// Retrato de referência: o do cartão da Vexa na lista lateral de Conversas.
const REFERENCE_ART = `document.querySelector('aside button[aria-label="Abrir conversa de Vexa"] svg g')?.innerHTML ?? null`

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
const { evaluate, send, clickElement } = cdp
const results = []

function check(name, passed, detail = '') {
  results.push({ name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}

const permission = (id, agent) => ({
  type: 'permission',
  id,
  agent,
  tool: 'Bash',
  detail: 'npm test',
  projectId: null,
  expiresAt: Date.now() + 600_000,
  approvedBefore: 0,
  suggestAlways: false,
  rootCommand: null,
})

// Devolve o retrato do primeiro elemento que casa e se ele é igual ao da Vexa; nulo quando não há retrato (só inicial, por exemplo).
const portraitIn = (rootJs) =>
  evaluate(`(() => {
    const root = ${rootJs}
    const svg = root?.querySelector(${JSON.stringify(PORTRAIT)})
    if (!svg) return null
    return { sameAsVexa: svg.querySelector('g')?.innerHTML === ${REFERENCE_ART}, label: svg.getAttribute('aria-label') }
  })()`)

async function showsVexaPortrait(name, rootJs) {
  const found = await waitUntil(() => portraitIn(rootJs), UI_TIMEOUT_MS).catch(() => null)
  check(name, found?.sameAsVexa === true, found)
}

async function hoverPill() {
  const center = `(() => { const el = ${PILL}; if (!el) return null; const box = el.getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`
  const point = await waitUntil(() => evaluate(center), UI_TIMEOUT_MS)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(SETTLE_MS)
}

async function clearState() {
  await evaluate(`(() => {
    const feed = ${STORE('feed')}; feed.permissions = []
    ${STORE('requests')}.queue = []
    const decisions = ${STORE('decisions')}; decisions.pending = []; decisions.resolved = []; decisions.setOpen(false)
  })()`)
  await sleep(SETTLE_MS)
}

async function permissionPortraits(agent, label) {
  await clearState()
  await evaluate(`${STORE('feed')}.permissions.push(${JSON.stringify(permission(`perm-${agent}`, agent))})`)
  await sleep(SETTLE_MS)
  await showsVexaPortrait(`${label}: o card de permissão na conversa mostra o retrato da Vexa`, `document.querySelector('[data-testid="permission-card"]')`)
  await hoverPill()
  await showsVexaPortrait(`${label}: a decisão inline da barra mostra o retrato da Vexa`, `document.querySelector('[data-testid="permission-inline"]')`)
}

async function queuePortraits(agent, label) {
  await clearState()
  await evaluate(`${STORE('requests')}.queue.push({ id: 9001, text: 'pedido na fila', to: ${JSON.stringify(agent)}, projectId: 1, attachments: [], editing: false })`)
  await sleep(SETTLE_MS)
  await showsVexaPortrait(
    `${label}: a entrada de fila na conversa mostra o retrato da Vexa`,
    `[...document.querySelectorAll('span')].find((span) => span.textContent.trim().startsWith('Para '))`,
  )
  await hoverPill()
  await clickElement(`document.querySelector('button[aria-haspopup="dialog"]')`)
  await sleep(SETTLE_MS)
  await showsVexaPortrait(`${label}: o popover da fila mostra o retrato da Vexa`, `document.querySelector('ol[aria-label="Pedidos na fila"] li')`)
}

async function decisionPortraits(agent, label) {
  await clearState()
  await evaluate(`${STORE('decisions')}.apply(${JSON.stringify({ type: 'decision', id: 7001, agent, kind: 'pergunta', title: 'Qual caminho?', detail: 'detalhe', options: ['A', 'B'] })})`)
  await sleep(SETTLE_MS)
  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await sleep(SETTLE_MS)
  await showsVexaPortrait(`${label}: o card da aba de decisões mostra o retrato da Vexa`, `document.querySelector('[data-testid^="decision-card-"]')`)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  await cdp.connect()
  await cdp.waitForAppMount()
  await selectBaseProject(evaluate)
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
  await evaluate(`${STORE('roster')}.nameInstance(${JSON.stringify(COPY_ID)}, ${JSON.stringify(COPY_NAME)})`)
  check('referência: a lista lateral tem o retrato da Vexa', (await evaluate(REFERENCE_ART)) !== null)

  for (const [agent, label] of [['vexa', 'elenco (vexa)'], [COPY_ID, 'cópia (vexa-2)']]) {
    await permissionPortraits(agent, label)
    await queuePortraits(agent, label)
    await decisionPortraits(agent, label)
  }

  const shot = await send('Page.captureScreenshot', { format: 'png' }).catch(() => null)
  if (shot?.data) writeFileSync(`${OUT_DIR}/decisoes-copia.png`, Buffer.from(shot.data, 'base64'))
  await clearState()
  cdp.close()
  writeFileSync(`${OUT_DIR}/retrato-agente-resultados.json`, JSON.stringify(results, null, 2))
  const failed = results.filter((result) => !result.passed)
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
