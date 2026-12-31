// E2E do estado dos agentes por lugar. Uso (via estado-na-thread-rodar.sh): node e2e/estado-na-thread.cdp.mjs
// App Tauri real e banco novo; os eventos do turno são injetados com o formato que o backend emite.
// Que o backend não emite nada da thread para o projeto está em ephemeral_turn_tests.rs e permission_broker_tests.rs.
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const ROOM_TITLE = 'Configurar o flow Engenharia'
const testId = (id) => `[data-testid=${id}]`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-estado-na-thread.md',
  title: 'Estado dos agentes no lugar certo',
  scriptName: 'estado-na-thread.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/estado-na-thread-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const emit = (event, payload) => must('plugin:event|emit', { event, payload })
const vokia = (payload) => emit('vokia://event', payload)
const count = (selector) => evaluate(`document.querySelectorAll(${JSON.stringify(selector)}).length`)
const running = () => evaluate(`${STORE('globalWork')}.running.map((item) => item.title + ' · ' + item.agent + ' · ' + item.detail)`)
const openChannel = (target, projectId) => evaluate(`${STORE('workHub')}.openChannel(${JSON.stringify(target)}, ${projectId}).then(() => true)`)
const openRoom = (id) => evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(id)})`)
const rowWorking = (title) =>
  evaluate(`[...document.querySelectorAll('${testId('sidebar-thread')}')].some((row) => row.innerText.includes(${JSON.stringify(title)}) && (row.querySelector('${testId('sidebar-thread-working')}') || row.parentElement.querySelector('${testId('sidebar-thread-working')}')) !== null)`)
const speakers = () =>
  evaluate(`[...document.querySelectorAll('${testId('ephemeral-agent-responding')}')].map((block) => block.querySelector('.font-semibold').textContent.trim() + ' · ' + block.querySelector('${testId('ephemeral-agent-status-label')}').textContent.trim())`)

async function inChannels(projectId, channelId, expected, label) {
  for (const [name, target] of [['#geral', 'geral'], ['#dev', channelId]]) {
    await openChannel(target, projectId)
    await sleep(500)
    const shown = await count(testId('agent-thinking-stop'))
    check(`${label}: ${name} mostra ${expected[name] ?? 0} agente trabalhando`, shown === (expected[name] ?? 0), shown)
  }
}

// A barra muda de largura quando o ponteiro entra nela; o clique sintético por coordenada erraria o botão.
async function nowPanel(evidence) {
  await evaluate(`document.querySelector('${testId('global-status')}').click()`)
  await waitUntil(() => count(testId('global-status-list')), TIMEOUT_MS)
  await sleep(400)
  const text = await evaluate(`document.querySelector('${testId('global-status-list')}')?.innerText ?? ''`)
  await screenshot(evidence)
  await evaluate(`document.querySelector('${testId('global-status')}').click()`)
  return text
}

async function foreignProjectChannel() {
  const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-outro-'))
  const other = await must('create_project', { input: { name: 'Outro projeto', symbol: 'folder', description: '', origin: { kind: 'folder', path: folder } } })
  const channel = await must('create_channel', { projectId: other.id, name: 'suporte', members: ['ember', 'argo'] })
  return { projectId: other.id, channelId: channel.id, folder }
}

async function scenario(projectId) {
  const room = await must('create_ephemeral_room', {
    draft: {
      kind: 'chat', title: ROOM_TITLE, projectId: null, instructions: '', isTemporary: false, providerId: null, model: null,
      members: [{ projectId: null, agentId: 'ember', agentName: 'Ember' }],
    },
  })
  const channel = await must('create_channel', { projectId, name: 'dev', members: ['ember', 'argo'] })
  await evaluate(`${STORE('channels')}.load().then(() => true)`)
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'user', toAgent: 'Ember', text: 'Configure o flow' })
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  const speak = (agentId, agentName, branch) =>
    emit('ephemeral:turn-agent', { roomId: room.id, agentId, agentName, providerId: 'claude', model: 'opus', branch })
  const act = (agentId, agentName, currentStepLabel) =>
    emit('ephemeral:activity', { roomId: room.id, agentId, agentName, activity: { tools: [], currentStepLabel } })
  const permission = {
    type: 'permission', id: 'p1', agent: 'argo', tool: 'Bash', detail: 'git push', projectId: 0,
    expiresAt: Date.now() + 600000, approvedBefore: 0, suggestAlways: false, rootCommand: 'git', roomId: room.id,
  }

  await openRoom(room.id)
  await speak('argo', 'Argo', false)
  await act('argo', 'Argo', 'Lendo os papéis')
  await waitUntil(async () => (await speakers()).length === 1, TIMEOUT_MS)
  check('delegação: a lista global aponta a thread', JSON.stringify(await running()) === JSON.stringify([`${ROOM_TITLE} · argo · Lendo os papéis`]), await running())
  check('delegação: a linha da thread mostra que há agente trabalhando', await rowWorking(ROOM_TITLE))
  await inChannels(projectId, channel.id, {}, 'delegação na thread')
  const list = await nowPanel('01-agora-na-thread')
  check('delegação: o painel "Agora" mostra a thread e não #geral', list.includes(ROOM_TITLE) && !list.includes('#geral'), list)

  await vokia(permission)
  await sleep(300)
  check('permissão: a thread aparece esperando', (await running())[0]?.startsWith(`${ROOM_TITLE} · argo · `) && !(await running())[0].includes('Lendo'), await running())
  await openRoom(room.id)
  await waitUntil(() => count(testId('permission-card')), TIMEOUT_MS)
  check('permissão: o pedido está na thread', (await count(testId('permission-card'))) >= 1)
  await screenshot('02-permissao-na-thread')
  await inChannels(projectId, channel.id, {}, 'permissão na thread')
  await vokia({ type: 'permission-closed', id: 'p1', projectId: 0, outcome: 'allowed' })

  await openRoom(room.id)
  await speak('ember', 'Ember', false)
  await speak('argo', 'Argo', true)
  await speak('lumen', 'Lumen', true)
  await act('argo', 'Argo', 'Lendo Rust')
  await act('lumen', 'Lumen', 'Lendo CSS')
  await waitUntil(async () => (await speakers()).length === 2, TIMEOUT_MS)
  const parallel = await speakers()
  check('paralelo: cada agente com a própria atividade', parallel.length === 2 && /Argo.*Rust/.test(parallel[0]) && /Lumen.*CSS/.test(parallel[1]), parallel)
  await screenshot('03-paralelo')
  await emit('ephemeral:branch-finished', { roomId: room.id, agentId: 'argo' })
  await emit('ephemeral:branch-finished', { roomId: room.id, agentId: 'lumen' })
  await waitUntil(async () => (await speakers()).length === 1, TIMEOUT_MS)
  check('paralelo: quem delegou volta quando todos terminam', /Ember/.test((await speakers())[0]), await speakers())

  await emit('ephemeral:turn-finished', { roomId: room.id, error: null, interrupted: null })
  await waitUntil(async () => (await running()).length === 0, TIMEOUT_MS)
  check('fim do turno: nenhum estado fica preso', (await running()).length === 0 && !(await rowWorking(ROOM_TITLE)), await running())

  await vokia({ type: 'agent-state', agent: 'argo', state: 'thinking', projectId, channelId: channel.id })
  await sleep(300)
  check('canal: o trabalho pedido em #dev aponta #dev', (await running())[0]?.startsWith('#dev · argo'), await running())
  await inChannels(projectId, channel.id, { '#dev': 1 }, 'trabalho no canal')
  await screenshot('04-canal-dev')
  await openRoom(room.id)
  await sleep(400)
  check('canal: a thread não mostra o agente do canal', (await speakers()).length === 0, await speakers())
  await vokia({ type: 'agent-state', agent: 'argo', state: 'idle', projectId, channelId: channel.id })

  const foreign = await foreignProjectChannel()
  const foreignWork = { type: 'agent-state', agent: 'ember', projectId: foreign.projectId, channelId: foreign.channelId }
  await vokia({ ...foreignWork, state: 'thinking' })
  const named = await waitUntil(async () => (await running())[0]?.startsWith('#suporte · ember'), TIMEOUT_MS)
  check('outro projeto: o trabalho aparece com o nome do canal de lá', named, await running())
  await openChannel('geral', projectId)
  check('outro projeto: o painel "Agora" cita #suporte', (await nowPanel('05-agora-outro-projeto')).includes('#suporte'))
  await vokia({ ...foreignWork, state: 'idle' })
  rmSync(foreign.folder, { recursive: true, force: true })
  await openRoom(room.id)

  const card = { id: 'docs', name: 'Docs', transport: 'stdio', target: 'npx docs', enabled: true, toolCount: 3 }
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'argo', toAgent: 'user', text: `<!-- vokia:connector:${JSON.stringify(card)} -->` })
  await evaluate(`${STORE('ephemeral')}.loadMessages(${JSON.stringify(room.id)}).then(() => true)`)
  check('conector: o cartão aparece na thread', await waitUntil(() => count(testId('connector-message-card')), TIMEOUT_MS))
  await screenshot('06-conector')
}

// Falhas cobertas: provedor direto com avatar de agente sorteado e nome cru na decisão ou na ActionBar, e agente do elenco trocado por logo.
async function directProviderScenario() {
  const draft = { kind: 'chat', projectId: null, instructions: '', isTemporary: false, model: null }
  const direct = await must('create_ephemeral_room', { draft: { ...draft, title: 'Direto no Claude', providerId: 'claude', members: [] } })
  const team = await must('create_ephemeral_room', {
    draft: { ...draft, title: 'Com o Argo', providerId: null, members: [{ projectId: null, agentId: 'argo', agentName: 'Argo' }] },
  })
  await must('append_ephemeral_message', { roomId: direct.id, fromAgent: 'claude', toAgent: 'user', text: 'Há dois caminhos.' })
  await evaluate(`${STORE('ephemeral')}.loadRooms().then(() => true)`)
  await openRoom(direct.id)
  await evaluate(`${STORE('ephemeral')}.loadMessages(${JSON.stringify(direct.id)}).then(() => true)`)
  const speakIn = (roomId, agentId, agentName) =>
    emit('ephemeral:turn-agent', { roomId, agentId, agentName, providerId: 'claude', model: 'opus', branch: false })
  await speakIn(direct.id, 'claude', 'Claude')
  await speakIn(team.id, 'argo', 'Argo')
  await vokia({ type: 'decision', id: 9801, agent: 'claude', kind: 'escolha', title: 'Quando restaurar?', detail: '', options: ['Agora', 'Depois'], projectId: null, itemId: null, roomId: direct.id })

  const card = testId('decision-card-decisao-9801')
  await waitUntil(() => count(card), TIMEOUT_MS)
  check('provedor direto: a decisão traz o logo do provedor', (await count(`${card} [data-provider-avatar=claude]`)) === 1)
  const cardText = await evaluate(`document.querySelector(${JSON.stringify(card)})?.innerText ?? ''`)
  check('provedor direto: a decisão traz o nome do provedor', cardText.includes('Claude · Quando restaurar?'), cardText)

  const dash = testId('agent-dash')
  await waitUntil(() => count(dash), TIMEOUT_MS)
  check('provedor direto: a ActionBar traz o logo do provedor', (await count(`${dash} [data-provider-avatar=claude]`)) === 1)
  check('agente do elenco: a ActionBar mantém o retrato dele', (await count(`${dash} svg[aria-label="Avatar de Argo"]`)) === 1)
  await screenshot('07-provedor-direto')
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await scenario(project.id)
  await directProviderScenario()
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)
