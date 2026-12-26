export const PROTOTYPE_FONTS = ['system', 'serif', 'mono', 'rounded'] as const
export type PrototypeFont = (typeof PROTOTYPE_FONTS)[number]

export interface PrototypeTokens {
  radius: number
  gap: number
  theme: 'light' | 'dark'
  font: PrototypeFont
}

export interface PrototypeComment {
  id: string
  frameId: string
  selector: string
  text: string
  author: string
  createdAt: number
  resolved: boolean
}

export type PrototypeDevice = 'desktop' | 'laptop' | 'tablet' | 'mobile' | 'custom'

export interface DevicePreset {
  id: PrototypeDevice
  label: string
  width: number
  height: number
}

export const DEVICE_PRESETS: readonly DevicePreset[] = [
  { id: 'desktop', label: 'Desktop', width: 1280, height: 800 },
  { id: 'laptop', label: 'Laptop', width: 1024, height: 720 },
  { id: 'tablet', label: 'Tablet', width: 768, height: 1024 },
  { id: 'mobile', label: 'Mobile', width: 390, height: 844 },
  { id: 'custom', label: 'Card', width: 480, height: 360 },
]

export interface PrototypeFrame {
  id: string
  title: string
  width: number
  height: number
  x: number
  y: number
  revision: number
  html: string
  device?: PrototypeDevice
}

export interface PrototypeDocument {
  schemaVersion: number
  tokens: PrototypeTokens
  frames: PrototypeFrame[]
  comments: PrototypeComment[]
  // Nome -> data URI; o HTML usa `asset:<nome>`.
  assets: Record<string, string>
  // Nome -> HTML reutilizável; gravado em components/<Nome>.html e expandido via <v-component name="...">.
  components: Record<string, string>
}

// Frame com as variáveis --p-* e os componentes base; o backend o cria em todo protótipo novo.
export const DESIGN_FRAME_ID = 'frame-design'

export const DEFAULT_TOKENS: PrototypeTokens = { radius: 10, gap: 14, theme: 'light', font: 'system' }

function fontOf(value: unknown): PrototypeFont {
  return PROTOTYPE_FONTS.find((font) => font === value) ?? DEFAULT_TOKENS.font
}

export function defaultHtmlTemplate(title = 'New Screen'): string {
  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      font-family: var(--p-font);
      background: var(--p-bg, #ffffff);
      color: var(--p-ink, #18181b);
      padding: 32px;
      line-height: 1.5;
    }
    .shell {
      max-width: 720px;
      margin: 0 auto;
      display: flex;
      flex-direction: column;
      gap: var(--p-gap, 16px);
    }
    .card {
      background: var(--p-surface, #f8f7f4);
      border: 1px solid var(--p-line, #e4e2dc);
      border-radius: var(--p-radius, 12px);
      padding: 24px;
    }
    h1 { font-size: 22px; font-weight: 700; letter-spacing: -0.02em; margin-bottom: 6px; }
    p { font-size: 14px; color: var(--p-muted, #64646f); }
    .actions { display: flex; gap: 10px; margin-top: 16px; }
    button {
      border: 0;
      border-radius: var(--p-radius, 10px);
      padding: 9px 16px;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
    }
    .primary { background: var(--p-accent, #c94a1d); color: #fff; }
    .secondary { background: transparent; border: 1px solid var(--p-line, #e4e2dc); color: var(--p-ink, #18181b); }
  </style>
</head>
<body>
  <main class="shell">
    <section class="card">
      <h1>${title}</h1>
      <p>Use Inspect mode to click any element and ask an agent to refine it, or open Code to edit HTML/CSS/JS live.</p>
      <div class="actions">
        <button class="primary" onclick="this.textContent='Clicked!'">Primary action</button>
        <button class="secondary">Secondary</button>
      </div>
    </section>
  </main>
</body>
</html>`
}

export function defaultPrototypeDocument(): PrototypeDocument {
  return {
    schemaVersion: 2,
    tokens: { ...DEFAULT_TOKENS },
    comments: [],
    assets: {},
    components: {},
    frames: [
      {
        id: 'frame-main',
        title: 'Main Screen',
        width: 1024,
        height: 640,
        x: 0,
        y: 0,
        revision: 1,
        device: 'laptop',
        html: defaultHtmlTemplate('Main Screen'),
      },
    ],
  }
}

export function defaultPrototypeBody(): string {
  return JSON.stringify(defaultPrototypeDocument(), null, 2)
}

// Artefatos criados antes da normalização no servidor guardam o HTML cru no corpo: ele vira o frame principal.
function documentFromRawHtml(html: string, title: string): PrototypeDocument {
  const base = defaultPrototypeDocument()
  return { ...base, frames: [{ ...base.frames[0]!, title, html: html.trim() }] }
}

export function parsePrototypeBody(body: string | undefined | null, title = 'Main Screen'): PrototypeDocument {
  if (!body || !body.trim()) return defaultPrototypeDocument()
  try {
    const parsed = JSON.parse(body) as Partial<PrototypeDocument>
    const frames = Array.isArray(parsed.frames) && parsed.frames.length > 0
      ? parsed.frames.map((frame) => ({
          ...frame,
          html: typeof frame.html === 'string' ? frame.html : defaultHtmlTemplate(frame.title || 'Screen'),
        }))
      : defaultPrototypeDocument().frames
    return {
      schemaVersion: parsed.schemaVersion ?? 2,
      tokens: {
        radius: parsed.tokens?.radius ?? DEFAULT_TOKENS.radius,
        gap: parsed.tokens?.gap ?? DEFAULT_TOKENS.gap,
        theme: parsed.tokens?.theme === 'dark' ? 'dark' : 'light',
        font: fontOf(parsed.tokens?.font),
      },
      frames,
      comments: Array.isArray(parsed.comments) ? parsed.comments : [],
      assets: parsed.assets && typeof parsed.assets === 'object' ? parsed.assets : {},
      components: parsed.components && typeof parsed.components === 'object' ? parsed.components : {},
    }
  } catch {
    return body.trimStart().startsWith('<') ? documentFromRawHtml(body, title) : defaultPrototypeDocument()
  }
}
