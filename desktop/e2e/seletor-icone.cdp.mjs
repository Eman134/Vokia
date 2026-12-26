// E2E do seletor de ícone. Uso (via seletor-icone-rodar.sh): node e2e/seletor-icone.cdp.mjs
// O seletor abre por cima do cartão do Novo projeto: nada o recorta, mesmo em janela baixa.
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const SETTLE_MS = 500
const LOAD_TIMEOUT_MS = 20000
const BY_TESTID = (id) => `document.querySelector('[data-testid="${id}"]')`
const POPOVER = BY_TESTID('project-avatar-popover')
const PAGE_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation')`
// O último botão do seletor só recebe o clique se nada o cobrir nem o recortar.
const PLACEMENT = `(() => {
  const popover = ${POPOVER}
  const box = popover.getBoundingClientRect()
  const last = ${BY_TESTID('project-avatar-upload-btn')}
  last.scrollIntoView({ block: 'nearest' })
  const target = last.getBoundingClientRect()
  const hit = document.elementFromPoint(target.left + target.width / 2, target.top + target.height / 2)
  const inside = box.top >= 0 && box.left >= 0 && box.bottom <= innerHeight && box.right <= innerWidth
  return { inside, reachable: last.contains(hit), box: { top: box.top, bottom: box.bottom, height: innerHeight } }
})()`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-seletor-icone.md',
  title: 'Seletor de ícone do projeto',
  scriptName: 'seletor-icone.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/seletor-icone-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const until = (js) => waitUntil(() => evaluate(js), LOAD_TIMEOUT_MS)

async function openPicker() {
  await clickElement(BY_TESTID('project-avatar-trigger'))
  await sleep(SETTLE_MS)
}

async function pressEscape() {
  for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function checkPicker(width, height) {
  await viewport(width, height)
  await openPicker()
  const placement = await evaluate(PLACEMENT)
  check(`${width}x${height}: o seletor cabe inteiro na janela, sem recorte`, placement.inside && placement.reachable, placement)
  await screenshot(`seletor-icone-${height}`)
  const icon = `${POPOVER}.querySelectorAll('.grid.overflow-y-auto button')[3]`
  await clickElement(icon)
  await sleep(SETTLE_MS)
  check(`${width}x${height}: escolher um ícone não fecha o seletor`, await evaluate(`Boolean(${POPOVER})`))
  await pressEscape()
  check(`${width}x${height}: Esc fecha só o seletor`, !(await evaluate(`Boolean(${POPOVER})`)) && (await evaluate(`${PAGE_JS}.page`)) === 'novo-projeto')
}

await cdp.connect()
await cdp.waitForAppMount()
await until(`!document.body.innerText.includes('Iniciando o Vokia')`)
await evaluate(`${PAGE_JS}.goTo('novo-projeto')`)
await until(`Boolean(${BY_TESTID('project-avatar-trigger')})`)
await checkPicker(1440, 900)
await checkPicker(800, 560)

cdp.close()
process.exit(run.report())
