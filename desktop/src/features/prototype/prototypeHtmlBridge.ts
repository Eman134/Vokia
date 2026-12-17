import { bridgeScript, type BridgeMode } from './prototypeBridgeScript'
import type { PrototypeFont, PrototypeTokens } from './prototypeTypes'

export interface HtmlElementSelection {
  frameId: string
  selector: string
  path: string
  tag: string
  text: string
  outerHtml: string
  rect: { left: number; top: number; width: number; height: number }
  pointer: { x: number; y: number }
}

const FONT_STACKS: Record<PrototypeFont, string> = {
  system: '-apple-system, BlinkMacSystemFont, "Segoe UI", Inter, sans-serif',
  serif: 'Georgia, "Times New Roman", serif',
  mono: 'ui-monospace, SFMono-Regular, Consolas, monospace',
  rounded: 'ui-rounded, Nunito, "Segoe UI", sans-serif',
}

const ASSET_PREFIX = 'asset:'
const HEAD_OPEN_RE = /<head\b[^>]*>/i
const HEAD_CLOSE_RE = /<\/head>/i
const SCRIPT_RE = /<script\b[^>]*>([\s\S]*?)<\/script>/gi

export function tokenCssBlock(tokens: PrototypeTokens): string {
  const dark = tokens.theme === 'dark'
  return `:root {
  color-scheme: ${dark ? 'dark' : 'light'};
  --p-radius: ${tokens.radius}px;
  --p-gap: ${tokens.gap}px;
  --p-font: ${FONT_STACKS[tokens.font] ?? FONT_STACKS.system};
  --p-bg: ${dark ? '#18181b' : '#ffffff'};
  --p-surface: ${dark ? '#232328' : '#f8f7f4'};
  --p-ink: ${dark ? '#f4f4f5' : '#18181b'};
  --p-muted: ${dark ? '#a1a1aa' : '#64646f'};
  --p-line: ${dark ? '#32323a' : '#e4e2dc'};
  --p-accent: ${dark ? '#f58a5b' : '#c94a1d'};
}`
}

export function inlineAssets(html: string, assets: Record<string, string>): string {
  return Object.entries(assets).reduce((acc, [name, data]) => acc.split(`${ASSET_PREFIX}${name}`).join(data), html)
}

// Scripts do agente só rodam num carregamento novo: se mudaram, o frame recarrega em vez de aplicar o diff no DOM.
export function scriptsOf(html: string): string {
  return Array.from(html.matchAll(SCRIPT_RE), (match) => match[1]).join('\n')
}

export function buildPrototypeSrcdoc(frameId: string, rawHtml: string, tokens: PrototypeTokens, mode: BridgeMode = 'canvas'): string {
  const bridgeStyle = `<style id="__vokia_proto_tokens__" data-vokia-bridge>${tokenCssBlock(tokens)}</style>
<style id="__vokia_proto_inspector_css__" data-vokia-bridge>
  .__vokia_selected__ { outline: 2px solid #c94a1d !important; outline-offset: 2px !important; }
  .__vokia_panning__, .__vokia_panning__ * { cursor: grab !important; user-select: none !important; }
</style>`
  const script = bridgeScript(frameId, mode).replace('<script>', '<script data-vokia-bridge>')
  const trimmed = rawHtml.trim()
  // A ponte entra antes de qualquer script do frame para já capturar erros da carga.
  // Os tokens ficam no fim do head para valer sobre o CSS do frame.
  if (HEAD_OPEN_RE.test(trimmed)) {
    const withScript = trimmed.replace(HEAD_OPEN_RE, (head) => `${head}${script}`)
    return HEAD_CLOSE_RE.test(withScript) ? withScript.replace(HEAD_CLOSE_RE, `${bridgeStyle}\n</head>`) : withScript.replace(script, `${script}${bridgeStyle}`)
  }
  return `<!DOCTYPE html><html><head><meta charset="UTF-8" />${bridgeStyle}${script}</head><body>${trimmed}</body></html>`
}
