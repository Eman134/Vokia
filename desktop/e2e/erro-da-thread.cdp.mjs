// E2E do erro da thread: aparece, volta depois de recarregar e some ao ser dispensado. Uso (via erro-da-thread-rodar.sh).
// App Tauri real e banco novo. Que o turno com falha grava o erro está em ephemeral_turn_tests.rs.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const SETTLE_MS = 1000
const FAILURE = 'A sessão da CLI claude foi encerrada.\no processo encerrou antes de enviar o resultado (código -1)'
const testId = (id) => `[data-testid=${id}]`
const BANNER = testId('ephemeral-turn-error')

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-erro-da-thread.md',
  title: 'Erro da thread: persistência e dispensa',
  scriptName: 'erro-da-thread.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/erro-da-thread-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const count = (selector) => evaluate(`document.querySelectorAll(${JSON.stringify(selector)}).length`)
const textOf = (selector) => evaluate(`document.querySelector(${JSON.stringify(selector)})?.innerText ?? ''`)

async function openRoom(roomId) {
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(roomId)})`)
}

async function reopen(roomId) {
  await evaluate('location.reload()')
  await sleep(SETTLE_MS)
  await cdp.waitForAppMount()
  await dismissCornerOverlays(evaluate)
  await openRoom(roomId)
}

async function scenario(projectId) {
  const room = await must('create_ephemeral_room', {
    draft: {
      kind: 'chat', title: 'Erro', projectId, instructions: '', isTemporary: false, providerId: null, model: null,
      members: [{ projectId, agentId: 'ember', agentName: 'Ember' }],
    },
  })
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'user', toAgent: 'Ember', text: 'Revise o diff' })
  await must('set_ephemeral_room_error', { roomId: room.id, message: FAILURE })

  await reopen(room.id)
  check('o erro gravado aparece depois de recarregar', await waitUntil(async () => (await count(BANNER)) > 0, TIMEOUT_MS))
  check('o aviso mostra a mensagem inteira', (await textOf(BANNER)).includes('código -1'), await textOf(BANNER))
  await screenshot('01-erro-recarregado')

  await cdp.clickElement(`document.querySelector('${testId('ephemeral-dismiss-error')}')`)
  check('dispensar tira o aviso', await waitUntil(async () => (await count(BANNER)) === 0, TIMEOUT_MS))
  check('dispensar apaga o erro do banco', (await must('list_ephemeral_room_errors')).length === 0)
  await screenshot('02-dispensado')

  await reopen(room.id)
  await sleep(SETTLE_MS)
  check('o erro dispensado não volta depois de recarregar', (await count(BANNER)) === 0)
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
