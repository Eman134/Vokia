import type { DecisionKind } from './events'

export interface InlineDecision {
  kind: DecisionKind
  title: string
  detail: string
  options: string[]
}

const VALID_KINDS = new Set<DecisionKind>(['aprovacao', 'escolha', 'pergunta', 'revisao', 'acao_manual'])
const DECISION_LINE_RE = /^\s*(?:#decis[aã]o\s+)?(aprovacao|aprovação|escolha|pergunta|revisao|revisão)\|(.+)$/i

function normalizeKind(raw: string): DecisionKind {
  const lower = raw.toLowerCase()
  if (lower === 'aprovação') return 'aprovacao'
  if (lower === 'revisão') return 'revisao'
  return VALID_KINDS.has(lower as DecisionKind) ? (lower as DecisionKind) : 'pergunta'
}

/**
 * Extrai linhas de decisão no formato `#decisao <tipo>|<título>|<detalhe>|<opção1>;<opção2>`
 * do texto de uma mensagem de agente, devolvendo o texto limpo e os blocos estruturados.
 */
export function extractInlineDecisions(text: string): {
  cleanText: string
  decisions: InlineDecision[]
} {
  const lines = text.split(/\r?\n/)
  const kept: string[] = []
  const decisions: InlineDecision[] = []

  for (const line of lines) {
    const match = DECISION_LINE_RE.exec(line)
    if (!match) {
      kept.push(line)
      continue
    }
    const kind = normalizeKind(match[1]!)
    const parts = match[2]!.split('|')
    const title = (parts[0] ?? '').trim()
    const detail = (parts[1] ?? '').trim()
    const rawOptions = (parts[2] ?? '').trim()
    const options = rawOptions
      ? rawOptions
          .split(';')
          .map((opt) => opt.trim())
          .filter(Boolean)
      : []

    if (title === '' && detail === '') {
      kept.push(line)
      continue
    }

    decisions.push({ kind, title: title || detail, detail: title ? detail : '', options })
  }

  return {
    cleanText: kept.join('\n').trim(),
    decisions,
  }
}

const CHANNEL_INVITE_RE = /#convidar-canal\s+([a-z0-9_-]+)/gi

/**
 * Extrai convites de canal (`#convidar-canal <agent_id>`) da resposta de um agente,
 * devolvendo o texto limpo e a lista única de IDs sugeridos.
 */
export function extractChannelInvites(text: string): {
  cleanText: string
  invites: string[]
} {
  const invites: string[] = []
  const seen = new Set<string>()
  const cleanText = text
    .replace(CHANNEL_INVITE_RE, (_full, id: string) => {
      const normalized = id.trim().toLowerCase()
      if (normalized && !seen.has(normalized)) {
        seen.add(normalized)
        invites.push(normalized)
      }
      return ''
    })
    .replace(/\n{3,}/g, '\n\n')
    .trim()
  return { cleanText, invites }
}
