// E2E da thread interrompida. Uso (via thread-interrompida-rodar.sh): node e2e/thread-interrompida.cdp.mjs
// App Tauri real e banco novo; só os eventos do turno são injetados. A gravação no banco e a retomada estão em ephemeral_turn_tests.rs.
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const IMAGE = resolve('src-tauri/icons/128x128.png')
const PARTIAL_TEXT = 'Já localizei o modal da thread e vou conferir a barra de título.'
const testId = (id) => `document.querySelector('[data-testid=${id}]')`
const exists = (id) => evaluate(`Boolean(${testId(id)})`)

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-thread-interrompida.md',
  title: 'Thread interrompida e anexo salvo em Artefatos',
  scriptName: 'thread-interrompida.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/thread-interrompida-rodar.sh',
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
const openRoom = (id) => evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(id)})`)
const appears = (id) => waitUntil(() => exists(id), TIMEOUT_MS)
const theme = (name) => evaluate(`document.documentElement.dataset.theme = '${name}'`)

async function scenario(projectId) {
  const newRoom = (title) =>
    must('create_ephemeral_room', {
      draft: { kind: 'chat', title, projectId, members: [], instructions: '', isTemporary: true, providerId: 'claude', model: 'opus' },
    })
  const [room, other] = [await newRoom('Corrigir modal'), await newRoom('Outra conversa')]
  const [attachment] = await must('save_attachment_files', { projectId, paths: [IMAGE] })
  const path = attachment.path.replace(/\\/g, '/')
  const block = `Anexos do usuário:\n- ${attachment.name} (imagem, 10 KB): ${path}\nLeia um anexo com a ferramenta Read só quando ele for necessário.`
  for (const { id } of [room, other]) {
    const text = id === room.id ? `Corrija o modal\n\n${block}` : 'Oi'
    await must('append_ephemeral_message', { roomId: id, fromAgent: 'user', toAgent: 'Claude', text })
  }
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await openRoom(room.id)

  const loaded = await waitUntil(() => evaluate(`${testId('attachment-expand')}?.querySelector('img')?.naturalWidth > 0`), TIMEOUT_MS)
  check('a imagem do anexo aparece na mensagem', loaded)
  await clickElement(testId('attachment-save-artifact'))
  check('salvar mostra que o anexo está em Artefatos', await appears('attachment-saved-artifact'))
  const saved = (await must('list_artifacts', { projectId })).find((artifact) => artifact.title === attachment.name)
  check('o artefato aponta para uma cópia fora da pasta temporária', saved && !/[\\/]temp[\\/]/.test(saved.filePath) && existsSync(saved.filePath), saved)

  const activity = {
    tools: [
      { callId: 'a', name: 'Read', category: 'read', target: 'ThreadModal.vue', status: 'ok' },
      { callId: 'b', name: 'Bash', category: 'command', target: 'npm run typecheck', status: 'failed' },
    ],
  }
  await emit('ephemeral:assistant-message', {
    roomId: room.id,
    assistantMessage: { id: 9001, roomId: room.id, fromAgent: 'claude', toAgent: 'user', text: PARTIAL_TEXT, activity: JSON.stringify(activity), usage: null, createdAt: Date.now() },
  })
  await emit('ephemeral:turn-finished', {
    roomId: room.id,
    error: null,
    interrupted: { roomId: room.id, text: 'Corrija o modal', cwdOverride: null, executionMode: null, agentId: 'claude', agentName: 'Claude', providerId: 'claude', model: 'opus', startedAt: Date.now() },
  })
  check('o aviso de interrupção aparece', await appears('ephemeral-turn-interrupted'))
  const layout = await evaluate(`(() => {
    const notice = ${testId('ephemeral-turn-interrupted')}
    const label = notice.querySelector('p')
    const probe = document.createElement('i'); probe.style.color = 'var(--color-danger)'; document.body.append(probe)
    const danger = getComputedStyle(probe).color; probe.remove()
    return {
      text: label.innerText.trim(), icon: Boolean(label.querySelector('svg')), red: getComputedStyle(label).color === danger,
      below: ${testId('ephemeral-resume-turn')}.getBoundingClientRect().top >= label.getBoundingClientRect().bottom,
      partialAbove: document.body.innerText.includes(${JSON.stringify(PARTIAL_TEXT)}),
      tools: Boolean(${testId('activity-sentence')}),
    }
  })()`)
  check('aviso em vermelho, com ícone, e botões embaixo', layout.icon && layout.red && layout.below, layout)
  check('o texto e as ferramentas do agente continuam na conversa', layout.partialAbove && layout.tools, layout)
  await theme('dark')
  await screenshot('01-interrompida-escuro')
  await theme('light')
  await sleep(300)
  await screenshot('02-interrompida-claro')

  await openRoom(other.id)
  await waitUntil(() => evaluate(`document.body.innerText.includes('Oi')`), TIMEOUT_MS)
  check('o aviso não vaza para outra thread', !(await exists('ephemeral-turn-interrupted')))
  await openRoom(room.id)
  await appears('ephemeral-turn-interrupted')
  // A mensagem injetada não está no banco: some quando a lista recarrega e move o botão de lugar.
  await waitUntil(() => evaluate(`!document.body.innerText.includes(${JSON.stringify(PARTIAL_TEXT)})`), TIMEOUT_MS)
  await sleep(300)
  await clickElement(testId('ephemeral-discard-interrupted'))
  const gone = await waitUntil(async () => !(await exists('ephemeral-turn-interrupted')), TIMEOUT_MS)
  check('descartar tira só o aviso', gone)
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
