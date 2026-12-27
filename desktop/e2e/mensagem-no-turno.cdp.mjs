// E2E da mensagem mandada com o turno em andamento. Uso (via mensagem-no-turno-rodar.sh): node e2e/mensagem-no-turno.cdp.mjs
// App Tauri real e banco novo; os eventos são injetados com o formato que o backend emite.
// Que o backend separa os trechos e grava nesta ordem está em ephemeral_turn_tests.rs.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const RECAP = 'Achei o componente do avatar.'
const QUESTION = 'Você está travado?'
const REPLY = 'Não estou travado, faltam 2 testes e eles estão rodando.'
const FINAL = 'Avatares corrigidos.'
const testId = (id) => `[data-testid=${id}]`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-mensagem-no-turno.md',
  title: 'Mensagem no meio do turno',
  scriptName: 'mensagem-no-turno.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/mensagem-no-turno-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const emit = (event, payload) => must('plugin:event|emit', { event, payload })
const count = (selector) => evaluate(`document.querySelectorAll(${JSON.stringify(selector)}).length`)
const textOf = (selector) => evaluate(`document.querySelector(${JSON.stringify(selector)})?.innerText ?? ''`)
const tool = (callId, category, target, status) => ({ callId, name: category === 'command' ? 'Bash' : 'Read', category, target, status })

// Posição vertical de cada trecho na tela, de cima para baixo.
const inOrder = (texts) =>
  evaluate(`(() => {
    const top = (text) => {
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
      while (walker.nextNode()) {
        if (!walker.currentNode.data.includes(text)) continue
        const box = walker.currentNode.parentElement.getBoundingClientRect()
        if (box.height > 0 && walker.currentNode.parentElement.closest('.overflow-y-auto')) return box.top
      }
      return null
    }
    return ${JSON.stringify(texts)}.map(top)
  })()`)
const ascending = (tops) => tops.every((top, index) => top !== null && (index === 0 || top > tops[index - 1]))

async function scenario(projectId) {
  const room = await must('create_ephemeral_room', {
    draft: {
      kind: 'chat', title: 'Avatares', projectId, instructions: '', isTemporary: false, providerId: null, model: null,
      members: [{ projectId, agentId: 'ember', agentName: 'Ember' }],
    },
  })
  const append = (fromAgent, toAgent, text) => must('append_ephemeral_message', { roomId: room.id, fromAgent, toAgent, text })
  const act = (activity) => emit('ephemeral:activity', { roomId: room.id, agentId: 'lumen', agentName: 'Lumen', activity })
  await append('user', 'Lumen', 'Corrija os avatares')
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(room.id)})`)
  await emit('ephemeral:turn-agent', { roomId: room.id, agentId: 'lumen', agentName: 'Lumen', providerId: 'claude', model: 'sonnet', branch: false })
  await waitUntil(() => count(testId('ephemeral-agent-responding')), TIMEOUT_MS)
  await emit('ephemeral:turn-agent', { roomId: room.id, agentId: 'lumen', agentName: 'Lumen', providerId: 'antigravity', model: 'gemini-helium-medium', branch: false })
  await waitUntil(async () => (await textOf(testId('ephemeral-agent-responding'))).includes('gemini-helium-medium'), TIMEOUT_MS)
  const header = await textOf(testId('ephemeral-agent-responding'))
  check('o cabeçalho mostra o provedor do turno, não o da sala', header.includes('Antigravity · gemini-helium-medium') && !header.includes('Claude'), header)
  await emit('ephemeral:turn-agent', { roomId: room.id, agentId: 'lumen', agentName: 'Lumen', providerId: 'claude', model: 'sonnet', branch: false })
  const read = tool('a', 'read', 'Avatar.vue', 'ok')
  await act({ tools: [read, tool('b', 'command', 'npm test', 'running')] })
  await waitUntil(() => count(testId('ephemeral-agent-responding')), TIMEOUT_MS)

  await evaluate(`(() => { const s = ${STORE('ephemeral')}; const p = s.pendingByRoom[${JSON.stringify(room.id)}]; p.startedAt = Date.now() - 1200000 })()`)
  await sleep(1500)
  check('comando recente num turno longo não aparece como travado', (await count(testId('ephemeral-agent-stalled'))) === 0)
  await evaluate(`(() => { const s = ${STORE('ephemeral')}; const p = s.pendingByRoom[${JSON.stringify(room.id)}]; p.activityAt = Date.now() - 660000 })()`)
  check('comando parado há 11 minutos aparece como travado', await waitUntil(() => count(testId('ephemeral-agent-stalled')), TIMEOUT_MS))
  await screenshot('01-antes-da-mensagem')

  const recap = await append('lumen', 'user', RECAP)
  await emit('ephemeral:assistant-message', { roomId: room.id, assistantMessage: { ...recap, activity: JSON.stringify({ tools: [read] }) } })
  await act({ tools: [tool('b', 'command', 'npm test', 'running')] })
  const question = await append('user', 'Lumen', QUESTION)
  await emit('ephemeral:user-message', { roomId: room.id, userMessage: question })
  await waitUntil(() => count(testId('ephemeral-message-waiting')), TIMEOUT_MS)
  const waiting = [RECAP, QUESTION, 'Mensagem entregue']
  check('ordem: resumo, mensagem e novo estado', ascending(await inOrder(waiting)), await inOrder(waiting))
  const live = await textOf(testId('ephemeral-agent-responding'))
  check('o novo estado não repete o que está no resumo', live.includes('npm test') && !live.includes('Avatar.vue'), live)
  check('há um único estado ao vivo', (await count(testId('ephemeral-agent-responding'))) === 1)
  check('o aviso de travado some depois da pergunta', (await count(testId('ephemeral-agent-stalled'))) === 0)
  await screenshot('02-mensagem-entregue')

  await act({ tools: [tool('b', 'command', 'npm test', 'ok'), tool('c', 'command', 'npm run e2e', 'running')], userReply: REPLY })
  await waitUntil(() => count(testId('ephemeral-user-reply')), TIMEOUT_MS)
  check('a resposta curta aparece em destaque', (await textOf(testId('ephemeral-user-reply'))).includes(REPLY))
  check('o aviso de leitura some com a resposta', (await count(testId('ephemeral-message-waiting'))) === 0)
  check('ordem: resumo, mensagem e resposta', ascending(await inOrder([RECAP, QUESTION, REPLY])))
  await screenshot('03-resposta-em-destaque')

  const final = await append('lumen', 'user', FINAL)
  const activity = JSON.stringify({ tools: [tool('b', 'command', 'npm test', 'ok')], userReply: REPLY })
  await emit('ephemeral:assistant-message', { roomId: room.id, assistantMessage: { ...final, activity } })
  await emit('ephemeral:turn-finished', { roomId: room.id, error: null, interrupted: null })
  await waitUntil(async () => (await count(testId('ephemeral-agent-responding'))) === 0, TIMEOUT_MS)
  check('fim do turno: a resposta curta continua acima do resultado', ascending(await inOrder([RECAP, QUESTION, REPLY, FINAL])))
  await screenshot('04-turno-concluido')
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1280, 860)
  const project = await selectBaseProject(evaluate, { composer: false })
  await dismissCornerOverlays(evaluate)
  await scenario(project.id)
} catch (error) {
  check('roteiro sem exceção', false, String(error?.stack ?? error))
  await screenshot('99-erro').catch(() => {})
} finally {
  exitCode = run.report()
  cdp.close()
}
process.exit(exitCode)
