// Composer da conversa expandido, monitor de segundo plano e seletor de quem planeja com muitos agentes.
// Pré-requisitos: `npx vite --port 1420` e um Edge/Chrome com --remote-debugging-port (CONVERSA_CDP_PORT, padrão 9222).
// Execução: cd desktop && node e2e/conversa-composer-monitor-tela.cdp.mjs [pasta-de-evidencias]
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { TEAM_AGENTS } from './time-fixture.mjs'

const CDP_PORT = process.env.CONVERSA_CDP_PORT ?? '9222'
const APP_URL = process.env.CONVERSA_APP_URL ?? 'http://localhost:1420/'
const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-conversa-composer-monitor'
const VIEWPORT = { width: 1200, height: 640 }
const POLL_MS = 100
const WAIT_TIMEOUT_MS = 8000
const RENDER_WAIT_MS = 400
const PROJECT_ID = 1
const EXTRA_AGENT_COUNT = 18
const LONG_TEXT =
  'Quero revisar a integração de pagamentos do checkout, validar os webhooks de estorno e conferir se a fila de reprocessamento respeita o limite de tentativas configurado.'
const PINIA = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s`
const FIELD = `document.querySelector('[data-testid="conversation-composer-field"]')`
const PICKER_POPOVER = `document.querySelector('[data-testid="plan-agent-slot"] [role="dialog"]')`

const MANY_AGENTS = [
  ...TEAM_AGENTS,
  ...Array.from({ length: EXTRA_AGENT_COUNT }, (_, index) => ({
    ...TEAM_AGENTS[index % TEAM_AGENTS.length],
    id: `extra-${index}`,
    name: `Agente ${index + 1}`,
    builtin: false,
  })),
]
const PROJECT = { id: PROJECT_ID, name: 'conversa-e2e', path: 'C:/conversa-e2e', selected: true, createdAt: 0, symbol: 'folder', description: '', originKind: 'folder', originRepo: null, pinned: true, lastActivityAt: null, permissionLevel: 'edicao' }
const BACKLOG_ITEM = { id: 'T1', title: 'Checkout com estorno', column: 'Backlog', who: 'voce', state: 'vazio', tags: [], criteria: [], activity: [] }

// Tauri IPC é dependência externa: o stub responde neutro e devolve o time grande para o seletor.
const IPC_STUB = `(() => {
  let nextId = 1
  window.__TAURI_INTERNALS__ = {
    transformCallback() { return nextId++ },
    unregisterCallback() {},
    invoke(cmd) {
      if (cmd === 'list_agents') return Promise.resolve(${JSON.stringify({ agents: MANY_AGENTS, presets: [] })})
      if (cmd === 'check_connection') return Promise.resolve(true)
      if (cmd === 'cli_problem') return Promise.resolve(null)
      if (cmd === 'get_settings') return Promise.resolve({})
      if (cmd === 'list_projects') return Promise.resolve([${JSON.stringify(PROJECT)}])
      if (cmd === 'list_backlog') return Promise.resolve({ items: [], plans: [], sprints: [] })
      if (cmd.startsWith('list_') || cmd === 'load_history' || cmd === 'pty_list') return Promise.resolve([])
      if (cmd.startsWith('plugin:event|listen')) return Promise.resolve(nextId++)
      return Promise.resolve(null)
    },
  }
})()`

const results = []
let send

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function check(name, passed, detail) {
  results.push({ name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | ${JSON.stringify(detail)}`)
}

