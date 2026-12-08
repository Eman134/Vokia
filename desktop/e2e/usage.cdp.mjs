import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { spawn } from 'node:child_process'

const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-limites-8r'
const SKIP_REAL_REQUEST = process.argv.includes('--sem-pedido-real')
const CLAUDE_CLI = 'claude'
const VERIFY_ARGS = ['-p', 'ok', '--output-format', 'stream-json', '--verbose', '--model', 'haiku', '--tools', '', '--max-turns', '1']
const REQUEST_TEXT = 'responda só ok'
const CDP_WAIT_MS = 300000
const REPLY_TIMEOUT_MS = 180000
const EXPIRY_TIMEOUT_MS = 90000
const POLL_MS = 1000
const STABLE_MS = 4000
const SETTLE_MS = 500
// A própria execução de verificação consome uso, então o número pode andar 1 p.p. depois do pedido.
const VERIFY_TOLERANCE_PP = 1
// O relógio do painel só anda a cada 60 s; 1 min de atraso na contagem é o esperado.
const RENEW_TOLERANCE_MIN = 1
const LIGHT_THEME_JS = "document.documentElement.dataset.theme = 'light'"
const STORE_JS = "document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usage')"
const AVATAR_SELECTOR = 'button[aria-label^="Uso dos planos:"]'
const COMPOSER_SELECTOR = 'input[role="combobox"]'
const FEED_SELECTOR = 'section.overflow-y-auto'
const PANEL_TITLE = 'Uso dos planos'
const NO_DATA_ARIA = 'Uso dos planos: sem dados'
const FIVE_HOUR_RESET_S = 3600
const SEVEN_DAY_RESET_S = 86400
const SEVEN_DAY_PERCENT = 52
const EXPIRING_SOON_S = 10
const PANEL_WIDTH_PX = 312
const PANEL_RADIUS = '16px'
const PANEL_MARGIN_PX = 10
const AVATAR_PX = 44
// D-O (7D): o painel começa no anel mais a margem, medido a partir do botão.
const PANEL_OFFSET_FROM_AVATAR_PX = AVATAR_PX + PANEL_MARGIN_PX
const K_PX = 28
const RING_OUTER_R = 20.5
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_OUTER_R
const CLOSE_HEIGHT_PX = 18
const STATS_LINK_HEIGHT_PX = 32
const LIMITS_LINK_HEIGHT_PX = 34
const RAIL_WIDTH_PX = 88
const RAIL_EXPANDED_WIDTH_PX = 232
// D-L (7D): anel e "K" ficam no mesmo x nos dois modos; antes o expandido deslocava 2 px.
const RING_LEFT_PX = { recolhido: 22, expandido: 22 }
const K_LEFT_PX = { recolhido: 30, expandido: 30 }
const FORBIDDEN_TERMS = ['Codex', 'GPT', 'ChatGPT', 'plano Max', 'previsão', 'no ritmo']
const USAGE_BANDS = [
  { percent: 33, tone: 'ink', label: 'ok', dot: false },
  { percent: 78, tone: 'warn', label: 'perto do limite', dot: true },
  { percent: 91, tone: 'danger', label: 'pausado', dot: true },
]
const REMOVED_BY_DESIGN = [
  'altura total do avatar expandido (71 px no baseline): sai a linha do GPT',
  'altura total e posição vertical do painel (305 px no baseline): saem o bloco do Codex e a nota de previsão',
  'anel interno e linha "GPT 5h" (Codex oculto na Etapa 8R)',
  'comparação de pixels com o protótipo: trilho-proto-uso-*.html não existe mais em docs/prototipo, e o protótipo ainda desenha o anel do GPT',
  'thresholds via usageFor: a função foi removida; mantidos toneOf/stateOf',
]

const results = []
let send

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const nowSeconds = () => Math.floor(Date.now() / 1000)

