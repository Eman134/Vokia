import { bridgeScript, type BridgeMode } from './prototypeBridgeScript'
import type { ElementSource } from './prototypeElementSource'
import { DESIGN_FRAME_ID, type PrototypeDocument, type PrototypeFont, type PrototypeTokens } from './prototypeTypes'

export interface HtmlElementSelection {
  frameId: string
  selector: string
  path: string
  tag: string
  text: string
  outerHtml: string
  rect: { left: number; top: number; width: number; height: number }
  pointer: { x: number; y: number }
  source?: ElementSource
}

export interface AreaRect {
  left: number
  top: number
  width: number
  height: number
}

// `share` é quanto do elemento está dentro da área, de 0 a 1.
export type CoveredElement = HtmlElementSelection & { share: number }

// Trecho da área que caiu num frame, em coordenadas do que está visível nele. O bloco em volta, o que há dentro e, se
// não há nada, os mais próximos só localizam o ponto para o agente: nenhum deles fica selecionado.
export interface PrototypeAreaFrame {
  frameId: string
  rect: AreaRect
  scroll: { x: number; y: number }
  covered: CoveredElement[]
  container: HtmlElementSelection | null
  near: HtmlElementSelection[]
}

export interface PrototypeArea {
  stage: { x: number; y: number; width: number; height: number }
  // Quantos elementos a área pega além dos descritos.
  more: number
  frames: PrototypeAreaFrame[]
}

