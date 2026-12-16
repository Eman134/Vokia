import type { VokiaMessage } from '../events'

const GRAPH_QUERY_MIN_WORD = 4
const GRAPH_QUERY_MAX_WORDS = 5

// Sem card, o grafo busca pelas primeiras palavras significativas da mensagem.
export function graphQueryOf(message: VokiaMessage): string {
  if (message.itemId) return message.itemId
  return message.text
    .replace(/[^\p{L}\p{N}_./-]+/gu, ' ')
    .trim()
    .split(/\s+/)
    .filter((word) => word.length >= GRAPH_QUERY_MIN_WORD)
    .slice(0, GRAPH_QUERY_MAX_WORDS)
    .join(' ')
}
