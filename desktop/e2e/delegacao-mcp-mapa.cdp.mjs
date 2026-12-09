// E2E de aceite da OR-9: a delegação pela ferramenta MCP `delegate` respeita o mapa. Uso (via delegacao-mcp-mapa-rodar.sh):
// node e2e/delegacao-mcp-mapa.cdp.mjs <pre|run|post|report|restore> <fase>
// App Tauri real, servidor MCP real e CLI falso chamando `delegate` (comando "ferramenta delegate <json>").
// Formas de falha cobertas: destino permitido recusado, destino sem regra aceito (agente da camada Revisão chamado ou passagem
// registrada), recusa sem a lista de destinos permitidos, evento fora do par aceito.
import { join } from 'node:path'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createApoio } from './orq-aceite-comum.mjs'

const [COMMAND, PHASE] = process.argv.slice(2)
const IDENTIFIER = 'com.vokia.desktop.e2eorq9'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-delegacao-mcp-mapa'
const SETTLE_MS = 1500
const TOOL_OK = 'Delegação registrada. Termine a resposta agora.'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-delegacao-mcp-mapa.md',
  title: 'Delegação pelo MCP respeita o mapa (OR-9)',
  scriptName: 'delegacao-mcp-mapa.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/delegacao-mcp-mapa-rodar.sh',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const apoio = createApoio({ cdp, fakeDir: process.env.FAKE_CLAUDE_DIR, folderName: 'vokia-e2e-orq9' })
const tool = (name, args) => `ferramenta ${name} ${JSON.stringify(args)}`

async function run() {
  const map = await apoio.setupMap({ execMode: 'sequencia', maxInstances: 1 })
  const { projectId, leader, reviewer, nameOf } = map
  const target = map.implementers.find((id) => id === 'vexa') ?? map.implementers[0]
  const [leaderName, targetName, reviewerName] = [nameOf(leader), nameOf(target), nameOf(reviewer)]
  check('preparo: mapa ligado com Liderança → Implementação e um revisor sem seta de entrada', Boolean(leaderName && targetName && reviewerName), { leaderName, targetName, reviewerName })

  const allowed = await apoio.sendAndWait(projectId, leader, tool('delegate', { agent: targetName, request: 'responda feito' }))
  await sleep(SETTLE_MS)
  const leaderCall = apoio.agentCalls().find((call) => call.role.startsWith(`You are ${leaderName},`) && call.reply?.includes('delegate'))
  check('destino permitido: a ferramenta responde "Delegação registrada" ao líder', allowed.idle && leaderCall?.reply?.includes(TOOL_OK), leaderCall?.reply)
  const delivered = apoio.agentCalls().filter((call) => call.role.startsWith(`You are ${targetName},`) && call.message.includes('responda feito'))
  check('destino permitido: o agente da camada Implementação recebeu o pedido', delivered.length >= 1, apoio.agentCalls().map((call) => call.role.slice(0, 14)))
  const moves = await apoio.ok('list_movements', { projectId })
  const first = moves.at(-1)
  check('destino permitido: a passagem líder → implementador foi registrada com camadas e ação do mapa', moves.length === 1 && first.fromAgent === leader && first.toAgent === target && first.fromLayer === 'lideranca' && first.toLayer === 'implementacao' && first.action === 'delegar', moves)

  const callsBefore = apoio.agentCalls().length
  const refused = await apoio.sendAndWait(projectId, leader, tool('delegate', { agent: reviewerName, request: 'revise já' }))
  await sleep(SETTLE_MS)
  const newCalls = apoio.agentCalls().slice(callsBefore)
  const refusal = newCalls.find((call) => call.role.startsWith(`You are ${leaderName},`))?.reply ?? ''
  const listed = refusal.split('Destinos permitidos:')[1] ?? ''
  check('destino sem regra: a ferramenta recusa com a frase do mapa e a camada de origem', refused.idle && refusal.includes(`${reviewerName} não é um destino permitido para a camada Liderança.`), refusal)
  check('destino sem regra: a recusa lista os destinos permitidos (o implementador) e não o revisor', listed.includes(targetName) && !listed.includes(reviewerName), listed)
  check('destino sem regra: o revisor nunca foi chamado e nenhuma passagem nova foi registrada', newCalls.every((call) => !call.role.startsWith(`You are ${reviewerName},`)) && (await apoio.ok('list_movements', { projectId })).length === 1, newCalls.map((call) => call.role.slice(0, 14)))

  const wrongEvent = await apoio.sendAndWait(projectId, leader, tool('delegate', { agent: targetName, request: 'corrija', event: 'testes_falharam' }))
  await sleep(SETTLE_MS)
  const eventReply = apoio.agentCalls().findLast((call) => call.role.startsWith(`You are ${leaderName},`))?.reply ?? ''
  check('evento fora do par: a ferramenta recusa citando o evento e o par', wrongEvent.idle && eventReply.includes(`O evento testes_falharam não é permitido de ${leaderName} para ${targetName}.`), eventReply)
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
    await run()
  } catch (error) {
    check('execução do roteiro sem exceção', false, String(error?.stack ?? error))
  } finally {
    cdp.close()
  }
}

await main()
