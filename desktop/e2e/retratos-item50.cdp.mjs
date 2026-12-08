// E2E do item-50 (retrato do agente em permissão inline/card, fila, popover da fila e aba de decisões) no navegador via CDP.
// Uso (via retratos-item50-rodar.sh): node e2e/retratos-item50.cdp.mjs [outDir]
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { STORE } from './store-acessor.mjs'
import { TEAM_LISTING_JS } from './time-fixture.mjs'

const CDP_PORT = process.env.RETRATOS_CDP_PORT ?? '9298'
const APP_URL = process.env.RETRATOS_APP_URL ?? 'http://localhost:1498/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-retratos-item50'
const RESULT_PATH = join(OUT_DIR, 'RESULTADO-script.md')
const DEBUG_LIST_URL = `http://127.0.0.1:${CDP_PORT}/json/list`
const VIEWPORT = { width: 1440, height: 900 }
const EVENT_NAME = 'vokia://event'
const UI_TIMEOUT_MS = 10000
const LOAD_TIMEOUT_MS = 30000
const POLL_MS = 100
const SETTLE_MS = 350

const ELENCO_AGENT = 'axiom'
const COPIA_AGENT = 'vexa-2'
const COPIA_BASE = 'vexa'

const SIZE_PERMISSION_CARD = 28
const SIZE_PERMISSION_INLINE = 20
const SIZE_QUEUE = 22
const SIZE_DECISION = 24

const IPC_STUB = `(() => {
  let nextId = 1
  const callbacks = {}
  const listeners = []
  window.__TAURI_INTERNALS__ = {
    transformCallback(callback) {
      const id = nextId++
      callbacks[id] = callback
      return id
    },
    unregisterCallback(id) {
      delete callbacks[id]
    },
    invoke(cmd, args) {
      if (cmd === 'cli_problem') return Promise.resolve(null)
      if (cmd === 'list_agents') return Promise.resolve(${TEAM_LISTING_JS})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'get_settings') return Promise.resolve({ user_name: 'Retratos E2E' })
      if (cmd === 'list_projects') return Promise.resolve([{ id: 1, name: 'retratos-e2e', path: 'C:/retratos-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }])
      if (cmd === 'list_backlog') return Promise.resolve({ items: [], columns: [], archivedCount: 0 })
      if (cmd.startsWith('list_') || cmd === 'load_history') return Promise.resolve([])
      if (cmd === 'plugin:event|listen') {
        listeners.push({ event: args.event, handler: args.handler })
        return Promise.resolve(nextId++)
      }
      return Promise.resolve(null)
    },
  }
  window.__emitVokiaEvent = (payload) => {
    for (const listener of listeners) {
      if (listener.event === '${EVENT_NAME}') callbacks[listener.handler]({ event: listener.event, id: 0, payload })
    }
  }
})()`

