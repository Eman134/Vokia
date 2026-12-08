// Apoio dos E2E de permissão: pedido ao agente pela barra, decisão pelo cartão real e leitura da decisão que a CLI falsa registrou.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { sleep, waitUntil } from './cdp-comum.mjs'

export const CARD = '[role="alertdialog"]'
export const CARD_TIMEOUT_MS = 30000
export const NO_CARD_WAIT_MS = 8000
const SETTLE_MS = 400

export const cardCount = (evaluate) => evaluate(`document.querySelectorAll('${CARD}').length`)

export const sessionEntries = (outDir) => {
  const path = join(outDir, 'fake', 'fake-sessions.jsonl')
  return existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)) : []
}

// A última decisão registrada para este comando: a CLI falsa grava uma linha por resposta de permissão.
export const decisionFor = (outDir, command) =>
  sessionEntries(outDir).filter((entry) => entry.ev === 'permission' && entry.command === command).at(-1) ?? null

// A barra recolhe depois de cada decisão (o mouse fica sobre o cartão): o pointerenter do form a expande, como selectBaseProject faz.
export async function sendRequest(cdp, composer, command) {
  await cdp.evaluate("document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))")
  await sleep(SETTLE_MS)
  await composer.focus()
  await composer.clear()
  await composer.type(`rode ${command}`)
  await composer.press('Enter')
}

// Pede o comando e espera o cartão de permissão; devolve true se apareceu.
export async function ask(cdp, composer, command) {
  await sendRequest(cdp, composer, command)
  const card = await waitUntil(async () => ((await cardCount(cdp.evaluate)) > 0 ? true : null), CARD_TIMEOUT_MS)
  return card !== null
}

// Escreve o motivo no campo do cartão (insertText dispara o v-model) e clica no botão pedido; espera o cartão fechar.
export async function decide(cdp, { reason, button }) {
  const { evaluate, send, clickElement } = cdp
  if (reason !== undefined) {
    await clickElement(`document.querySelector('${CARD} input')`)
    await send('Input.insertText', { text: reason })
    await sleep(SETTLE_MS)
  }
  await clickElement(`[...document.querySelectorAll('${CARD} button')].find((item) => item.textContent.trim() === '${button}')`)
  await waitUntil(async () => ((await cardCount(evaluate)) === 0 ? true : null), CARD_TIMEOUT_MS)
}
