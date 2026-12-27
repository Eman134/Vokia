// E2E do menu / nas threads diretas. Uso (via comandos-do-provedor-rodar.sh): node e2e/comandos-do-provedor.cdp.mjs
// App e CLI do Claude reais. Os protocolos do Codex e do ACP estão em src-tauri/tests/mcp_provider_commands_tests.rs.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const LIST_TIMEOUT_MS = 25000
const TURN_TIMEOUT_MS = 60000
const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-comandos-do-provedor.md',
  title: 'Comandos do provedor no menu /',
  scriptName: 'comandos-do-provedor.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/comandos-do-provedor-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, send } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}
const FIELD = `[...document.querySelectorAll('textarea')].filter((field) => field.offsetParent).at(-1)`
const options = () => evaluate(`[...document.querySelectorAll('[role=listbox] [role=option]')].map((row) => row.innerText.trim().split(/\\s/)[0])`)
const theme = (name) => evaluate(`document.documentElement.dataset.theme = '${name}'`)

async function openRoom(id) {
  await evaluate(`${STORE('navigation')}.openRoom(${JSON.stringify(id)})`)
  await sleep(800)
}
async function type(text) {
  await evaluate(`(() => { const field = ${FIELD}; field.focus(); field.select(); document.execCommand('delete') })()`)
  await send('Input.insertText', { text })
  await sleep(300)
}
async function pressEnter() {
  const key = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...key, text: '\r' })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...key })
  await sleep(300)
}

async function scenario(projectId) {
  const newRoom = (title, members) =>
    must('create_ephemeral_room', {
      draft: { kind: 'chat', title, projectId, members, instructions: '', isTemporary: true, providerId: 'claude', model: 'haiku' },
    })
  const [direct, team] = [await newRoom('Direto com o Claude', []), await newRoom('Com agente', [{ agentId: 'argo', agentName: 'Argo' }])]
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)

  await openRoom(direct.id)
  await type('/')
  const listed = await waitUntil(async () => (await options()).includes('/context'), LIST_TIMEOUT_MS)
  const native = await options()
  check('/ lista os comandos do Claude', listed && native.includes('/compact') && native.length > 20, native)
  check('comando interno e comandos locais do Vokia ficam de fora', !native.some((name) => name.startsWith('/__') || name === '/pausar'), native)
  await theme('light')
  await screenshot('01-lista-claro')
  await theme('dark')
  await screenshot('02-lista-escuro')

  await type('/conte')
  check('digitar filtra a lista', (await options())[0] === '/context', await options())
  await pressEnter()
  const value = await evaluate(`${FIELD}.value`)
  check('Enter escolhe o comando sem enviar', value === '/context ', value)
  await pressEnter()
  const answer = async () => (await must('list_ephemeral_messages', { roomId: direct.id })).find((message) => message.fromAgent !== 'user')
  await waitUntil(async () => Boolean(await answer()), TURN_TIMEOUT_MS)
  const reply = await answer()
  check('o Claude executa /context de verdade', /context usage/i.test(reply?.text ?? ''), reply?.text?.slice(0, 300))
  await sleep(500)
  await screenshot('03-executado')

  await openRoom(team.id)
  await type('/')
  const local = await options()
  check('thread com agente mantém só os comandos do Vokia', local.includes('/pausar') && !local.includes('/context'), local)
  await screenshot('04-thread-com-agente')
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