function measureUsage({ avatarSelector, panelTitle }) {
  const root = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const rr = root.getBoundingClientRect()
  const avatar = document.querySelector(avatarSelector)
  const box = (el) => {
    const r = el.getBoundingClientRect()
    return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height }
  }
  const out = { root: { left: rr.left, right: rr.right, top: rr.top, bottom: rr.bottom, width: rr.width, height: rr.height } }
  if (!avatar) {
    out.avatar = null
    return out
  }
  out.avatar = { ...box(avatar), aria: avatar.getAttribute('aria-label'), expanded: avatar.getAttribute('aria-expanded'), disabled: avatar.disabled }
  out.svgCount = avatar.querySelectorAll('svg').length
  const ring = avatar.querySelector('span.size-11, span.relative')
  out.ring = ring ? box(ring) : null
  const k = [...avatar.querySelectorAll('span')].find((s) => s.textContent.trim() === 'K' && !s.querySelector('svg'))
  const kLetter = [...avatar.querySelectorAll('span')].find((s) => s.textContent.trim() === 'K' && s.children.length === 0)
  out.k = kLetter ? { ...box(kLetter), text: kLetter.textContent.trim(), fontSize: getComputedStyle(kLetter).fontSize, weight: getComputedStyle(kLetter).fontWeight } : null
  out.circles = [...avatar.querySelectorAll('svg circle')].map((c) => ({
    r: c.getAttribute('r'),
    dash: c.getAttribute('stroke-dasharray'),
    cls: c.getAttribute('class'),
    stroke: getComputedStyle(c).stroke,
    transform: c.getAttribute('transform'),
  }))
  const dot = [...avatar.querySelectorAll('span')].find((s) => s.className && String(s.className).includes('size-2.25'))
  out.dot = dot ? { ...box(dot), background: getComputedStyle(dot).backgroundColor } : null
  const texts = [...avatar.querySelectorAll('span, b')].filter((s) => [...s.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim() !== ''))
  out.texts = texts.map((s) => ({
    text: [...s.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' '),
    weight: getComputedStyle(s).fontWeight,
    color: getComputedStyle(s).color,
  }))
  const titleEl = [...document.querySelectorAll('b')].find((b) => b.textContent.trim() === panelTitle && !avatar.contains(b))
  if (titleEl) {
    const panel = titleEl.closest('[role="dialog"]') ?? titleEl.parentElement.parentElement
    const pr = panel.getBoundingClientRect()
    out.panel = {
      ...box(panel),
      radius: getComputedStyle(panel).borderTopLeftRadius,
      role: panel.getAttribute('role'),
      offsetFromAvatar: pr.left - avatar.getBoundingClientRect().left,
      marginFromRing: out.ring ? pr.left - out.ring.right : null,
      lines: panel.innerText.split('\n').map((l) => l.trim()).filter(Boolean),
      links: [...panel.querySelectorAll('a')].map((a) => ({ text: a.textContent.trim(), href: a.getAttribute('href'), ...box(a) })),
      close: (() => {
        const b = [...panel.querySelectorAll('button')].find((x) => x.getAttribute('aria-label') === 'Fechar')
        return b ? { label: b.getAttribute('aria-label'), ...box(b) } : null
      })(),
    }
  } else {
    out.panel = null
  }
  return out
}

function measureRail() {
  const root = document.querySelector('nav[aria-label="Workspace"]').parentElement
  const labels = [...root.querySelectorAll('[aria-label]')].map((el) => el.getAttribute('aria-label'))
  return { rootWidth: root.getBoundingClientRect().width, expanded: document.querySelector('button[aria-label^="Recolher"]') !== null, text: root.innerText, labels }
}

function thresholdChecks({ modulePath }) {
  return import(modulePath).then((mod) => {
    const cases = [74, 75, 89, 90]
    return {
      tone: cases.map((p) => mod.toneOf(p)),
      state: cases.map((p) => mod.stateOf(p).label),
    }
  })
}

