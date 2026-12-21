export const CALL_INTENTS = ['direct', 'balanced', 'careful'] as const
export type CallIntent = (typeof CALL_INTENTS)[number]

// Silêncio exigido depois da última fala para o pedido sair; zero envia a cada trecho.
export const INTENT_SILENCE_MS: Record<CallIntent, number> = {
  direct: 0,
  balanced: 2000,
  careful: 4500,
}

// Frases que o Whisper costuma inventar sobre ruído.
const NOISE_PHRASES = new Set(['', 'obrigado', 'obrigada', 'tchau', 'thank you', 'thanks for watching', 'you', 'bye'])
const ANNOTATION_RE = /\[[^\]]*\]|\([^)]*\)|\*[^*]*\*|♪/g
const EDGE_PUNCTUATION_RE = /^[\s.,!?…-]+|[\s.,!?…-]+$/g

export function cleanSegment(segment: string): string | null {
  const text = segment.replace(ANNOTATION_RE, ' ').replace(/\s+/g, ' ').trim()
  return NOISE_PHRASES.has(text.replace(EDGE_PUNCTUATION_RE, '').toLowerCase()) ? null : text
}
