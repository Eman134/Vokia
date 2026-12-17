import { invoke } from '@tauri-apps/api/core'
import { onEvent } from '../team/eventRegistry'
import type { VokiaPrototypeInspectRequested } from '../team/eventTypes/changeTypes'
import { requestFrame } from './frameChannel'
import { buildPrototypeSrcdoc, inlineAssets } from './prototypeHtmlBridge'
import { DEFAULT_TOKENS, type PrototypeTokens } from './prototypeTypes'
import { usePrototypeLive } from './usePrototypeLive'

const SUBMIT_COMMAND = 'prototype_submit_inspection'
const LOAD_TIMEOUT_MS = 8000
// Tempo para fontes, layout e scripts do frame assentarem antes de medir.
const SETTLE_MS = 700
const INSPECT_TIMEOUT_MS = 9000
const OFFSCREEN_STYLE = 'position:fixed;left:-20000px;top:0;border:0;visibility:hidden;pointer-events:none;'

function loaded(iframe: HTMLIFrameElement): Promise<boolean> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), LOAD_TIMEOUT_MS)
    iframe.addEventListener('load', () => {
      clearTimeout(timer)
      resolve(true)
    }, { once: true })
  })
}

const delay = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

// O backend pede, a janela mede: um iframe fora da vista roda o frame com a ponte em modo "inspect".
async function runInspection(event: VokiaPrototypeInspectRequested): Promise<void> {
  const tokens: PrototypeTokens = { ...DEFAULT_TOKENS, ...(event.tokens as Partial<PrototypeTokens>) }
  const iframe = document.createElement('iframe')
  iframe.setAttribute('sandbox', 'allow-scripts allow-forms')
  iframe.style.cssText = `${OFFSCREEN_STYLE}width:${event.width}px;height:${event.height}px;`
  iframe.srcdoc = buildPrototypeSrcdoc(event.frameId, inlineAssets(event.html, event.assets ?? {}), tokens, 'inspect')
  document.body.appendChild(iframe)
  try {
    const ready = await loaded(iframe)
    await delay(SETTLE_MS)
    const report = ready ? await requestFrame(iframe, 'inspect', { screenshot: event.screenshot }, INSPECT_TIMEOUT_MS) : null
    await invoke(SUBMIT_COMMAND, { requestId: event.requestId, report: report ?? { errors: [], unavailable: true } })
  } finally {
    iframe.remove()
  }
}

export function registerPrototypeEvents(): void {
  onEvent('prototype-changed', (event) => usePrototypeLive().onChanged(event))
  onEvent('prototype-inspect-requested', (event) => void runInspection(event))
}
