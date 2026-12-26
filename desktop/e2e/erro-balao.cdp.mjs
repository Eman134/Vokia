// ERR-1 no navegador do app: erro de pedido vira balão na Actionbar com o resumo da mensagem real, em 1440 e 375 px.
// Uso via erro-balao-rodar.sh: node e2e/erro-balao.cdp.mjs <pre|run|post|report|restore> <fase>
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-erro-balao'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAIL_TRIGGER = 'quebra'
const FAIL_TEXT = 'FALHA_BALAO_E2E'
const MESSAGE = `${FAIL_TRIGGER} tudo`
const BALLOON = '[role="status"].w-80'
const BALLOON_TIMEOUT_MS = 30000
const SETTLE_MS = 400
const DESKTOP = { width: 1440, height: 900, mobile: false, scale: 1 }
const PHONE = { width: 375, height: 812, mobile: true, scale: 2 }

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eerrobalao',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-erro-balao.md',
  title: 'ERR-1: balão de erro na Actionbar (1440 e 375 px)',
  scriptName: 'erro-balao.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/erro-balao-rodar.sh',
})
const { check } = kit

const balloonText = (evaluate) => evaluate(`document.querySelector('${BALLOON}')?.innerText ?? null`)
const balloonCount = (evaluate) => evaluate(`document.querySelectorAll('${BALLOON}').length`)

async function setViewport(send, { width, height, mobile, scale }) {
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: scale, mobile })
  await sleep(SETTLE_MS * 2)
}

async function screenshot(send, name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}

// Pedido que a CLI falsa faz sair com erro: a falha chega ao feed como erro de pedido.
async function failingRequest(cdp, composer) {
  const { evaluate } = cdp
  await evaluate("document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))")
  await sleep(SETTLE_MS)
  await composer.focus()
  await composer.clear()
  await composer.type(MESSAGE)
  await composer.press('Enter')
  return waitUntil(async () => ((await balloonCount(evaluate)) > 0 ? true : null), BALLOON_TIMEOUT_MS)
}

// Medição em px por getBoundingClientRect: os valores vão para o log (MEDICAO) e os critérios viram checks.
async function medir(cdp, label, width) {
  const m = await cdp.evaluate(`(() => {
    const box = (el) => { const r = el?.getBoundingClientRect(); return r ? { left: Math.round(r.left), right: Math.round(r.right), width: Math.round(r.width) } : null }
    const decisoes = document.querySelector('button[aria-label*="Decis"]')
    return {
      viewport: window.innerWidth,
      decisoes: box(decisoes),
      decisoesTexto: decisoes?.innerText.trim() ?? null,
      campo: box(document.querySelector('form input[role=combobox]')),
      anexar: box(document.querySelector('button[aria-label="Anexar arquivo"]')),
      balao: box(document.querySelector('${BALLOON}')),
      pilula: box(document.querySelector('form')),
    }
  })()`)
  console.log('MEDICAO', label, JSON.stringify(m))
  check(`${label} Decisões inteiro na tela`, m.decisoes !== null && m.decisoes.left >= 0 && m.decisoes.right <= width, m.decisoes)
  check(`${label} balão entre 16 e ${width - 16} px`, m.balao !== null && m.balao.left >= 16 && m.balao.right <= width - 16, m.balao)
  check(`${label} Decisões dentro da pílula`, m.decisoes !== null && m.pilula !== null && m.decisoes.left >= m.pilula.left && m.decisoes.right <= m.pilula.right, { decisoes: m.decisoes, pilula: m.pilula })
  check(`${label} Anexar visível`, m.anexar !== null && m.anexar.left >= 0 && m.anexar.right <= width && m.anexar.width > 0, m.anexar)
  check(`${label} campo de texto medido (sem critério)`, true, m.campo)
  return m
}

