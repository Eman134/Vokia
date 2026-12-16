import { i18n } from '../../../i18n'
import { extractAttachments } from '../../attachments/attachmentBlock'

// Prefixos dos pedidos que o orquestrador manda entre agentes, na ordem em que são testados.
const EXCHANGE_BADGES: ReadonlyArray<{ prefixes: readonly string[]; key: string }> = [
  { prefixes: ['triagem'], key: 'team.message.badgeTriage' },
  { prefixes: ['implemente o lote', 'lote '], key: 'team.message.badgeStep' },
  { prefixes: ['pedido de plano'], key: 'team.message.badgePlan' },
  { prefixes: ['pedido de implementação'], key: 'team.message.badgeImplementation' },
  { prefixes: ['pedido de revisão', 'revis'], key: 'team.message.badgeReview' },
]
const DELEGATION_BADGE = 'team.message.badgeDelegation'
const MARKDOWN_LIST_MARKERS = ['\n- ', '\n1. ', '\n### ']

export function exchangeBadge(text: string): string {
  const lower = text.trimStart().toLowerCase()
  const badge = EXCHANGE_BADGES.find(({ prefixes }) => prefixes.some((prefix) => lower.startsWith(prefix)))
  return i18n.global.t(badge?.key ?? DELEGATION_BADGE)
}

export function exchangeHeadline(text: string): string {
  return (text.trim().split('\n')[0] ?? '').replace(/^#+\s*/, '').trim()
}

// Pedido escrito numa linha só ganha quebras nos marcadores; texto que já é markdown fica como veio.
export function formatExchangeText(raw: string): string {
  const { text } = extractAttachments(raw)
  if (MARKDOWN_LIST_MARKERS.some((marker) => text.includes(marker))) return text
  return text
    .replace(/\s+(IMPORTANTE:|ATENÇÃO:|NOTA:)\s*/g, '\n\n**$1** ')
    .replace(/\s+(Lote\s+\d+[^:]*:)\s*/g, '\n\n**$1**\n')
    .replace(/\s+\((\d+)\)\s+/g, '\n$1. ')
    .trim()
}
