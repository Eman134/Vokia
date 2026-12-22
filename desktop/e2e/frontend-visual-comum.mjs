// Apoio dos E2E visuais por CDP (frontend-planos-artefatos e fluxo-orquestracao-visual): checks, capturas, viewport e relatório.
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { createCdp, sleep } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const MIN_SCROLLER_HEIGHT_PX = 200
const DETAIL_LIMIT = 300

export function createVisualRun({ outDir, resultPath, title, scriptName, runCommand }) {
  mkdirSync(outDir, { recursive: true })
  const cdp = createCdp({ port: process.env.CDP_PORT, appUrlPrefix: process.env.APP_URL })
  const { evaluate, send } = cdp
  const rows = []

  function record(status, name, detail) {
    rows.push({ status, name, detail })
    appendFileSync(`${outDir}/checks.jsonl`, `${JSON.stringify({ status, name, detail })}\n`)
    const suffix = status === 'PASSOU' ? '' : ` :: ${JSON.stringify(detail)}`
    console.log(`${status.padEnd(14)} ${name}${suffix}`)
  }
  const check = (name, passed, detail = '') => record(passed ? 'PASSOU' : 'FALHOU', name, detail)
  const unverified = (name, reason) => record('NÃO VERIFICADO', name, reason)
  const info = (name, value) => console.log(`INFO           ${name} :: ${JSON.stringify(value)}`)

  const navigate = (page) => evaluate(`${STORE('navigation')}.goTo(${JSON.stringify(page)})`)
  const openConversation = () => evaluate(`${STORE('navigation')}.openConversation()`)
  const viewport = (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
  const pageText = () => evaluate(`document.body.innerText.replace(/\\s+/g, ' ')`)
  const buttonByLabel = (label) =>
    `[...document.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') || b.title || b.textContent).trim() === ${JSON.stringify(label)})`

  async function screenshot(name) {
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(`${outDir}/${name}.png`, Buffer.from(data, 'base64'))
  }

  const horizontalOverflow = () => evaluate(`({ viewport: innerWidth, document: document.documentElement.scrollWidth, body: document.body.scrollWidth })`)
  const hasHorizontalScroll = (o) => o.document > o.viewport || o.body > o.viewport
  // Rolagem vertical: da janela ou de qualquer contêiner de página (a Vokia rola dentro da página, não no documento).
  const verticalScrollers = () =>
    evaluate(`(() => {
      const found = []
      if (document.documentElement.scrollHeight > innerHeight + 1) found.push('documento')
      for (const el of document.querySelectorAll('section, main, div')) {
        const overflowY = getComputedStyle(el).overflowY
        if ((overflowY === 'auto' || overflowY === 'scroll') && el.clientHeight >= ${MIN_SCROLLER_HEIGHT_PX} && el.scrollHeight > el.clientHeight + 1) {
          found.push(el.tagName.toLowerCase() + '.' + String(el.className).split(' ').slice(0, 3).join('.'))
        }
      }
      return found
    })()`)

  function report(extraLines = []) {
    const failed = rows.filter((row) => row.status === 'FALHOU')
    const lines = [
      `# Resultado · ${title}`,
      '',
      `**Veredito do script:** ${failed.length === 0 ? 'PASSOU' : 'FALHOU'} · ${rows.filter((row) => row.status === 'PASSOU').length} de ${rows.length} cenários PASSOU.`,
      '',
      `Gerado por \`desktop/e2e/${scriptName}\`. Repetível: \`${runCommand}\` (app Tauri real, identificador isolado, banco novo, CDP).`,
      '',
      '| Cenário | Resultado | Motivo |',
      '|---|---|---|',
    ]
    for (const row of rows) {
      const detail = row.status === 'PASSOU' ? '' : JSON.stringify(row.detail).slice(0, DETAIL_LIMIT).replaceAll('|', '/')
      lines.push(`| ${row.name.replaceAll('|', '/')} | ${row.status} | ${detail ? `\`${detail}\`` : ''} |`)
    }
    writeFileSync(resultPath, `${[...lines, '', ...extraLines].join('\n')}\n`)
    console.log(`${failed.length === 0 ? 'PASSOU' : 'FALHOU'}: ${rows.length - failed.length}/${rows.length}`)
    return failed.length === 0 ? 0 : 1
  }

  return {
    cdp,
    check,
    unverified,
    info,
    navigate,
    openConversation,
    viewport,
    pageText,
    buttonByLabel,
    screenshot,
    horizontalOverflow,
    hasHorizontalScroll,
    verticalScrollers,
    report,
    sleep,
  }
}
