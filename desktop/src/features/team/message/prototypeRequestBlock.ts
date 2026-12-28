export interface PrototypeRequestInfo {
  documentId: string
  title: string
  hasTargets: boolean
}

export interface PrototypeRequestSplit {
  text: string
  prefix: string
  block: string
  prototype: PrototypeRequestInfo | null
}

const BLOCK_RE = /\s*<!-- vokia:prototype-request:(\{[^\n]*?\}) -->([\s\S]*?)<!-- \/vokia:prototype-request -->/
const BLOCK_CLOSE = '<!-- /vokia:prototype-request -->'
const HEADER_PREFIX_RE =
  /^\s*((?:@[^\s]+\s+)?(?:no protótipo|No protótipo|in prototype|In prototype)\s+\[([^\]]+)\]\(artifact:\/\/([^\s)]+)\):\s*)/
const LEGACY_TARGET_START_RE =
  /\r?\n[ \t]*\r?\n(?=(?:Área marcada em |Area marked in |Área livre marcada no canvas: |Free area marked on the canvas: |`[^`]+`(?: \([^)\n]+\))? › `[^`]+`))/

function parseHeader(json: string): Pick<PrototypeRequestInfo, 'documentId' | 'title'> | null {
  try {
    const parsed = JSON.parse(json) as Record<string, unknown>
    if (typeof parsed.documentId !== 'string' || typeof parsed.title !== 'string') return null
    return { documentId: parsed.documentId, title: parsed.title }
  } catch {
    return null
  }
}

function stripHeaderPrefix(text: string): { prefix: string; prompt: string; title?: string; documentId?: string } {
  const match = HEADER_PREFIX_RE.exec(text)
  if (!match) return { prefix: '', prompt: text }
  return {
    prefix: match[1],
    prompt: text.slice(match[1].length),
    title: match[2],
    documentId: match[3],
  }
}

// Embrulha o contexto técnico da seleção para o agente receber tudo intacto enquanto a conversa exibe só o chip e o prompt.
export function prototypeRequestBlock(documentId: string, title: string, targets: string): string {
  const header = `<!-- vokia:prototype-request:${JSON.stringify({ documentId, title })} -->`
  return [header, targets, BLOCK_CLOSE].join('\n')
}

export function splitPrototypeRequest(raw: string): PrototypeRequestSplit {
  const marked = BLOCK_RE.exec(raw)
  if (marked) {
    const header = parseHeader(marked[1])
    if (header) {
      const withoutBlock = `${raw.slice(0, marked.index)}${raw.slice(marked.index + marked[0].length)}`.trim()
      const { prefix, prompt } = stripHeaderPrefix(withoutBlock)
      return {
        text: prompt.trim(),
        prefix,
        block: marked[0],
        prototype: { ...header, hasTargets: true },
      }
    }
  }

  const prefixMatch = HEADER_PREFIX_RE.exec(raw)
  if (prefixMatch) {
    const afterPrefix = raw.slice(prefixMatch[1].length)
    const targetMatch = LEGACY_TARGET_START_RE.exec(afterPrefix)
    if (targetMatch) {
      return {
        text: afterPrefix.slice(0, targetMatch.index).trim(),
        prefix: prefixMatch[1],
        block: afterPrefix.slice(targetMatch.index),
        prototype: {
          documentId: prefixMatch[3],
          title: prefixMatch[2],
          hasTargets: true,
        },
      }
    }
  }

  return { text: raw, prefix: '', block: '', prototype: null }
}

export function withoutPrototypeTargets(raw: string): string {
  return splitPrototypeRequest(raw).text
}