// Um clique de seleção vindo de um frame: `additive` soma (Shift/Ctrl), `menu` pede o menu de ações e
// `keep` mantém a seleção múltipla em que o botão direito caiu.
export interface FrameSelectEvent {
  selection: HtmlElementSelection
  iframeRect: DOMRect
  additive: boolean
  menu: boolean
  keep: boolean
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
const DESIGN_TOKENS_RE = /<style data-design-tokens>([\s\S]*?)<\/style>/i

// `:where` zera a especificidade: o :root do próprio frame vence estes valores de partida, e só o bloco do
// frame de design (que vem depois e tem especificidade normal) vale sobre as telas.
function tokenCssBlock(tokens: PrototypeTokens): string {
  const dark = tokens.theme === 'dark'
  return `:where(:root) {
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

// Espelha theme_css do backend: as variáveis do frame de design valem sobre as dos tokens em todas as telas.
export function prototypeThemeCss(proto: Pick<PrototypeDocument, 'tokens' | 'frames'>): string {
  const design = proto.frames.find((frame) => frame.id === DESIGN_FRAME_ID)?.html ?? ''
  return `${tokenCssBlock(proto.tokens)}\n${DESIGN_TOKENS_RE.exec(design)?.[1]?.trim() ?? ''}`
}

const COMPONENT_TAG_RE = /<v-component\b([^>]*?)(?:\/>|>([\s\S]*?)<\/v-component>)/gi
const ATTR_RE = /([a-zA-Z0-9_-]+)\s*=\s*"([^"]*)"/g

// Expande <v-component name="TabBar" active="home">slot</v-component> com {{prop}} e {{slot}}.
export function expandPrototypeComponents(html: string, components: Record<string, string> = {}, depth = 0): string {
  if (depth > 4 || Object.keys(components).length === 0 || !html.includes('<v-component')) return html
  return html.replace(COMPONENT_TAG_RE, (raw, attrsText: string, slot: string | undefined) => {
    const props: Record<string, string> = {}
    for (const match of attrsText.matchAll(ATTR_RE)) {
      props[match[1]!] = match[2]!
    }
    const name = props.name
    const template = name ? components[name] : undefined
    if (!template) return raw
    let rendered = template.replace(/\{\{\s*slot\s*\}\}/g, () => slot ?? '')
    rendered = rendered.replace(/\{\{\s*([a-zA-Z0-9_-]+)\s*\}\}/g, (_, key: string) => props[key] ?? '')
    return expandPrototypeComponents(rendered, components, depth + 1)
  })
}

export function inlineAssets(html: string, assets: Record<string, string>): string {
  return Object.entries(assets).reduce((acc, [name, data]) => acc.split(`${ASSET_PREFIX}${name}`).join(data), html)
}

// Scripts do agente só rodam num carregamento novo: se mudaram, o frame recarrega em vez de aplicar o diff no DOM.
export function scriptsOf(html: string): string {
  return Array.from(html.matchAll(SCRIPT_RE), (match) => match[1]).join('\n')
}

export function buildPrototypeSrcdoc(frameId: string, rawHtml: string, themeCss: string, mode: BridgeMode = 'canvas'): string {
  const bridgeStyle = `<style id="__vokia_proto_tokens__" data-vokia-bridge>${themeCss}</style>
<style id="__vokia_proto_inspector_css__" data-vokia-bridge>
  .__vokia_selected__ { outline: 2px solid #c94a1d !important; outline-offset: 2px !important; }
  .__vokia_hover__:not(.__vokia_selected__) { outline: 1px dashed #c94a1d !important; outline-offset: 1px !important; }
  .__vokia_panning__, .__vokia_panning__ * { cursor: grab !important; user-select: none !important; }
  .__vokia_piece__ { transition: opacity .38s ease, transform .55s cubic-bezier(.2,.9,.3,1.25) !important; }
  .__vokia_hidden__ { opacity: 0 !important; transform: translate(var(--vk-dx, 0px), 18px) rotate(var(--vk-rot, -1.5deg)) scale(.94) !important; }
  .__vokia_move__ { transition: transform .5s cubic-bezier(.22,1,.36,1) !important; will-change: transform; outline: 1.5px dashed rgba(201, 74, 29, 0.55) !important; outline-offset: 2px !important; background-color: rgba(201, 74, 29, 0.04) !important; }
  .__vokia_move_origin__ { position: fixed !important; pointer-events: none !important; z-index: 2147483644 !important; border-radius: 6px !important; border: 1.5px dashed rgba(201, 74, 29, 0.35) !important; background: rgba(201, 74, 29, 0.03) !important; animation: __vokia_ghost_out__ .5s ease-out forwards !important; }
  .__vokia_ghost__ { position: fixed !important; pointer-events: none !important; z-index: 2147483645 !important; border-radius: 6px !important; background: rgba(201, 74, 29, 0.08) !important; border: 1px dashed rgba(201, 74, 29, 0.45) !important; animation: __vokia_ghost_out__ .42s cubic-bezier(.4,0,.2,1) forwards !important; }
  @keyframes __vokia_ghost_out__ { 0% { opacity: 1; transform: scale(1); } 100% { opacity: 0; transform: scale(.86) translateY(-6px); } }
  .__vokia_particle__ { position: fixed !important; pointer-events: none !important; z-index: 2147483646 !important; width: 5px !important; height: 5px !important; border-radius: 9999px !important; background: var(--vk-pcolor, #c94a1d) !important; animation: __vokia_burst__ .56s cubic-bezier(.16,1,.3,1) forwards !important; }
  @keyframes __vokia_burst__ { 0% { opacity: .95; transform: translate(0, 0) scale(1); } 100% { opacity: 0; transform: translate(var(--vk-px, 0px), var(--vk-py, 0px)) scale(.15); } }
</style>`
  const script = bridgeScript(frameId, mode).replace('<script>', '<script data-vokia-bridge>')
  const trimmed = rawHtml.trim()
  // A ponte entra antes de qualquer script do frame para já capturar erros da carga.
  // Os tokens ficam no fim do head para valer sobre o CSS do frame.
  if (HEAD_OPEN_RE.test(trimmed)) {
    const withScript = trimmed.replace(HEAD_OPEN_RE, (head) => `${head}${script}`)
    return HEAD_CLOSE_RE.test(withScript)
      ? withScript.replace(HEAD_CLOSE_RE, () => `${bridgeStyle}\n</head>`)
      : withScript.replace(script, () => `${script}${bridgeStyle}`)
  }
  return `<!DOCTYPE html><html><head><meta charset="UTF-8" />${bridgeStyle}${script}</head><body>${trimmed}</body></html>`
}
