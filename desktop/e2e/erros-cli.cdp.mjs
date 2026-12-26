// E2E do item 107 (erros das CLIs com UX clara). Uso (via erros-cli-rodar.sh):
//   node e2e/erros-cli.cdp.mjs <pre|run|report> <pilha|limite|login>
// App Tauri real, CLI falso em e2e/fake-claude que sai com código 1 e despeja a saída técnica no stderr.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-erros-cli'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-erros-cli'
const POLL_MS = 200
const WAIT_MS = 30000
const IDLE_WAIT_MS = 60000
const VOKIA_EVENT = 'vokia://event'
const AGENT = 'axiom'
const SETTLE_MS = 400
const SESSION_SUMMARY = 'A sessão da CLI claude foi encerrada.'
const LIMIT_SUMMARY = 'Limite esgotado'
const STACK_FRAME = 'at replyFor (file:///C:/vokia/e2e/fake-claude/claude.mjs:310:42)'
const STACK_TRACE = `node:internal/errors:496\n    ${STACK_FRAME}\n    at runLive (file:///C:/vokia/e2e/fake-claude/claude.mjs:559:29)\nNode.js v24.19.0`
const LIMIT_JSON = '{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"result":"You\'ve hit your limit"}'
const LIMIT_WITH_RESET = "You've hit your limit · resets 3pm (America/Sao_Paulo)"
const DAY_SECS = 86400
const AUTH_TEXT = 'Invalid API key · Please run /login'
const BALLOON = '[role="status"]'
const DETAILS = '[data-testid="balloon-details"]'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-erros-cli.md',
  title: 'Item 107 · Erros das CLIs com UX clara',
  scriptName: 'erros-cli.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/erros-cli-rodar.sh',
})
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, send } = cdp
const fake = fakeCli(FAKE_DIR ?? '')

function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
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

async function screenshot(name) {
  mkdirSync(OUT_DIR, { recursive: true })
  const shot = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(shot.data, 'base64'))
}

const events = () => evaluate('window.__events ?? []')
const idle = () => waitUntilTrue(() => evaluate(`!['sending', 'thinking'].includes(${STORE('team')}.states.${AGENT})`), 'agente sem pedido em curso', IDLE_WAIT_MS)
const createCard = async (projectId, title) => {
  const created = await invoke('create_backlog_item', { projectId, request: { title, description: null, origin: 'usuario', links: [] } })
  if (created.err !== undefined) throw new Error(`create_backlog_item falhou: ${JSON.stringify(created.err)}`)
  return created.ok
}
const crash = async (projectId, title, text, { withCard = true } = {}) => {
  const card = withCard ? await createCard(projectId, title) : { id: undefined }
  const since = (await events()).length
  fake.reset({ fail: { match: 'quebra', text } })
  await invoke('send_request', { to: AGENT, projectId, text: `quebra ${title}`, itemId: card.id })
  await idle()
  fake.reset({})
  return { ...card, after: (await events()).slice(since) }
}
const errorsOf = (crashed) => crashed.after.filter((event) => event.type === 'message' && event.isError)
const flowTypes = (crashed) => crashed.after.filter((event) => !['agent-state', 'message', 'turn-continuation', 'task-result'].includes(event.type)).map((event) => event.type)

async function setup() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate)
  await evaluate(`(() => { window.__events = []; const handler = window.__TAURI_INTERNALS__.transformCallback((e) => window.__events.push(e.payload)); return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: '${VOKIA_EVENT}', target: { kind: 'Any' }, handler }) })()`)
  return project
}

async function openAgentConversation() {
  await evaluate(`[...document.querySelectorAll('button')].find((item) => item.textContent.trim().startsWith('Agentes'))?.click()`)
  await sleep(SETTLE_MS)
  await evaluate(`[...document.querySelectorAll('span, p, div')].find((item) => item.children.length === 0 && item.textContent.trim() === 'Axiom')?.click()`)
  await sleep(SETTLE_MS)
}

const noUnhandledErrors = async () => verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))

