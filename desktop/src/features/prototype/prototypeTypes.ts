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

export function defaultPrototypeDocument(): PrototypeDocument {
  return {
    schemaVersion: 1,
    tokens: { radius: 10, gap: 14, theme: 'light' },
    frames: [
      {
        id: 'frame-main',
        title: 'Tela Principal',
        width: 460,
        height: 360,
        x: 0,
        y: 0,
        revision: 1,
        rootIds: ['hero-box', 'cta-primary'],
        nodes: {
          'hero-box': {
            type: 'element',
            tag: 'section',
            name: 'Cabeçalho',
            style: {
              padding: '16px',
              background: 'var(--p-surface)',
              border: '1px solid var(--p-line)',
            },
            children: ['hero-title', 'hero-desc'],
          },
          'hero-title': {
            type: 'element',
            tag: 'h2',
            name: 'Título',
            text: 'Novo protótipo',
            style: { fontSize: '18px', fontWeight: '700' },
          },
          'hero-desc': {
            type: 'element',
            tag: 'p',
            name: 'Descrição',
            text: 'Clique em qualquer elemento para pedir um ajuste direto ao agente responsável.',
            style: { fontSize: '12.5px', color: 'var(--p-muted)', marginTop: '4px' },
          },
          'cta-primary': {
            type: 'element',
            tag: 'button',
            name: 'Botão Principal',
            text: 'Ação principal',
            style: {
              width: '100%',
              padding: '10px 14px',
              background: 'var(--p-accent)',
              color: '#ffffff',
              fontWeight: '600',
              border: 'none',
            },
          },
        },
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
