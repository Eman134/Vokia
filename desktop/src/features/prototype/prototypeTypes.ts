export interface PrototypeTokens {
  radius: number
  gap: number
  theme: 'light' | 'dark'
}

export interface PrototypeNode {
  type?: string
  tag: string
  name: string
  text?: string
  style?: Record<string, string>
  children?: string[]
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
  rootIds: string[]
  nodes: Record<string, PrototypeNode>
  html?: string
  device?: PrototypeDevice
}

export interface PrototypeDocument {
  schemaVersion: number
  tokens: PrototypeTokens
  frames: PrototypeFrame[]
}

const ALLOWED_TAGS = new Set([
  'div', 'section', 'article', 'header', 'footer', 'nav', 'main', 'aside',
  'h1', 'h2', 'h3', 'h4', 'p', 'span', 'button', 'ul', 'ol', 'li', 'label', 'hr',
])

const BLOCKED_CSS_VALUE = /url\s*\(\s*['"]?\s*(?:https?:|javascript:|data:text\/html)|expression\s*\(|@import/i

export function safePrototypeTag(tag: string | undefined): string {
  const lower = (tag ?? 'div').trim().toLowerCase()
  return ALLOWED_TAGS.has(lower) ? lower : 'div'
}

export function sanitizePrototypeStyle(style?: Record<string, string>): Record<string, string> {
  if (!style) return {}
  const clean: Record<string, string> = {}
  for (const [key, value] of Object.entries(style)) {
    if (typeof value !== 'string' || BLOCKED_CSS_VALUE.test(value)) continue
    clean[key] = value
  }
  return clean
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
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, sans-serif;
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
    tokens: { radius: 10, gap: 14, theme: 'light' },
    frames: [
      {
        id: 'frame-main',
        title: 'Main Screen',
        width: 1024,
        height: 640,
        x: 0,
        y: 0,
        revision: 1,
        rootIds: [],
        nodes: {},
        device: 'laptop',
        html: defaultHtmlTemplate('Main Screen'),
      },
    ],
  }
}

export function defaultPrototypeBody(): string {
  return JSON.stringify(defaultPrototypeDocument())
}

export function parsePrototypeBody(body: string): PrototypeDocument {
  try {
    const parsed = JSON.parse(body) as Partial<PrototypeDocument>
    if (Array.isArray(parsed.frames) && parsed.frames.length > 0) {
      return {
        schemaVersion: parsed.schemaVersion ?? 1,
        tokens: {
          radius: parsed.tokens?.radius ?? 10,
          gap: parsed.tokens?.gap ?? 14,
          theme: parsed.tokens?.theme === 'dark' ? 'dark' : 'light',
        },
        frames: parsed.frames,
      }
    }
  } catch {
    // Fallback para documento padrão caso o corpo esteja vazio ou malformado.
  }
  return defaultPrototypeDocument()
}

export function exportNodeToVueSnippet(frame: PrototypeFrame, nodeId: string, indent = 0): string {
  const node = frame.nodes[nodeId]
  if (!node) return ''
  const pad = '  '.repeat(indent)
  const tag = safePrototypeTag(node.tag)
  const styleEntries = Object.entries(sanitizePrototypeStyle(node.style))
  const styleAttr = styleEntries.length > 0
    ? ` style="${styleEntries.map(([k, v]) => `${k.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`)}: ${v}`).join('; ')}"`
    : ''
  const children = (node.children ?? []).map((cid) => exportNodeToVueSnippet(frame, cid, indent + 1)).filter(Boolean)
  if (children.length === 0) {
    return `${pad}<${tag} data-layer="${nodeId}"${styleAttr}>${node.text ?? ''}</${tag}>`
  }
  return `${pad}<${tag} data-layer="${nodeId}"${styleAttr}>\n${children.join('\n')}\n${pad}</${tag}>`
}