// Falha de sessão: a CLI cai com stack trace; a conversa mostra um resumo e guarda a saída técnica depois da primeira linha.
async function stackTrace() {
  const project = await setup()
  const card = await crash(project.id, 'Pilha de erro', STACK_TRACE)
  const [stack] = errorsOf(card)
  const [summary, ...details] = (stack?.text ?? '').split('\n')
  verify('sessão encerrada: a primeira linha é só o resumo, sem o stack trace', summary === SESSION_SUMMARY, stack?.text)
  verify('sessão encerrada: a saída técnica completa fica depois da primeira linha, para "Ver detalhes"', details.join('\n').includes(STACK_FRAME) && details.join('\n').includes('Node.js v24.19.0'), details)
  const balloon = await waitUntilTrue(() => evaluate(`(() => {
    const node = [...document.querySelectorAll('${BALLOON}')].find((item) => item.querySelector('p')?.innerText === ${JSON.stringify(SESSION_SUMMARY)})
    const details = node?.querySelector('${DETAILS}')
    return node === undefined ? false : { title: node.querySelector('p')?.innerText ?? '', hasDetails: details !== null, open: details?.open ?? null, detailText: details?.textContent ?? '' }
  })()`), 'balão de erro na barra')
  verify('balão: o título é só o resumo e a saída técnica fica recolhida em "Ver detalhe técnico"', balloon.title === SESSION_SUMMARY && balloon.hasDetails && balloon.open === false, balloon)
  verify('balão: a saída técnica completa está nos detalhes', balloon.detailText.includes(STACK_FRAME), balloon.detailText)
  await evaluate(`[...document.querySelectorAll('${BALLOON}')].find((item) => item.querySelector('p')?.innerText === ${JSON.stringify(SESSION_SUMMARY)}).querySelector('${DETAILS} summary').click()`)
  await sleep(SETTLE_MS)
  await screenshot('balao-pilha')
  await evaluate(`[...document.querySelectorAll('${BALLOON}')].forEach((item) => item.querySelector('button')?.click())`)

  await crash(project.id, 'Pilha na conversa', STACK_TRACE, { withCard: false })
  await openAgentConversation()
  await screenshot('conversa-antes')
  const message = await waitUntilTrue(() => evaluate(`(() => {
    const node = document.querySelector('[data-testid="agent-error-message"]')
    const details = node?.querySelector('[data-testid="agent-error-details"]')
    return node === null ? false : { title: node.querySelector('span')?.innerText.trim() ?? '', hasDetails: details !== null, open: details?.open ?? null, detailText: details?.textContent ?? '' }
  })()`), 'mensagem de erro na conversa')
  verify('conversa: a mensagem de erro mostra só o resumo e a saída técnica fica recolhida', message.title === SESSION_SUMMARY && message.hasDetails && message.open === false, message)
  verify('conversa: a saída técnica completa está nos detalhes', message.detailText.includes(STACK_FRAME), message.detailText)
  await evaluate(`document.querySelector('[data-testid="agent-error-details"] summary').click()`)
  await sleep(SETTLE_MS)
  await screenshot('conversa-pilha')
  await noUnhandledErrors()
}

// Limite que a CLI só informa no texto de saída vira o fluxo de limite, sem JSON cru na conversa.
async function limitText() {
  const project = await setup()
  const card = await crash(project.id, 'Limite no texto', LIMIT_JSON)
  const limitFlow = flowTypes(card).filter((type) => ['usage-limit-failed', 'agent-pauses-changed'].includes(type))
  verify('limite no texto de saída: abre o fluxo de limite (aviso de limite ou pausa) neste pedido', limitFlow.length > 0, flowTypes(card))
  verify('limite no texto de saída: a conversa mostra só "Limite esgotado", sem JSON cru', errorsOf(card).length > 0 && errorsOf(card).every((event) => event.text === LIMIT_SUMMARY), errorsOf(card))

  await noUnhandledErrors()
}

// "resets 3pm" no texto de saída vira a janela e a data de renovação do limite.
async function limitDate() {
  const project = await setup()

  const dated = await crash(project.id, 'Limite com data', LIMIT_WITH_RESET)
  const failed = dated.after.find((event) => event.type === 'usage-limit-failed')
  const nowSecs = Math.floor(Date.now() / 1000)
  verify('limite com "resets 3pm" no texto: o evento de limite traz a janela e a data de renovação (nas próximas 24 h)', failed?.window === 'five-hour' && failed.resetsAt > nowSecs && failed.resetsAt <= nowSecs + DAY_SECS, failed)
  await openAgentConversation()
  const hint = await waitUntilTrue(() => evaluate(`[...document.querySelectorAll('p, span')].some((node) => node.innerText?.includes('O limite volta'))`), 'aviso de limite com a renovação')
  verify('limite com data: a conversa mostra quando o limite renova', hint, hint)
  const rawOutput = await evaluate(`document.body.innerText.includes(${JSON.stringify(LIMIT_WITH_RESET)})`)
  verify('limite com data: o aviso não despeja a saída bruta da CLI', rawOutput === false, rawOutput)
  await noUnhandledErrors()
}

// Texto de autenticação da CLI vira o aviso de provedor desativado, não a saída bruta.
async function loginText() {
  const project = await setup()
  const card = await crash(project.id, 'Sem login', AUTH_TEXT)
  const raw = card.after.filter((event) => JSON.stringify(event).includes(AUTH_TEXT) && event.type !== 'provider-disabled')
  verify('texto de autenticação: vira o aviso de provedor desativado neste pedido', flowTypes(card).includes('provider-disabled'), card.after.filter((event) => event.type === 'error'))
  verify('texto de autenticação: a saída bruta da CLI não aparece na conversa', raw.length === 0, raw)
  await noUnhandledErrors()
}

const SCENARIOS = { 'pilha': stackTrace, 'limite': limitText, 'limite-data': limitDate, 'login': loginText }

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await SCENARIOS[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
