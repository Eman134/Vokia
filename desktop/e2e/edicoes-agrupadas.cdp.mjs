// E2E das edições do mesmo arquivo numa linha só e do diff no hover. Uso (via edicoes-agrupadas-rodar.sh).
// App Tauri real e banco novo; a mensagem é injetada com a atividade no formato que o backend grava.
// Que o backend numera as linhas a partir do resultado do Edit está em activity_tests.rs.
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 15000
const SETTLE_MS = 400
const testId = (id) => `[data-testid=${id}]`
const ROWS = `${testId('activity-run')} ${testId('activity-row')}`
const PREVIEW = testId('activity-preview')

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-edicoes-agrupadas.md',
  title: 'Edições do mesmo arquivo agrupadas e diff no hover',
  scriptName: 'edicoes-agrupadas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/edicoes-agrupadas-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}

const line = (kind, text, oldLine = null, newLine = null) => ({ kind, text, oldLine, newLine })
const patch = (at) => [
  line('hunk', `@@ -${at},2 +${at},2 @@`),
  line('ctx', 'fn abrir() {', at, at),
  line('del', `    let antigo_${at} = db_state.require();`, at + 1),
  line('add', `    let novo_${at} = app.state::<DbState>().inner().require();`, null, at + 1),
]
const edit = (callId, target, added, removed, change) => ({ callId, name: 'Edit', category: 'edit', target, status: 'ok', added, removed, change })

const TOOLS = [
  edit('a', 'src/commands/turn.rs', 5, 2, { added: '', lines: patch(60) }),
  edit('b', 'src/commands/turn.rs', 23, 3, { added: '', lines: patch(264), hiddenLines: 12 }),
  edit('c', 'src/commands/turn.rs', 1, 8, { added: '', lines: patch(330) }),
  { callId: 'd', name: 'Bash', category: 'command', target: 'npm test', status: 'ok' },
  edit('e', 'src/features/useDecisions.ts', 1, 1, { added: 'const immediate = true', removed: 'const immediate = false' }),
]

const rowTexts = () => evaluate(`[...document.querySelectorAll('${ROWS}')].map((row) => row.innerText.replace(/\\s+/g, ' ').trim())`)
const rowOf = (file) => `[...document.querySelectorAll('${ROWS}')].find((row) => row.innerText.includes('${file}'))`
const preview = () =>
  evaluate(`(() => {
    const panel = document.querySelector('${PREVIEW}')
    if (!panel) return null
    const box = panel.getBoundingClientRect()
    const background = (sign) => {
      const cell = [...panel.querySelectorAll('span')].find((span) => span.textContent === sign)
      return cell ? getComputedStyle(cell.parentElement).backgroundColor : null
    }
    return { text: panel.innerText, width: box.width, add: background('+'), del: background('−') }
  })()`)

async function move(x, y) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y })
  await sleep(SETTLE_MS)
}

async function hover(file, block = 'center') {
  await move(5, 5)
  const point = await evaluate(`(() => { const row = ${rowOf(file)}; row.scrollIntoView({ block: '${block}' }); const box = row.getBoundingClientRect(); return { x: box.left + 60, y: box.top + box.height / 2 } })()`)
  await move(point.x, point.y)
  return preview()
}

const placement = () =>
  evaluate(`(() => {
    const panel = document.querySelector('${PREVIEW}')
    if (!panel) return null
    const row = panel.closest('${testId('activity-row')}')
    let area = row.parentElement
    while (area && !['auto', 'scroll'].includes(getComputedStyle(area).overflowY)) area = area.parentElement
    const box = panel.getBoundingClientRect()
    return { top: box.top, bottom: box.bottom, rowTop: row.getBoundingClientRect().top, areaTop: area.getBoundingClientRect().top }
  })()`)

async function scenario(projectId) {
  const room = await must('create_ephemeral_room', {
    draft: { kind: 'chat', title: 'Edições', projectId, members: [], instructions: '', isTemporary: false, providerId: 'claude', model: 'sonnet' },
  })
  await must('append_ephemeral_message', { roomId: room.id, fromAgent: 'user', toAgent: 'Claude', text: `Ajuste o turno.${'\n\ncontexto'.repeat(20)}` })
  await evaluate(`${STORE('ephemeral')}.loadRooms()`)
  await evaluate(`${STORE('navigation')}.openRoom('${room.id}')`)
  if (!(await waitUntil(() => evaluate(`document.body.innerText.includes('Ajuste o turno.')`), TIMEOUT_MS))) throw new Error('a thread não abriu')
  await sleep(SETTLE_MS)
  await must('plugin:event|emit', {
    event: 'ephemeral:assistant-message',
    payload: {
      roomId: room.id,
      assistantMessage: { id: 9001, roomId: room.id, fromAgent: 'claude', toAgent: 'user', text: 'Pronto.', activity: JSON.stringify({ tools: TOOLS }), usage: null, createdAt: Date.now() },
    },
  })
  const toggle = `document.querySelector('${testId('activity-toggle')}')`
  if (!(await waitUntil(() => evaluate(`Boolean(${toggle})`), TIMEOUT_MS))) {
    const stored = await evaluate(`JSON.stringify(${STORE('ephemeral')}.messagesByRoom['${room.id}'])`)
    throw new Error(`a atividade não apareceu; mensagens na store: ${stored}`)
  }
  const sentence = await evaluate(`document.querySelector('${testId('activity-sentence')}').innerText`)
  check('o resumo conta os arquivos editados, não as chamadas', sentence.includes('ditou 2 arquivos'), sentence)
  await clickElement(toggle)
  await sleep(SETTLE_MS)

  const rows = await rowTexts()
  check('as três edições do mesmo arquivo viram uma linha com a soma', rows.length === 3 && rows[0].includes('turn.rs +29 −13 3x'), rows)
  await screenshot('01-agrupado')

  const patched = await hover('turn.rs')
  check('o hover mostra o caminho, a soma e os três trechos numerados', ['src/commands/turn.rs', '+29', 'novo_60', 'novo_264', 'novo_330', '265'].every((text) => patched?.text.includes(text)), patched)
  check('linhas novas e removidas têm fundo diferente, como no Diff & review', patched?.add && patched?.del && patched.add !== patched.del, patched)
  check('trecho cortado avisa quantas linhas ficaram de fora', patched?.text.includes('mais 12 linhas'), patched?.text)
  await screenshot('02-hover-diff')

  const inside = await evaluate(`(() => { const box = document.querySelector('${PREVIEW}').getBoundingClientRect(); return { x: box.left + box.width / 2, y: box.top + box.height / 2 } })()`)
  await move(inside.x, inside.y)
  check('o mouse chega ao painel sem ele fechar, para rolar o diff', (await preview()) !== null)

  const plain = await hover('useDecisions.ts')
  check('sem diff numerado, o hover mostra o trecho antigo e o novo', plain?.text.includes('const immediate = false') && plain.text.includes('const immediate = true') && plain.add !== plain.del, plain)
  await screenshot('03-hover-sem-numeros')

  await hover('turn.rs', 'end')
  const edge = await placement()
  check('perto do fim da conversa o painel abre para cima, inteiro na área de mensagens', edge !== null && edge.bottom <= edge.rowTop + 1 && edge.top >= edge.areaTop, edge)
  await screenshot('05-hover-para-cima')

  await evaluate(`document.documentElement.dataset.theme = 'light'`)
  await hover('turn.rs')
  await screenshot('04-hover-claro')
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
