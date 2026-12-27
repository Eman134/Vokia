// E2E do protótipo importado numa build empacotada, a única em que o CSP do app vale (no `tauri dev` não há CSP).
// Uso (via prototipo-importado-rodar.sh). Com E2E_USER_ZIP, também importa esse zip e captura o canvas.
import { join } from 'node:path'
import { createInvoke, dismissCornerOverlays, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const TIMEOUT_MS = 20000
const RENDER_SETTLE_MS = 2000
const STATES = ['Livre', 'Pensando', 'Respondendo']

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-prototipo-importado.md',
  title: 'Protótipo exportado e importado na build empacotada',
  scriptName: 'prototipo-importado.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/prototipo-importado-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate } = cdp
const invoke = createInvoke(evaluate)

async function must(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command}: ${JSON.stringify(result.err)}`)
  return result.ok
}

// Os estados só existem se o script da tela rodar; ele avisa a janela do app quantos desenhou.
const SCREEN = `<!DOCTYPE html><html><head><meta charset="UTF-8"><style>.card{border:1px solid #888;margin:8px;padding:12px}</style></head><body><h1>Estados</h1><main id="list"></main><script>
document.getElementById('list').innerHTML=${JSON.stringify(STATES)}.map(function(n){return '<div class="card">'+n+'</div>'}).join('');
setInterval(function(){parent.postMessage({e2eStates:document.querySelectorAll('.card').length},'*')},200);
</script></body></html>`

const sourceBody = JSON.stringify({
  schemaVersion: 2,
  frames: [{ id: 'frame-main', title: 'Catálogo', width: 640, height: 480, x: 0, y: 0, html: SCREEN }],
})

const screensOf = (document) => JSON.parse(document.body).frames.map(({ id, html }) => ({ id, html }))

async function exportAndImport(projectId) {
  const source = await must('create_artifact', { projectId, document: { kind: 'prototipo', title: 'Estados', body: sourceBody } })
  // Protótipo anterior ao frame de design: atualizar o corpo não o recria.
  await must('update_artifact', { projectId, id: source.id, patch: { body: sourceBody } })
  const zip = join(process.env.OUT_DIR, 'estados.zip')
  await must('prototype_export_zip', { projectId, id: source.id, path: zip })
  const imported = await must('prototype_import_zip', { projectId, path: zip })
  const screens = screensOf(imported)
  check('o importado tem exatamente as telas exportadas, sem tela a mais', JSON.stringify(screens) === JSON.stringify(screensOf({ body: sourceBody })), screens.map((screen) => screen.id))
  return imported
}

async function openCanvas(id) {
  await evaluate(`window.__e2eStates = 0; addEventListener('message', (event) => { if (event.data?.e2eStates) window.__e2eStates = event.data.e2eStates })`)
  await evaluate(`${STORE('navigation')}.goTo('canvas')`)
  await waitUntil(() => evaluate(`${STORE('artifacts')}.loadedProjectId !== null`), TIMEOUT_MS)
  await evaluate(`${STORE('artifacts')}.openDocument(${JSON.stringify(id)})`)
  await waitUntil(() => evaluate(`document.querySelectorAll('[data-testid="prototype-preview"]').length > 0`), TIMEOUT_MS)
  await evaluate(`(() => { const cards = [...document.querySelectorAll('[data-testid="prototype-preview"]')]; const last = cards[cards.length - 1]; (last?.closest('button, [role="button"], article, div[tabindex]') ?? last)?.click() })()`)
  const mounted = await waitUntil(() => evaluate(`Boolean(document.querySelector('[data-proto-frame] iframe'))`), TIMEOUT_MS)
  if (!mounted) throw new Error('canvas iframe não montou ao clicar no card do protótipo')
}

async function scenario(projectId) {
  const imported = await exportAndImport(projectId)
  await openCanvas(imported.id)
  const drawn = await waitUntil(() => evaluate(`window.__e2eStates || null`), TIMEOUT_MS)
  check('o script da tela roda no canvas e desenha os estados', drawn === STATES.length, drawn)
  await sleep(RENDER_SETTLE_MS)
  await screenshot('01-canvas')

  if (!process.env.E2E_USER_ZIP) return
  const real = await must('prototype_import_zip', { projectId, path: process.env.E2E_USER_ZIP })
  await evaluate(`${STORE('artifacts')}.openDocument(${JSON.stringify(real.id)})`)
  await sleep(RENDER_SETTLE_MS * 2)
  await screenshot('02-zip-do-usuario')
}

let exitCode = 1
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await viewport(1600, 1000)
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
