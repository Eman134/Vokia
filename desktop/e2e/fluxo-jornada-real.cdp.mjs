// Jornada completa num único E2E, com o Claude real nos agentes: o roteiro só faz o que um usuário faz (escreve, clica e lê a tela).
// Uso via fluxo-jornada-real-rodar.sh. Um cenário que falha vira check e a jornada segue; cota esgotada encerra tudo.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { createKit } from './apoio-fases.mjs'
import { createCdp, dismissCornerOverlays, sleep } from './cdp-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'
import { STORE } from './store-acessor.mjs'
import { CONVERSATION_SCENARIOS, PROJECT_FILES } from './jornada/conversa.mjs'
import { CLOSING_SCENARIOS } from './jornada/encerramento.mjs'
import { DELIVERY_SCENARIOS } from './jornada/entrega.mjs'
import { createReader } from './jornada/leitura.mjs'
import { REQUEST_SCENARIOS } from './jornada/pedidos.mjs'
import { PROTOTYPE_SCENARIOS } from './jornada/prototipo.mjs'
import { createScreen } from './jornada/tela.mjs'
import { THREAD_SCENARIOS } from './jornada/threads.mjs'
import { createUser, QuotaError } from './jornada/usuario.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = resolve(process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-fluxo-jornada-real')
const MODEL = process.env.E2E_MODEL ?? 'haiku'
const PROJECT_NAME = 'Jornada E2E'
const PROJECT_PREFIX = 'vokia-e2e-jornada-'
const IMPLEMENTATION_KIND = 'implementar'
const SETTLE_MS = 800
const PROVIDER = 'claude'
// Mesmo limite em que o app pausa os agentes (PAUSE_THRESHOLD em usagePlans.ts).
const MAX_USAGE_PERCENT = 90

// A ordem importa: cada bloco usa o canal, os cards e o contexto de conversa deixados pelos anteriores.
// E2E_ONLY="criar canais,pedir um card" repete só esses cenários; quem depende de outro precisa listar os dois.
const ONLY = process.env.E2E_ONLY?.split(',').map((name) => name.trim())
const SCENARIOS = [...CONVERSATION_SCENARIOS, ...THREAD_SCENARIOS, ...REQUEST_SCENARIOS, ...DELIVERY_SCENARIOS, ...PROTOTYPE_SCENARIOS, ...CLOSING_SCENARIOS].filter(([name]) => !ONLY || ONLY.includes(name))

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2efluxojornada',
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-fluxo-jornada-real.md',
  title: 'Jornada completa do usuário com o Claude real',
  scriptName: 'fluxo-jornada-real.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/fluxo-jornada-real-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke } = cdp

async function invokeOk(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

// Preparação que o usuário faria em janelas nativas ou uma vez só: escolher a pasta e o modelo.
async function openProject() {
  await dismissCornerOverlays(evaluate)
  // Pela store, como nas Configurações: o comando sozinho não avisa a interface de que o provedor mudou.
  await evaluate(`${STORE('activeLlm')}.saveActive({ cli: ${JSON.stringify(PROVIDER)}, model: ${JSON.stringify(MODEL)} })`)
  const folder = createGitRepo(PROJECT_PREFIX, PROJECT_FILES)
  await selectFolderProject(evaluate, { name: PROJECT_NAME, folder, storeJs: STORE })
  const project = (await invokeOk('list_projects')).find((item) => item.name === PROJECT_NAME)
  return { folder, projectId: project.id }
}

// O segundo membro dos canais é um agente de implementação do time padrão.
async function pickWorker(projectId) {
  const { layers, placements } = await invokeOk('get_orchestration', { projectId })
  const layerIds = layers.filter((layer) => layer.kind === IMPLEMENTATION_KIND).map((layer) => layer.id)
  const placement = placements.find((item) => layerIds.includes(item.layerId))
  if (!placement) throw new Error('o time padrão não tem agente de implementação')
  return placement.agentId
}

async function createContext() {
  const { folder, projectId } = await openProject()
  const screen = createScreen(cdp)
  const worker = await pickWorker(projectId)
  const workerName = await evaluate(`${STORE('roster')}.nameOf(${JSON.stringify(worker)})`)
  return {
    check: kit.check,
    evaluate,
    readDb: kit.readDb,
    outDir: OUT_DIR,
    model: MODEL,
    projectId,
    projectName: PROJECT_NAME,
    screen,
    reader: createReader({ invoke, projectId, folder }),
    user: createUser({ screen, evaluate, readDb: kit.readDb, projectId }),
    state: { worker, workerName },
  }
}

// Com a franquia no fim os agentes são pausados e a jornada só gastaria o que resta.
async function ensureQuota() {
  await invokeOk('refresh_plan_usage', { providerId: PROVIDER })
  await sleep(SETTLE_MS)
  const windows = await evaluate(`(({ primary, secondary } = {}) => [primary, secondary].filter(Boolean).map(({ kind, percent, resetsAt }) => ({ kind, percent, resetsAt })))(${STORE('usage')}.providers[${JSON.stringify(PROVIDER)}])`)
  console.log(`uso do plano: ${JSON.stringify(windows)}`)
  if (windows.some(({ percent }) => percent >= MAX_USAGE_PERCENT)) throw new QuotaError(`franquia do Claude quase esgotada: ${JSON.stringify(windows)}`)
}

async function runJourney() {
  await ensureQuota()
  const ctx = await createContext()
  for (const [index, [name, scenario]] of SCENARIOS.entries()) {
    console.log(`\n--- ${name}`)
    try {
      await scenario(ctx)
    } catch (error) {
      kit.check(`cenário "${name}" foi até o fim`, false, String(error?.stack ?? error))
      if (error instanceof QuotaError) return
    } finally {
      writeFileSync(join(OUT_DIR, `${String(index + 1).padStart(2, '0')}-${name.replace(/[^\p{L}\d]+/gu, '-')}.png`), await ctx.screen.screenshot())
    }
  }
}

let finished = false
// Se o app cai, as promessas do CDP nunca resolvem e o Node sairia com 0, como se a jornada tivesse acabado.
process.on('exit', () => {
  if (MODE === 'run' && !finished) kit.check('a jornada chegou ao fim com o app aberto', false)
})

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    kit.resetDataDir()
    mkdirSync(OUT_DIR, { recursive: true })
    return
  }
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS)
    await runJourney()
  } finally {
    cdp.close()
  }
}

main().then(() => (finished = true)).catch((error) => {
  finished = true
  kit.check('roteiro terminou sem exceção', false, String(error?.stack ?? error))
  process.exitCode = 1
})
