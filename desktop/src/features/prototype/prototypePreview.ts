import { inlineAssets, prototypeThemeCss } from './prototypeHtmlBridge'
import { DESIGN_FRAME_ID, type PrototypeDocument, type PrototypeFrame } from './prototypeTypes'

const HEAD_CLOSE_RE = /<\/head\s*>/i
const FRAME_MAIN_ID = 'frame-main'

// A tela de entrada: o frame principal, senão o primeiro que não seja o de design.
export function entryFrameOf(proto: PrototypeDocument): PrototypeFrame | null {
  const screens = proto.frames.filter((frame) => frame.id !== DESIGN_FRAME_ID)
  return screens.find((frame) => frame.id === FRAME_MAIN_ID) ?? screens[0] ?? null
}

// Miniatura estática: sem a ponte de edição e sem scripts (o iframe roda em sandbox), só o HTML com os tokens do protótipo.
export function previewSrcdoc(proto: PrototypeDocument, frame: PrototypeFrame): string {
  const html = inlineAssets(frame.html, proto.assets).trim()
  const style = `<style>${prototypeThemeCss(proto)}</style>`
  if (HEAD_CLOSE_RE.test(html)) return html.replace(HEAD_CLOSE_RE, `${style}</head>`)
  return `<!DOCTYPE html><html><head><meta charset="UTF-8" />${style}</head><body>${html}</body></html>`
}
