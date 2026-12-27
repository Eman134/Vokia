// E2E do resumo de trabalho na ActionBar. Uso (via barra-trabalho-rodar.sh): node e2e/barra-trabalho.cdp.mjs
// Formas de falha cobertas: comandos crus na barra, thread que não alterna, largura pulando a cada troca,
// seta de volta na barra recolhida, lista global sem acesso pelos avatares e campo espremido no fluxo de novo projeto.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const SETTLE_MS = 600
const COMPACT_MAX_PX = 416
const FIELD_MIN_PX = 120
const WIDTHS = [1280, 900, 640]
const COMMAND = 'Executando via Vokia shell cd desktop && npm run typecheck'
const THREADS = [
  { title: 'Corrigir login', agentId: 'ember', agentName: 'Ember' },
  { title: 'Revisar a página de configurações do projeto', agentId: 'argo', agentName: 'Argo' },
]

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-barra-trabalho.md',
  title: 'Resumo de trabalho na ActionBar',
  scriptName: 'barra-trabalho.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/barra-trabalho-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)

const emit = (event, payload) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: ${JSON.stringify(event)}, payload: ${JSON.stringify(payload)} }).then(() => true)`)

const readBar = () =>
  evaluate(`(() => {
    const threads = document.querySelector('[data-testid="working-threads"]')
    const form = document.querySelector('[data-testid="agent-dash"]')?.closest('form')
    if (!form) return null
    const box = form.getBoundingClientRect()
    return {
      summary: threads?.firstElementChild?.textContent ?? null,
      thread: threads?.querySelector('[aria-hidden="false"]')?.textContent ?? null,
      text: form.innerText,
      width: Math.round(box.width),
      inside: box.left >= 0 && box.right <= window.innerWidth,
      arrow: form.querySelector('[data-testid="global-status"]') !== null,
      field: Math.round(form.querySelector('input[role="combobox"]')?.getBoundingClientRect().width ?? 0),
    }
  })()`)

async function startThread({ title, agentId, agentName }) {
  const created = await invoke('create_ephemeral_room', {
    draft: { kind: 'chat', title, projectId: null, instructions: '', isTemporary: false, providerId: null, model: null, members: [{ projectId: null, agentId, agentName }] },
  })
  if (created.err !== undefined) throw new Error(JSON.stringify(created.err))
  await evaluate(`${STORE('ephemeral')}.loadRooms().then(() => true)`)
  const roomId = created.ok.id
  await emit('ephemeral:turn-agent', { roomId, agentId, agentName, providerId: 'claude', model: 'opus', branch: false })
  await emit('ephemeral:activity', { roomId, agentId, agentName, activity: { tools: [], currentStepLabel: `${COMMAND} ${agentName}` } })
}

async function checkCompact() {
  const shown = await waitUntil(async () => (await readBar())?.thread, TIMEOUT_MS)
  await waitUntil(() => evaluate(`document.querySelectorAll('[data-testid="working-threads"] [aria-hidden]').length === ${THREADS.length}`), TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const first = await readBar()
  check('vários agentes: a barra diz "Trabalhando em" e a thread', Boolean(shown) && first.summary === 'Trabalhando em' && THREADS.some(({ title }) => title === first.thread), first)
  check('nenhum comando cru aparece na barra', !first.text.includes('Executando via'), first.text)
  check('a barra recolhida não tem a seta', first.arrow === false)
  await screenshot('01-compacta')
  await waitUntil(async () => (await readBar()).thread !== first.thread, TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const second = await readBar()
  check('a thread alterna', second.thread !== first.thread && THREADS.some(({ title }) => title === second.thread), [first.thread, second.thread])
  check('a largura não muda na troca', second.width === first.width, [first.width, second.width])
  await screenshot('02-compacta-alternada')
  for (const width of WIDTHS) {
    await viewport(width, 800)
    await sleep(SETTLE_MS)
    const bar = await readBar()
    check(`${width}px: a barra recolhida cabe e é compacta`, bar.inside && bar.width <= COMPACT_MAX_PX, bar)
  }
  await screenshot('03-compacta-estreita')
  await viewport(WIDTHS[0], 800)
}

async function checkList() {
  const toggle = () => evaluate(`document.querySelector('[data-testid="agent-dash"]').click()`)
  const listed = () => evaluate(`document.querySelector('[data-testid="global-status-list"]')?.innerText ?? null`)
  await toggle()
  await waitUntil(listed, TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const text = (await listed()) ?? ''
  check('os avatares abrem a lista com as threads', THREADS.every(({ title }) => text.includes(title)), text)
  await screenshot('04-lista')
  await toggle()
  await sleep(SETTLE_MS)
  check('clicar de novo nos avatares fecha a lista', (await listed()) === null)
}

async function checkFlow() {
  await evaluate(`${STORE('flow')}.start('novo-projeto')`)
  await evaluate(`${STORE('appPreferences')}.setActionBarMode('always-open')`)
  for (const width of WIDTHS) {
    await viewport(width, 800)
    await sleep(SETTLE_MS)
    const bar = await readBar()
    check(`novo projeto em ${width}px: cabe e o campo tem espaço`, bar.inside && bar.field >= FIELD_MIN_PX, bar)
    await screenshot(`05-novo-projeto-${width}`)
  }
  await evaluate(`${STORE('flow')}.finish()`)
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(WIDTHS[0], 800)
  await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await evaluate(`${STORE('navigation')}.goTo('backlog')`)
  for (const thread of THREADS) await startThread(thread)
  await checkCompact()
  await checkList()
  await checkFlow()
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)
