import type { QuotedMessage } from './useRequests'

const QUOTE_MARK = '↩'
// A marca separa a citação feita pelo app de um blockquote comum escrito por alguém.
const QUOTE_HEADER = /^↩ \*\*(.+?)\*\*(?:\s*\(`[^`]+`\))?:$/

export function quoteBlock({ author, text, itemId }: QuotedMessage, maxLines: number): string {
  const reference = itemId ? ` (\`${itemId}\`)` : ''
  const lines = text.trim().split('\n').slice(0, maxLines)
  return [`${QUOTE_MARK} **${author}**${reference}:`, ...lines].map((line) => `> ${line}`).join('\n')
}

export function quotedAuthor(header: string): string | null {
  return QUOTE_HEADER.exec(header.trim())?.[1] ?? null
}