// Filhos diretos da pílula (motion.form da Actionbar), com a caixa de cada um em px; a Actionbar é o pai da pílula.
async function listarFilhos(cdp, label, width) {
  await cdp.evaluate("document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))")
  await sleep(SETTLE_MS * 2)
  const data = await cdp.evaluate(`(() => {
    const pill = document.querySelector('form')
    const bar = pill?.parentElement
    const rect = (el) => { const r = el.getBoundingClientRect(); return { left: Math.round(r.left), right: Math.round(r.right), width: Math.round(r.width) } }
    const filhos = [...(pill?.children ?? [])].map((el) => ({
      tag: el.tagName.toLowerCase(),
      id: el.getAttribute('data-testid') ?? el.getAttribute('aria-label') ?? null,
      classe: (el.className?.baseVal ?? el.className ?? '').toString().slice(0, 60),
      ...rect(el),
      visivel: getComputedStyle(el).display !== 'none',
    }))
    return { viewport: window.innerWidth, actionbar: bar ? { tag: bar.tagName.toLowerCase(), classe: bar.className.toString().slice(0, 60), ...rect(bar) } : null, pilula: pill ? { ...rect(pill) } : null, filhos }
  })()`)
  const somaFilhos = data.filhos.reduce((total, filho) => total + filho.width, 0)
  console.log('FILHOS', label, JSON.stringify({ ...data, somaFilhos }))
  return data
}

async function run(cdp) {
  const { evaluate, send } = cdp
  const composer = createComposer(cdp)
  await selectBaseProject(evaluate)
  await composer.installRequestLog()

  if (process.env.SO_FILHOS === '1') {
    await setViewport(send, DESKTOP)
    await listarFilhos(cdp, '1440', DESKTOP.width)
    await setViewport(send, PHONE)
    await listarFilhos(cdp, '375', PHONE.width)
    await setViewport(send, DESKTOP)
    return
  }

  await setViewport(send, DESKTOP)
  const appeared = await failingRequest(cdp, composer)
  check('1440 o erro de pedido aparece como balão na Actionbar', appeared !== null)
  const text = await balloonText(evaluate)
  check('1440 o balão traz o resumo da mensagem real', text !== null && text.includes(FAIL_TEXT), text)
  await medir(cdp, '1440', DESKTOP.width)
  await screenshot(send, 'balao-1440.png')
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 })
  check('1440 Esc dispensa o balão', (await waitUntil(async () => ((await balloonCount(evaluate)) === 0 ? true : null), 5000)) !== null)

  await setViewport(send, PHONE)
  const first375 = await failingRequest(cdp, composer)
  check('375 primeiro erro aparece como balão', first375 !== null)
  const phoneText = await balloonText(evaluate)
  check('375 o primeiro balão traz o resumo real e não "Algo falhou"', phoneText !== null && phoneText.includes(FAIL_TEXT) && !phoneText.includes('Algo falhou'), phoneText)
  await medir(cdp, '375 (primeiro balão)', PHONE.width)
  await screenshot(send, 'balao-375-primeiro.png')
  await evaluate(`[...document.querySelectorAll('${BALLOON} button')].find((item) => item.textContent.trim() === 'Dispensar')?.click()`)
  check('375 Dispensar fecha o primeiro balão', (await waitUntil(async () => ((await balloonCount(evaluate)) === 0 ? true : null), 5000)) !== null)

  const second375 = await failingRequest(cdp, composer)
  check('375 segundo erro (depois de dispensar) aparece como balão', second375 !== null)
  const secondText = await balloonText(evaluate)
  check('375 o segundo balão traz o resumo real', secondText !== null && secondText.includes(FAIL_TEXT), secondText)
  await medir(cdp, '375 (segundo balão)', PHONE.width)
  await screenshot(send, 'balao-375-segundo.png')
  await evaluate(`[...document.querySelectorAll('${BALLOON} button')].find((item) => item.textContent.trim() === 'Dispensar')?.click()`)
  await setViewport(send, DESKTOP)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    kit.resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify({ fail: { match: FAIL_TRIGGER, text: FAIL_TEXT } }))
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