async function connect() {
  const targets = await (await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`)).json()
  const target = targets.find((item) => item.type === 'page')
  if (!target) throw new Error('nenhuma página no CDP')
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (!waiter) return
    pending.delete(message.id)
    if (message.error) waiter.reject(new Error(message.error.message))
    else waiter.resolve(message.result)
  })
  send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
  return socket
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  return result.value
}

async function waitFor(expression, description) {
  const deadline = Date.now() + WAIT_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(expression)) return
    await wait(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

async function pressKey(key) {
  for (const type of ['keyDown', 'keyUp']) {
    await send('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode: key === 'Escape' ? 27 : 0 })
  }
  await wait(RENDER_WAIT_MS)
}

async function openConversation() {
  await send('Page.enable')
  await send('Page.addScriptToEvaluateOnNewDocument', { source: IPC_STUB })
  await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })
  await send('Page.navigate', { url: APP_URL })
  await waitFor(`document.readyState === 'complete' && !!document.querySelector('#app')?.__vue_app__`, 'app montado')
  await waitFor(`${PINIA}.get('roster')?.agents.length === ${MANY_AGENTS.length}`, 'time grande carregado')
  await evaluate(`${PINIA}.get('navigation').goTo('conversas')`)
  await evaluate(`${PINIA}.get('feed').showScreen({ kind: 'agent', agent: 'vexa' })`)
  await waitFor(`!!${FIELD}`, 'composer da conversa')
}

async function composerChecks() {
  await evaluate(`(() => {
    const field = ${FIELD}
    field.focus()
    field.value = ${JSON.stringify(LONG_TEXT)}
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await wait(RENDER_WAIT_MS)
  const layout = await evaluate(`(() => {
    const field = ${FIELD}
    const wrap = field.parentElement
    const pill = wrap.parentElement
    const fieldBox = field.getBoundingClientRect()
    const pillBox = pill.getBoundingClientRect()
    return {
      lines: Math.round(field.getBoundingClientRect().height / parseFloat(getComputedStyle(field).lineHeight)),
      wrapRadius: getComputedStyle(wrap).borderTopRightRadius,
      pillRadius: getComputedStyle(pill).borderTopRightRadius,
      fullWidth: Math.abs(fieldBox.width - (pillBox.width - parseFloat(getComputedStyle(pill).paddingLeft) - parseFloat(getComputedStyle(pill).paddingRight))) < 2,
      textOverflows: field.scrollWidth > field.clientWidth,
      expandButton: !!document.querySelector('[data-testid="conversation-composer-expand"]'),
    }
  })()`)
  check('texto longo expande o campo para a largura da pílula', layout.fullWidth, layout)
  check('campo expandido sem canto arredondado cortando o texto', layout.wrapRadius === '0px' && layout.pillRadius === '20px' && !layout.textOverflows, layout)
  check('botão de expandir aparece no modo expandido', layout.expandButton, layout)
  await screenshot('1-composer-expandido')

  await evaluate(`document.querySelector('[data-testid="conversation-composer-expand"]').click()`)
  await waitFor(`!!document.querySelector('[data-testid="prompt-editor-modal"]')`, 'editor em tela cheia')
  const modalText = await evaluate(`document.querySelector('[data-testid="prompt-editor-textarea"]').value`)
  check('editor expandido abre com o mesmo rascunho', modalText === LONG_TEXT, { length: modalText.length })
  await screenshot('2-editor-expandido')
  await pressKey('Escape')
  const afterClose = await evaluate(`({ open: !!document.querySelector('[data-testid="prompt-editor-modal"]'), focused: document.activeElement === ${FIELD} })`)
  check('Escape fecha o editor e devolve o foco ao campo', !afterClose.open && afterClose.focused, afterClose)

  await evaluate(`(() => {
    const field = ${FIELD}
    field.value = 'curto'
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })()`)
  await wait(RENDER_WAIT_MS)
  const collapsed = await evaluate(`!document.querySelector('[data-testid="conversation-composer-expand"]')`)
  check('texto curto volta à pílula de uma linha', collapsed, { collapsed })
}

async function monitorChecks() {
  await evaluate(`(async () => {
    const { dispatchVokiaEvent } = await import('/src/features/team/eventRegistry.ts')
    dispatchVokiaEvent({ type: 'agent-state', agent: 'vexa', state: 'thinking', projectId: ${PROJECT_ID} })
    dispatchVokiaEvent({
      type: 'agent-activity',
      agent: 'vexa',
      projectId: ${PROJECT_ID},
      activity: { tools: [
        { callId: 'c1', name: 'Bash', category: 'command', target: '', status: 'running', detail: { kind: 'command', command: 'npm test -- --watch=false' } },
        { callId: 'c2', name: 'Read', category: 'read', target: 'src/app.ts', status: 'running' },
        { callId: 'c3', name: 'Bash', category: 'command', target: 'git status', status: 'ok' },
      ] },
    })
    dispatchVokiaEvent({
      type: 'agent-children',
      agent: 'vexa',
      projectId: ${PROJECT_ID},
      children: [
        { id: 'proc:100', kind: 'process', label: 'node.exe', state: 'thinking', pid: 100, parentPid: 1 },
        { id: 'proc:101', kind: 'process', label: 'vitest', state: 'thinking', pid: 101, parentPid: 100 },
      ],
    })
  })()`)
  await waitFor(`!!document.querySelector('[data-testid="background-monitor"]')`, 'monitor de segundo plano')
  const header = await evaluate(`document.querySelector('[data-testid="background-monitor"] button').textContent.replace(/\\s+/g, ' ').trim()`)
  check('monitor resume comandos e processos em execução', header.includes('3') && header.includes('npm test'), { header })
  await evaluate(`document.querySelector('[data-testid="background-monitor"] button').click()`)
  await wait(RENDER_WAIT_MS * 3)
  const rows = await evaluate(`({
    commands: [...document.querySelectorAll('[data-testid="background-command"]')].map((row) => row.textContent.replace(/\\s+/g, ' ').trim()),
    processes: [...document.querySelectorAll('[data-testid="background-process"]')].map((row) => row.textContent.replace(/\\s+/g, ' ').trim()),
  })`)
  check('só o comando em execução aparece, com tempo decorrido', rows.commands.length === 1 && /npm test.*\d+s$/.test(rows.commands[0]), rows)
  check('subprocessos aparecem em árvore', rows.processes.length === 2 && rows.processes[1].includes('vitest'), rows)
  await screenshot('3-monitor-segundo-plano')

  await evaluate(`(async () => {
    const { dispatchVokiaEvent } = await import('/src/features/team/eventRegistry.ts')
    dispatchVokiaEvent({ type: 'agent-children', agent: 'vexa', projectId: ${PROJECT_ID}, children: [] })
    dispatchVokiaEvent({ type: 'agent-activity', agent: 'vexa', projectId: ${PROJECT_ID}, activity: { tools: [] } })
  })()`)
  await wait(RENDER_WAIT_MS)
  const gone = await evaluate(`!document.querySelector('[data-testid="background-monitor"]')`)
  check('monitor some quando nada mais roda', gone, { gone })
}

async function planPickerChecks() {
  await evaluate(`(() => {
    const backlog = ${PINIA}.get('backlog')
    backlog.items = [${JSON.stringify(BACKLOG_ITEM)}]
    ${PINIA}.get('itemPlan').openDialog('T1', 'pedir')
  })()`)
  await waitFor(`!!document.querySelector('[data-testid="plan-agent-slot"]')`, 'diálogo de pedir plano')
  await evaluate(`document.querySelector('[data-testid="plan-agent-slot"] button').click()`)
  await waitFor(`!!${PICKER_POPOVER}`, 'lista de quem planeja')
  await wait(RENDER_WAIT_MS)
  const box = await evaluate(`(() => {
    const popover = ${PICKER_POPOVER}
    const rect = popover.getBoundingClientRect()
    return {
      top: rect.top,
      bottom: rect.bottom,
      viewport: innerHeight,
      scrolls: popover.scrollHeight > popover.clientHeight,
      options: popover.querySelectorAll('[role="radio"]').length,
    }
  })()`)
  check('lista com muitos agentes cabe na janela', box.top >= 0 && box.bottom <= box.viewport, box)
  check('lista rola para alcançar todos os agentes', box.scrolls && box.options === MANY_AGENTS.length, box)
  await screenshot('4-seletor-quem-planeja')
  await evaluate(`(() => {
    const popover = ${PICKER_POPOVER}
    popover.querySelectorAll('[role="radio"]')[${MANY_AGENTS.length - 1}].focus()
  })()`)
  await wait(RENDER_WAIT_MS)
  const lastVisible = await evaluate(`(() => {
    const popover = ${PICKER_POPOVER}
    const last = popover.querySelectorAll('[role="radio"]')[${MANY_AGENTS.length - 1}].getBoundingClientRect()
    const rect = popover.getBoundingClientRect()
    return last.bottom <= rect.bottom + 1 && last.top >= rect.top - 1
  })()`)
  check('último agente alcançável dentro da lista', lastVisible, { lastVisible })
  await screenshot('5-seletor-ultimo-agente')
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  const socket = await connect()
  try {
    await openConversation()
    await composerChecks()
    await monitorChecks()
    await planPickerChecks()
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed)
  console.log(`\n${results.length - failed.length}/${results.length} verificações passaram; evidências em ${OUT_DIR}`)
  if (failed.length > 0) process.exitCode = 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
