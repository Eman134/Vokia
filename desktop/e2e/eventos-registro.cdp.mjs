// E2E do item 108 (despacho de eventos do front por registro). Uso (via eventos-registro-rodar.sh):
//   node e2e/eventos-registro.cdp.mjs <pre|run|report> <fake>
// App Tauri real: os eventos entram pelo canal "vokia://event" do Tauri, o mesmo que o backend usa, e cada store tem de reagir como antes.
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-eventos-registro'
const VOKIA_EVENT = 'vokia://event'
const SETTLE_MS = 400
const WAIT_MS = 5000
const AGENT = 'ember'
const UNKNOWN_TYPE = 'tipo-que-ninguem-trata'
const HANDLED_TYPES = ['message', 'permission', 'decision', 'console-line', 'agent-pauses-changed', 'execution-mode-changed', 'temporary-overrides-changed', 'plan-usage', 'provider-usage-updated']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-eventos-registro',
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-eventos-registro.md',
  title: 'Item 108 · Despacho de eventos do front por registro',
  scriptName: 'eventos-registro.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/eventos-registro-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate } = cdp

function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}

const emit = async (payload) => {
  await evaluate(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: '${VOKIA_EVENT}', payload: ${JSON.stringify(payload)} })`)
  await sleep(SETTLE_MS)
}
const until = (read, description) => waitUntil(async () => ((await read()) ? true : null), WAIT_MS).then((found) => found ?? false)

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    const project = await selectBaseProject(evaluate)
    await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
    await evaluate(`(() => { window.__warnings = []; const original = console.warn.bind(console); console.warn = (...args) => { window.__warnings.push(args.map(String).join(' ')); original(...args) } })()`)
    const now = Date.now()

    await emit({ type: 'message', from: AGENT, to: 'user', text: 'mensagem do registro', time: now, projectId: project.id })
    verify('message: o feed recebe a mensagem', await until(() => evaluate(`${STORE('feed')}.feed.some((entry) => entry.text === 'mensagem do registro')`), 'feed'), null)

    await emit({ type: 'permission', id: 'perm-108', agent: AGENT, tool: 'Bash', detail: 'ls', projectId: project.id, expiresAt: now + 60000, approvedBefore: 0, suggestAlways: false })
    verify('permission: o feed guarda a permissão pendente', await until(() => evaluate(`${STORE('feed')}.permissions.some((permission) => permission.id === 'perm-108')`), 'permissão'), null)

    await emit({ type: 'decision', id: 9708, agent: AGENT, kind: 'aprovacao', title: 'Decisão do registro', detail: '', options: [], projectId: project.id, itemId: null })
    verify('decision: o store de decisões recebe a decisão', await until(() => evaluate(`${STORE('decisions')}.pending.some((decision) => decision.id === 9708)`), 'decisão'), null)

    await emit({ type: 'console-line', agent: AGENT, projectId: project.id, seq: 1, kind: 'text', text: 'linha do console 108', time: now })
    verify('console-line: o console do agente recebe a linha', await until(() => evaluate(`${STORE('console')}.entriesOf('${AGENT}').some((entry) => entry.text === 'linha do console 108')`), 'console'), null)

    await emit({ type: 'agent-pauses-changed', pauses: [{ projectId: project.id, agent: AGENT }] })
    verify('agent-pauses-changed: o agente aparece pausado', await until(() => evaluate(`${STORE('agentControl')}.isPaused('${AGENT}', ${project.id})`), 'pausa'), null)
    await emit({ type: 'agent-pauses-changed', pauses: [] })
    verify('agent-pauses-changed: ao esvaziar, o agente deixa de estar pausado', await until(() => evaluate(`!${STORE('agentControl')}.isPaused('${AGENT}', ${project.id})`), 'retomada'), null)

    await emit({ type: 'execution-mode-changed', projectId: project.id, mode: 'planejamento' })
    verify('execution-mode-changed: o modo do projeto muda', await until(() => evaluate(`${STORE('execution-mode')}.modeOf(${project.id}) === 'planejamento'`), 'modo'), null)

    await emit({ type: 'temporary-overrides-changed', overrides: [] })
    await emit({ type: 'plan-usage', fiveHour: null, sevenDay: null })
    await emit({ type: 'provider-usage-updated', providerId: 'claude' })
    await emit({ type: UNKNOWN_TYPE })
    const warnings = await evaluate('window.__warnings')
    verify('tipo sem handler: vira aviso no console de desenvolvimento', warnings.some((text) => text.includes(UNKNOWN_TYPE)), warnings)
    verify('tipos com handler não geram aviso', warnings.every((text) => !HANDLED_TYPES.some((type) => text.includes(`"${type}"`) || text.includes(`'${type}'`) || text.endsWith(` ${type}`))), warnings)
    const errors = await evaluate(`window.__errs ?? []`)
    verify('sem exceções não tratadas no WebView', errors.length === 0, errors)
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') {
  await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
} else if (MODE === 'report') kit.report()