const rows = []
const check = (name, passed, detail = '') => {
  rows.push({ name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} · ${name}${passed ? '' : ` · ${JSON.stringify(detail).slice(0, 200)}`}`)
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

async function connect() {
  const targets = await (await fetch(DEBUG_LIST_URL)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) throw new Error(`nenhuma página no CDP (${DEBUG_LIST_URL})`)
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    if (message.method === 'Runtime.exceptionThrown') {
      console.error('PAGE_EXCEPTION:', JSON.stringify(message.params?.exceptionDetails))
    }
    const waiter = pending.get(message.id)
    if (waiter === undefined) return
    pending.delete(message.id)
    if (message.error) waiter.reject(new Error(message.error.message))
    else waiter.resolve(message.result)
  })
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    return result.value
  }
  const waitUntil = async (fn, timeoutMs = UI_TIMEOUT_MS) => {
    const deadline = Date.now() + timeoutMs
    for (;;) {
      const value = await fn()
      if (value !== null && value !== undefined && value !== false) return value
      if (Date.now() > deadline) return null
      await sleep(POLL_MS)
    }
  }
  const clickElement = async (elementJs) => {
    const point = await evaluate(`(() => {
      const el = ${elementJs}
      if (!el) return null
      el.scrollIntoView({ block: 'center' })
      const box = el.getBoundingClientRect()
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
    })()`)
    if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
    const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  }
  return { socket, send, evaluate, waitUntil, clickElement }
}

const { socket, send, evaluate, waitUntil, clickElement } = await connect()

async function capture(filename) {
  mkdirSync(OUT_DIR, { recursive: true })
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, filename), Buffer.from(data, 'base64'))
}

async function expectedArt(who) {
  return evaluate(`Promise.all([
    import('/src/features/identities/avatarProfiles.ts'),
    Promise.resolve(${STORE('roster')}),
    Promise.resolve(${STORE('avatarProfiles')}),
  ]).then(([m, roster, profiles]) => m.renderAvatarArt(m.resolveAvatarProfile(roster.avatarOf(${JSON.stringify(who)}), profiles.profiles)))`)
}

async function inspectSvg(selectorJs) {
  return evaluate(`(() => {
    const svg = (${selectorJs})?.querySelector('svg[role="img"]')
    if (!svg) return null
    const g = svg.querySelector('g')
    return {
      width: Number(svg.getAttribute('width')),
      height: Number(svg.getAttribute('height')),
      ariaLabel: svg.getAttribute('aria-label') ?? '',
      art: g ? g.innerHTML : '',
    }
  })()`)
}

await send('Page.enable')
await send('Runtime.enable')
await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
await send('Page.navigate', { url: APP_URL })

const mounted = await waitUntil(
  () => evaluate(`Boolean(document.querySelector('#app')?.__vue_app__?.config.globalProperties.$pinia && ${STORE('roster')}?.agents?.length > 0)`),
  LOAD_TIMEOUT_MS,
)
if (!mounted) throw new Error('app Vue não montou ou roster vazio')

await evaluate(`${STORE('navigation')}.goTo('conversas')`)
await waitUntil(() => evaluate(`Boolean(document.querySelector('form'))`), UI_TIMEOUT_MS)

const artElenco = await expectedArt(ELENCO_AGENT)
const artCopia = await expectedArt(COPIA_AGENT)
const artBase = await expectedArt(COPIA_BASE)
check('arte esperada da cópia vexa-2 coincide com a da base vexa e difere de axiom', Boolean(artCopia) && artCopia === artBase && artCopia !== artElenco)

// 1. Pedido de permissão (card e inline) com agente do elenco (axiom) e com cópia (vexa-2).
await evaluate(`(() => {
  const feed = ${STORE('feed')}
  feed.permissions = [{
    id: 9001,
    agent: ${JSON.stringify(ELENCO_AGENT)},
    tool: 'Bash',
    detail: 'git status',
    approvedBefore: 0,
    suggestAlways: false,
    expiresAt: Date.now() + 60000,
  }]
  document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))
})()`)

const permCardElenco = await waitUntil(() => inspectSvg(`document.querySelector('[data-testid="permission-card"]')`))
const permInlineElenco = await waitUntil(() => inspectSvg(`document.querySelector('[data-testid="permission-inline"]')`))
check('permissão card (elenco axiom) exibe retrato 28px com arte correta', permCardElenco?.width === SIZE_PERMISSION_CARD && permCardElenco?.height === SIZE_PERMISSION_CARD && permCardElenco?.art === artElenco, permCardElenco)
check('permissão inline (elenco axiom) exibe retrato 20px com arte correta', permInlineElenco?.width === SIZE_PERMISSION_INLINE && permInlineElenco?.height === SIZE_PERMISSION_INLINE && permInlineElenco?.art === artElenco, permInlineElenco)
await sleep(SETTLE_MS)
await capture('permissao-elenco.png')

await evaluate(`(() => {
  const feed = ${STORE('feed')}
  feed.permissions = [{
    id: 9002,
    agent: ${JSON.stringify(COPIA_AGENT)},
    tool: 'Bash',
    detail: 'npm run typecheck',
    approvedBefore: 1,
    suggestAlways: false,
    expiresAt: Date.now() + 60000,
  }]
  document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))
})()`)

const permCardCopia = await waitUntil(async () => {
  const res = await inspectSvg(`document.querySelector('[data-testid="permission-card"]')`)
  return res && res.art === artCopia ? res : null
})
const permInlineCopia = await waitUntil(async () => {
  const res = await inspectSvg(`document.querySelector('[data-testid="permission-inline"]')`)
  return res && res.art === artCopia ? res : null
})
check('permissão card (cópia vexa-2) exibe retrato 28px com arte da Vexa', permCardCopia?.width === SIZE_PERMISSION_CARD && permCardCopia?.height === SIZE_PERMISSION_CARD && permCardCopia?.art === artCopia, permCardCopia)
check('permissão inline (cópia vexa-2) exibe retrato 20px com arte da Vexa', permInlineCopia?.width === SIZE_PERMISSION_INLINE && permInlineCopia?.height === SIZE_PERMISSION_INLINE && permInlineCopia?.art === artCopia, permInlineCopia)
await sleep(SETTLE_MS)
await capture('permissao-copia.png')

await evaluate(`${STORE('feed')}.permissions = []`)

// 2. Fila (QueuedEntry) e Popover da fila (QueuePopover) com axiom e vexa-2.
await evaluate(`(() => {
  const requests = ${STORE('requests')}
  requests.queue = [
    { id: 8001, text: 'Conferir branch', to: ${JSON.stringify(ELENCO_AGENT)}, projectId: 1, attachments: [], editing: false },
    { id: 8002, text: 'Revisar alinhamento', to: ${JSON.stringify(COPIA_AGENT)}, projectId: 1, attachments: [], editing: false },
  ]
  document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))
})()`)

const queuePanelSvgs = await waitUntil(() => evaluate(`(() => {
  const items = [...document.querySelectorAll('section[aria-label="Fila do time"] ol > li')]
  if (items.length < 2) return null
  return items.map((li) => {
    const svg = li.querySelector('svg[role="img"]')
    const g = svg?.querySelector('g')
    return svg ? { width: Number(svg.getAttribute('width')), height: Number(svg.getAttribute('height')), ariaLabel: svg.getAttribute('aria-label') ?? '', art: g?.innerHTML ?? '' } : null
  })
})()`))

check('fila (QueuedEntry) exibe retrato 22px para elenco axiom', queuePanelSvgs?.[0]?.width === SIZE_QUEUE && queuePanelSvgs?.[0]?.height === SIZE_QUEUE && queuePanelSvgs?.[0]?.art === artElenco, queuePanelSvgs?.[0])
check('fila (QueuedEntry) exibe retrato 22px para cópia vexa-2', queuePanelSvgs?.[1]?.width === SIZE_QUEUE && queuePanelSvgs?.[1]?.height === SIZE_QUEUE && queuePanelSvgs?.[1]?.art === artCopia, queuePanelSvgs?.[1])

await waitUntil(() => evaluate(`Boolean(document.querySelector('form button[aria-label*="Na fila"]'))`))
await clickElement(`document.querySelector('form button[aria-label*="Na fila"]')`)

const popoverSvgs = await waitUntil(() => evaluate(`(() => {
  const items = [...document.querySelectorAll('ol[aria-label="Pedidos na fila"] > li')]
  if (items.length < 2) return null
  return items.map((li) => {
    const svg = li.querySelector('svg[role="img"]')
    const g = svg?.querySelector('g')
    return svg ? { width: Number(svg.getAttribute('width')), height: Number(svg.getAttribute('height')), ariaLabel: svg.getAttribute('aria-label') ?? '', art: g?.innerHTML ?? '' } : null
  })
})()`))

check('popover da fila (QueuePopover) exibe retrato 22px para elenco axiom', popoverSvgs?.[0]?.width === SIZE_QUEUE && popoverSvgs?.[0]?.height === SIZE_QUEUE && popoverSvgs?.[0]?.art === artElenco, popoverSvgs?.[0])
check('popover da fila (QueuePopover) exibe retrato 22px para cópia vexa-2', popoverSvgs?.[1]?.width === SIZE_QUEUE && popoverSvgs?.[1]?.height === SIZE_QUEUE && popoverSvgs?.[1]?.art === artCopia, popoverSvgs?.[1])
await sleep(SETTLE_MS)
await capture('fila-e-popover.png')

await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await evaluate(`${STORE('requests')}.queue = []`)

// 3. Aba de decisões (DecisionCard) com axiom e vexa-2.
await evaluate(`(() => {
  const decisions = ${STORE('decisions')}
  decisions.pending = []
  decisions.apply({ type: 'decision', id: 7001, agent: ${JSON.stringify(ELENCO_AGENT)}, kind: 'aprovacao', title: 'Publicar tag v0.10', detail: 'Confirmar release', options: [] })
  decisions.apply({ type: 'decision', id: 7002, agent: ${JSON.stringify(COPIA_AGENT)}, kind: 'escolha', title: 'Espaçamento do cartão', detail: 'Escolher opção', options: ['Compacto', 'Confortável'] })
  decisions.setOpen(true)
})()`)

const decisionElenco = await waitUntil(() => inspectSvg(`document.querySelector('[data-testid="decision-card-decisao-7001"]')`))
const decisionCopia = await waitUntil(() => inspectSvg(`document.querySelector('[data-testid="decision-card-decisao-7002"]')`))
check('aba de decisões (elenco axiom) exibe retrato 24px com arte correta', decisionElenco?.width === SIZE_DECISION && decisionElenco?.height === SIZE_DECISION && decisionElenco?.art === artElenco, decisionElenco)
check('aba de decisões (cópia vexa-2) exibe retrato 24px com arte da Vexa', decisionCopia?.width === SIZE_DECISION && decisionCopia?.height === SIZE_DECISION && decisionCopia?.art === artCopia, decisionCopia)
await sleep(SETTLE_MS)
await capture('decisoes.png')

socket.close()

const failed = rows.filter((row) => !row.passed)
const lines = [
  '# Resultado · Item 50 · Retrato do agente nos 4 lugares',
  '',
  `**Veredito:** ${failed.length === 0 ? 'PASSOU' : 'FALHOU'} · ${rows.length - failed.length} de ${rows.length} checks.`,
  '',
  'Repetível: `cd desktop && bash e2e/retratos-item50-rodar.sh`',
  '',
  '| Check | Resultado |',
  '|---|---|',
  ...rows.map((row) => `| ${row.name} | ${row.passed ? 'PASSOU' : 'FALHOU'} |`),
  '',
  'Evidências visuais: `permissao-elenco.png`, `permissao-copia.png`, `fila-e-popover.png`, `decisoes.png`.',
]
writeFileSync(RESULT_PATH, `${lines.join('\n')}\n`)
console.log(`${failed.length === 0 ? 'PASSOU' : 'FALHOU'}: ${rows.length - failed.length}/${rows.length}`)
process.exit(failed.length === 0 ? 0 : 1)