async function connect(webSocketUrl) {
  const socket = new WebSocket(webSocketUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  return socket
}

async function waitForAppTarget() {
  const deadline = Date.now() + CDP_WAIT_MS
  for (;;) {
    const targets = await fetch(APP_DEBUG_LIST_URL).then((res) => res.json()).catch(() => null)
    const target = targets?.find((item) => item.type === 'page' && item.url.startsWith(APP_URL_PREFIX))
    if (target) return target
    if (Date.now() > deadline) throw new Error(`página do app não apareceu no CDP em ${CDP_WAIT_MS} ms`)
    await wait(POLL_MS)
  }
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) {
      return
    }
    pending.delete(message.id)
    if (message.error) {
      waiter.reject(new Error(message.error.message))
    } else {
      waiter.resolve(message.result)
    }
  })
  return (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

async function clickSelector(selector) {
  const point = await evaluate(`(() => {
    const element = document.querySelector(${JSON.stringify(selector)})
    if (!element) return null
    element.scrollIntoView({ block: 'center' })
    const box = element.getBoundingClientRect()
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
  })()`)
  if (point === null) {
    throw new Error(`elemento não encontrado: ${selector}`)
  }
  const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await wait(SETTLE_MS)
}

async function ensureRail(expanded) {
  const current = await evaluate(`document.querySelector('button[aria-label^="Recolher"]') !== null`)
  if (current !== expanded) {
    await clickSelector(expanded ? 'button[aria-label="Expandir menu"]' : 'button[aria-label="Recolher menu"]')
  }
}

async function measureState() {
  const usage = await evaluate(`(${measureUsage.toString()})(${JSON.stringify({ avatarSelector: AVATAR_SELECTOR, panelTitle: PANEL_TITLE })})`)
  return { ...usage, rail: await evaluate(`(${measureRail.toString()})()`) }
}

async function openPanel() {
  await clickSelector(AVATAR_SELECTOR)
  return measureState()
}

async function closePanel() {
  await clickSelector('button[aria-label="Fechar"]')
}

async function screenshotUnion(name, measured) {
  const right = measured.panel ? Math.max(measured.root.right, measured.panel.right) : measured.root.right
  const bottom = measured.panel ? Math.max(measured.root.bottom, measured.panel.bottom) : measured.root.bottom
  const { data } = await send('Page.captureScreenshot', {
    format: 'png',
    clip: { x: 0, y: 0, width: Math.ceil(right), height: Math.ceil(bottom), scale: 1 },
    captureBeyondViewport: true,
  })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function tokenColor(tone) {
  return evaluate(`(() => {
    const probe = document.createElement('span')
    probe.className = 'bg-${tone}'
    document.body.append(probe)
    const color = getComputedStyle(probe).backgroundColor
    probe.remove()
    return color
  })()`)
}

async function applyUsage(fiveHourPercent) {
  const usage = {
    type: 'plan-usage',
    fiveHour: { percent: fiveHourPercent, resetsAt: nowSeconds() + FIVE_HOUR_RESET_S },
    sevenDay: { percent: SEVEN_DAY_PERCENT, resetsAt: nowSeconds() + SEVEN_DAY_RESET_S },
  }
  await evaluate(`${STORE_JS}.apply(${JSON.stringify(usage)})`)
  await wait(SETTLE_MS)
}

function runVerification() {
  return new Promise((resolve, reject) => {
    const child = spawn(CLAUDE_CLI, VERIFY_ARGS, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true })
    let stdout = ''
    child.stdout.on('data', (chunk) => {
      stdout += chunk
    })
    child.on('error', reject)
    child.on('close', (code) => {
      if (code !== 0) {
        reject(new Error(`execução de verificação saiu com código ${code}`))
        return
      }
      const lines = stdout.split('\n').map((line) => line.trim()).filter(Boolean).map((line) => JSON.parse(line))
      const event = lines.find((line) => line.type === 'rate_limit_event')
      if (!event) {
        reject(new Error('execução de verificação sem rate_limit_event'))
        return
      }
      const windows = event.rate_limit_info.unifiedWindows
      resolve({
        fiveHour: { utilization: windows.five_hour.utilization, resetsAt: windows.five_hour.resetsAt },
        sevenDay: { utilization: windows.seven_day.utilization, resetsAt: windows.seven_day.resetsAt },
      })
    })
  })
}

async function sendRequest(text) {
  const ready = await evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(COMPOSER_SELECTOR)})
    if (!el || el.disabled) return false
    el.focus()
    return true
  })()`)
  if (!ready) {
    throw new Error('composer indisponível antes do pedido')
  }
  await send('Input.insertText', { text })
  await wait(SETTLE_MS)
  const enter = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13 }
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...enter, text: '\r', unmodifiedText: '\r' })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...enter })
}

async function waitForReplyFlow() {
  const started = Date.now()
  let previousFeed = null
  let stableSince = started
  for (;;) {
    const snapshot = JSON.parse(
      await evaluate(`JSON.stringify({
        busy: document.querySelector(${JSON.stringify(COMPOSER_SELECTOR)})?.disabled ?? true,
        feed: document.querySelector(${JSON.stringify(FEED_SELECTOR)})?.innerText ?? '',
        hasUsage: ${STORE_JS}.claude !== null,
      })`),
    )
    if (snapshot.feed !== previousFeed) {
      previousFeed = snapshot.feed
      stableSince = Date.now()
    }
    if (!snapshot.busy && snapshot.hasUsage && Date.now() - stableSince >= STABLE_MS) {
      return snapshot.feed
    }
    if (Date.now() - started > REPLY_TIMEOUT_MS) {
      throw new Error(`fluxo do pedido não terminou em ${REPLY_TIMEOUT_MS} ms; fim do feed: ${snapshot.feed.slice(-200)}`)
    }
    await wait(POLL_MS)
  }
}

function panelValues(panel) {
  const lines = panel.lines
  const after = (label) => lines[lines.indexOf(label) + 1]
  const renew = lines.find((line) => line.startsWith('renova em'))
  return {
    state: after('Claude Code'),
    fiveHour: after('5 h'),
    sevenDay: after('7 d'),
    renew,
    updated: lines.find((line) => line.startsWith('atualizado')),
  }
}

function renewMinutes(line) {
  const hours = /^renova em (\d+) h (\d{2})$/.exec(line)
  if (hours) return Number(hours[1]) * 60 + Number(hours[2])
  const minutes = /^renova em (\d+) min$/.exec(line)
  return minutes ? Number(minutes[1]) : null
}

function expectedRenewMinutes(resetsAtSeconds) {
  return Math.max(0, Math.ceil((resetsAtSeconds * 1000 - Date.now()) / 60000))
}

async function checkNoData() {
  await ensureRail(false)
  const collapsed = await measureState()
  check('2. sem dados: aria-label do botão', NO_DATA_ARIA, collapsed.avatar?.aria)
  check('2. sem dados: botão desabilitado', true, collapsed.avatar?.disabled)
  check('2. sem dados: nenhum svg de anel no avatar', 0, collapsed.svgCount)
  check('2. sem dados: "K" de 28×28 presente', [K_PX, K_PX], [collapsed.k?.width, collapsed.k?.height])
  check('2. sem dados: sem ponto de alerta', null, collapsed.dot)
  await clickSelector(AVATAR_SELECTOR)
  const afterClick = await measureState()
  check('2. sem dados: clique no avatar não abre painel', null, afterClick.panel)
  await screenshotUnion('sem-dados-recolhido', collapsed)

  await ensureRail(true)
  const expanded = await measureState()
  check('2. sem dados expandido: só "Kay" nas linhas', ['K', 'Kay'], expanded.texts.map((t) => t.text))
  await screenshotUnion('sem-dados-expandido', expanded)
  await ensureRail(false)
}

async function checkRealRequest() {
  await ensureRail(false)
  const beforeClaude = await evaluate(`${STORE_JS}.claude`)
  const feedBefore = await evaluate(`document.querySelector(${JSON.stringify(FEED_SELECTOR)})?.innerText ?? ''`)
  await sendRequest(REQUEST_TEXT)
  const feed = await waitForReplyFlow()
  const verification = await runVerification()
  const store = JSON.parse(await evaluate(`JSON.stringify({ claude: ${STORE_JS}.claude, visible: ${STORE_JS}.visible })`))

  check('1/R1. antes do primeiro pedido não há dado de uso', null, beforeClaude)
  check('1/R1. depois da resposta, o uso fica visível', true, store.visible)
  check('1. resposta apareceu no feed (texto novo além do pedido) sem erro da CLI', true, feed.length > feedBefore.length + REQUEST_TEXT.length && !feed.includes('A CLI claude'))

  const fiveHourExpected = Math.round(verification.fiveHour.utilization * 100)
  const sevenDayExpected = Math.round(verification.sevenDay.utilization * 100)
  const fiveHourApp = store.claude.fiveHour.percent
  const sevenDayApp = store.claude.sevenDay.percent
  console.log(`INFO | utilization da execução de verificação: 5 h ${verification.fiveHour.utilization} (→ ${fiveHourExpected}%), 7 d ${verification.sevenDay.utilization} (→ ${sevenDayExpected}%); app: 5 h ${fiveHourApp}%, 7 d ${sevenDayApp}%`)
  check(`1. 5 h do app igual a round(utilization × 100), tolerância ${VERIFY_TOLERANCE_PP} p.p.`, true, Math.abs(fiveHourApp - fiveHourExpected) <= VERIFY_TOLERANCE_PP)
  check(`1. 7 d do app igual a round(utilization × 100), tolerância ${VERIFY_TOLERANCE_PP} p.p.`, true, Math.abs(sevenDayApp - sevenDayExpected) <= VERIFY_TOLERANCE_PP)
  check('1. resetsAt do app igual ao da execução de verificação (5 h)', verification.fiveHour.resetsAt, store.claude.fiveHour.resetsAt)

  const panel = await openPanel()
  const values = panelValues(panel.panel)
  check('1. painel mostra o 5 h do app', `${fiveHourApp}%`, values.fiveHour)
  check('1. painel mostra o 7 d do app', `${sevenDayApp}%`, values.sevenDay)
  check('1. aria-label com a porcentagem da janela de 5 h', `Uso dos planos: Claude ${fiveHourApp}% da janela de 5 h`, panel.avatar.aria)
  await screenshotUnion('pedido-real-aberto', panel)
  await closePanel()
}

async function checkBands() {
  for (const band of USAGE_BANDS) {
    await applyUsage(band.percent)
    await ensureRail(false)
    const collapsed = await measureState()
    const label = `[faixa ${band.percent}%]`
    check(`${label} 4. aria-label`, `Uso dos planos: Claude ${band.percent}% da janela de 5 h`, collapsed.avatar?.aria)
    const [, outerProgress] = collapsed.circles
    const circumference = RING_CIRCUMFERENCE.toFixed(1)
    const outerDash = `${((RING_CIRCUMFERENCE * band.percent) / 100).toFixed(1)} ${circumference}`
    check(`${label} 1. anel externo: arco proporcional`, outerDash, outerProgress?.dash)
    check(`${label} 4. anel: só trilho e progresso (sem anel interno)`, 2, collapsed.circles.length)
    check(`${label} 4. cor do anel é o token ${band.tone}`, await tokenColor(band.tone), outerProgress?.stroke)
    check(`${label} 4. classe do anel ${band.tone}`, true, outerProgress?.cls.includes(`stroke-${band.tone}`))
    check(`${label} 4. ponto de alerta`, band.dot, collapsed.dot !== null)
    if (band.dot) {
      check(`${label} 4. ponto 9×9 na cor ${band.tone}`, [9, 9, await tokenColor(band.tone)], [collapsed.dot.width, collapsed.dot.height, collapsed.dot.background])
    }

    const opened = await openPanel()
    const values = panelValues(opened.panel)
    check(`${label} 4. estado no painel`, band.label, values.state)
    check(`${label} 4. porcentagem 5 h no painel`, `${band.percent}%`, values.fiveHour)
    check(`${label} 4. porcentagem 7 d no painel`, `${SEVEN_DAY_PERCENT}%`, values.sevenDay)
    const minutesShown = renewMinutes(values.renew)
    const minutesExpected = expectedRenewMinutes(nowSeconds() + FIVE_HOUR_RESET_S)
    check(`${label} 7. "renova em" coerente com resetsAt (±${RENEW_TOLERANCE_MIN} min)`, true, minutesShown !== null && Math.abs(minutesShown - minutesExpected) <= RENEW_TOLERANCE_MIN)
    check(`${label} 2. sem previsão, plano ou Codex no painel e no rail`, [], FORBIDDEN_TERMS.filter((term) => opened.rail.text.includes(term) || opened.rail.labels.some((l) => l.includes(term))))
    check(`${label} 7. cabeçalho "atualizado agora"`, 'atualizado agora', values.updated)
    await screenshotUnion(`faixa-${band.percent}-aberto`, opened)

    if (band.percent === USAGE_BANDS[1].percent) {
      await ensureRail(true)
      const expanded = await measureState()
      check(`${label} 4. expandido mostra "Claude 5h" e ${band.percent}%`, true, expanded.texts.some((t) => t.text === 'Claude 5h') && expanded.texts.some((t) => t.text === `${band.percent}%`))
      await ensureRail(false)
    }
    await closePanel()
  }
}

async function checkGeometry() {
  await applyUsage(USAGE_BANDS[0].percent)
  for (const expanded of [false, true]) {
    const mode = expanded ? 'expandido' : 'recolhido'
    await ensureRail(expanded)
    const closed = await measureState()
    const opened = await openPanel()
    const label = `[geometria ${mode}]`
    check(`${label} 10. raiz do trilho ${expanded ? RAIL_EXPANDED_WIDTH_PX : RAIL_WIDTH_PX} px`, expanded ? RAIL_EXPANDED_WIDTH_PX : RAIL_WIDTH_PX, Math.round(closed.rail.rootWidth))
    check(`${label} 10. avatar ring 44×44`, [AVATAR_PX, AVATAR_PX], [closed.ring?.width, closed.ring?.height])
    check(`${label} 10. "K" 28×28`, [K_PX, K_PX], [closed.k?.width, closed.k?.height])
    check(`${label} 10. anel em x ${RING_LEFT_PX[mode]}`, RING_LEFT_PX[mode], Math.round(closed.ring?.left))
    check(`${label} 10. "K" em x ${K_LEFT_PX[mode]}`, K_LEFT_PX[mode], Math.round(closed.k?.left))
    check(`${label} 10. painel 312 de largura, raio 16`, { width: PANEL_WIDTH_PX, radius: PANEL_RADIUS }, { width: opened.panel?.width, radius: opened.panel?.radius })
    check(`${label} 10. painel com left 54 px do botão do avatar (D-O)`, PANEL_OFFSET_FROM_AVATAR_PX, Math.round(opened.panel?.offsetFromAvatar))
    // No expandido o avatar ocupa a largura do trilho, então a margem ao anel é maior por construção (162 px no baseline).
    if (!expanded) check(`${label} 10. margem do painel ao anel`, PANEL_MARGIN_PX, Math.round(opened.panel?.marginFromRing))
    check(`${label} 11. altura do "Fechar"`, CLOSE_HEIGHT_PX, Math.round(opened.panel?.close?.height ?? -1))
    check(`${label} 11. altura de "Ver em Estatísticas"`, STATS_LINK_HEIGHT_PX, Math.round(opened.panel?.links.find((l) => l.text === 'Ver em Estatísticas')?.height ?? -1))
    check(`${label} 11. altura de "Limites"`, LIMITS_LINK_HEIGHT_PX, Math.round(opened.panel?.links.find((l) => l.text === 'Limites')?.height ?? -1))
    await screenshotUnion(`geometria-${mode}-aberto`, opened)
    await closePanel()
  }
  await ensureRail(false)
}

async function checkRenewedUpdate() {
  await applyUsage(USAGE_BANDS[1].percent)
  await evaluate(`${STORE_JS}.claude.updatedAt = Date.now() - 3 * 60 * 1000; ${STORE_JS}.refreshClock()`)
  const opened = await openPanel()
  check('7. cabeçalho "atualizado há 3 min" após 3 min sem atualização', 'atualizado há 3 min', panelValues(opened.panel).updated)
  await closePanel()
}

async function checkExpiredImmediately() {
  await applyUsage(USAGE_BANDS[0].percent)
  await openPanel()
  await evaluate(`${STORE_JS}.apply(${JSON.stringify({
    type: 'plan-usage',
    fiveHour: { percent: 33, resetsAt: nowSeconds() - EXPIRING_SOON_S },
    sevenDay: { percent: SEVEN_DAY_PERCENT, resetsAt: nowSeconds() + SEVEN_DAY_RESET_S },
  })})`)
  await wait(SETTLE_MS)
  const state = await measureState()
  check('5/R3. resetsAt no passado: aria volta a "sem dados"', NO_DATA_ARIA, state.avatar?.aria)
  check('5/R3. resetsAt no passado: anel some e botão desabilita', { svgCount: 0, disabled: true }, { svgCount: state.svgCount, disabled: state.avatar?.disabled })
  check('5/R3. resetsAt no passado: painel fecha', null, state.panel)
}

async function checkExpiresOnClockTick() {
  await evaluate(`${STORE_JS}.apply(${JSON.stringify({
    type: 'plan-usage',
    fiveHour: { percent: 78, resetsAt: nowSeconds() + EXPIRING_SOON_S },
    sevenDay: { percent: SEVEN_DAY_PERCENT, resetsAt: nowSeconds() + SEVEN_DAY_RESET_S },
  })})`)
  await openPanel()
  const started = Date.now()
  for (;;) {
    await wait(POLL_MS)
    const aria = await evaluate(`document.querySelector(${JSON.stringify(AVATAR_SELECTOR)})?.getAttribute('aria-label') ?? null`)
    if (aria === NO_DATA_ARIA) break
    if (Date.now() - started > EXPIRY_TIMEOUT_MS) break
  }
  const elapsedS = Math.round((Date.now() - started) / 1000)
  const state = await measureState()
  console.log(`INFO | transição por relógio após ${elapsedS} s (intervalo do relógio: 60 s)`)
  check('5/R3. expiração por relógio: volta a "sem dados" em até 90 s', NO_DATA_ARIA, state.avatar?.aria)
  check('5/R3. expiração por relógio: painel fechado pelo watch', null, state.panel)
  check('5/R3. expiração por relógio: anel removido', 0, state.svgCount)
}

async function checkThresholds() {
  const outcome = await evaluate(`(${thresholdChecks.toString()})(${JSON.stringify({ modulePath: '/src/features/usage/usagePlans.ts' })})`)
  check('8. faixas: toneOf em 74, 75, 89, 90', ['ink', 'warn', 'warn', 'danger'], outcome.tone)
  check('8. faixas: stateOf em 74, 75, 89, 90', ['ok', 'perto do limite', 'perto do limite', 'pausado'], outcome.state)
}

async function reloadApp() {
  await send('Page.reload', { ignoreCache: true })
  const deadline = Date.now() + CDP_WAIT_MS
  for (;;) {
    await wait(POLL_MS)
    const ready = await evaluate(`document.querySelector(${JSON.stringify(AVATAR_SELECTOR)}) !== null`).catch(() => false)
    if (ready) return
    if (Date.now() > deadline) throw new Error('app não voltou após o reload')
  }
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const target = await waitForAppTarget()
  const socket = await connect(target.webSocketDebuggerUrl)
  send = createClient(socket)
  try {
    await reloadApp()
    await evaluate(LIGHT_THEME_JS)
    for (const line of REMOVED_BY_DESIGN) console.log(`INFO | removido da checagem: ${line}`)
    await checkNoData()
    if (SKIP_REAL_REQUEST) {
      console.log('INFO | LACUNA: pedido real e execução de verificação puladas (--sem-pedido-real); gastam uso do plano. Validadas na 8R (RESULTADO-8R.md).')
    } else {
      await checkRealRequest()
    }
    await checkBands()
    await checkGeometry()
    await checkRenewedUpdate()
    await checkExpiredImmediately()
    await checkExpiresOnClockTick()
    await checkThresholds()
    await ensureRail(false)
  } finally {
    socket.close()
  }
  writeFileSync(join(OUT_DIR, 'resultado.json'), JSON.stringify({ removedByDesign: REMOVED_BY_DESIGN, results }, null, 2))
  const failed = results.filter((r) => !r.passed).length
  console.log(`RESUMO | ${results.length - failed} passaram, ${failed} falharam`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
