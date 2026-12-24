export const CALL_INTENTS = ['direct', 'balanced', 'careful'] as const
export type CallIntent = (typeof CALL_INTENTS)[number]

// Silêncio exigido depois da última fala para o pedido sair; zero envia a cada trecho.
export const INTENT_SILENCE_MS: Record<CallIntent, number> = {
  direct: 0,
  balanced: 700,
  careful: 2000,
}

// Frases que o Whisper costuma inventar sobre silêncio, ruído ou cliques de teclado.
const NOISE_PHRASES = new Set([
  '',
  'obrigado',
  'obrigada',
  'obrigado por assistir',
  'obrigada por assistir',
  'inscreva-se',
  'inscreva-se no canal',
  'se inscreva',
  'se inscreva no canal',
  'legendas pela comunidade',
  'legendas por',
  'legendado por',
  'tchau',
  'amém',
  'thank you',
  'thank you for watching',
  'thanks for watching',
  'please subscribe',
  'subtitles by',
  'amara org',
  'mbc news',
  'you',
  'bye',
  'oh',
  'uh',
  'um',
  'ah',
  'hm',
  'hmm',
  'hum',
  'eh',
  'é',
])

// Palavras curtas (1–2 letras) que ainda podem ser respostas/comandos reais.
const VALID_SHORT_WORDS = new Set(['oi', 'ok', 'já', 'no', 'go', 'up', 'sim', 'não'])

const ANNOTATION_RE = /\[[^\]]*\]|\([^)]*\)|\*[^*]*\*|♪|♫/g
const EDGE_PUNCTUATION_RE = /^[\s.,!?…:;'"“”‘’()[\]{}\-—–/\\]+|[\s.,!?…:;'"“”‘’()[\]{}\-—–/\\]+$/g
const FRACTION_OR_SYMBOL_ONLY_RE = /^[\d\s/\\.,:;!?…\-—–+*=#%&@()[\]{}]+$/
const LETTER_RE = /\p{L}/gu
const REPEATED_CHAR_RE = /^(.)\1{2,}$/i

function hasRepetitionLoop(words: string[]): boolean {
  if (words.length < 3) return false
  let streak = 1
  for (let i = 1; i < words.length; i++) {
    const a = words[i].toLowerCase().replace(EDGE_PUNCTUATION_RE, '')
    const b = words[i - 1].toLowerCase().replace(EDGE_PUNCTUATION_RE, '')
    if (a && a === b) {
      streak++
      if (streak >= 3) return true
    } else {
      streak = 1
    }
  }
  return false
}

export function cleanSegment(segment: string): string | null {
  const text = segment.replace(ANNOTATION_RE, ' ').replace(/\s+/g, ' ').trim()
  const normalized = text.replace(EDGE_PUNCTUATION_RE, '').toLowerCase()

  if (!normalized || NOISE_PHRASES.has(normalized)) return null
  if (FRACTION_OR_SYMBOL_ONLY_RE.test(normalized)) return null

  const letters = normalized.match(LETTER_RE) ?? []
  if (letters.length < 2) return null

  const words = normalized.split(/\s+/).filter(Boolean)
  if (words.length === 0) return null

  // Loop de alucinação (ex.: "sim sim sim", "o o o").
  if (hasRepetitionLoop(words)) return null

  // Ruído de uma única "palavra" (ex.: "1/2", "aaa", sílaba solta de 2 letras).
  if (words.length === 1) {
    const single = words[0].replace(EDGE_PUNCTUATION_RE, '')
    if (REPEATED_CHAR_RE.test(single)) return null
    if (single.length < 3 && !VALID_SHORT_WORDS.has(single)) return null
    // Rejeita tokens que misturam dígitos/barras sem sentido (ex.: "a/2", "1x").
    if (/\d|\//.test(single) && single.length <= 4) return null
  }

  // Fração no meio de nada ou muito mais dígitos/símbolos que letras (ex.: "1/2 3/4").
  const nonSpaceLen = normalized.replace(/\s+/g, '').length
  if (nonSpaceLen > 0 && letters.length / nonSpaceLen < 0.45) return null

  return text
}

function normalizedWord(word: string): string {
  return word.toLowerCase().replace(EDGE_PUNCTUATION_RE, '')
}

// Remove sobreposição entre trechos consecutivos ("muda o botão" + "botão para azul" -> "muda o botão para azul").
export function mergeVoiceSegments(segments: readonly string[]): string {
  const merged: string[] = []
  for (const raw of segments) {
    const cleaned = raw.trim()
    if (!cleaned) continue
    const incoming = cleaned.split(/\s+/).filter(Boolean)
    if (incoming.length === 0) continue
    if (merged.length === 0) {
      merged.push(...incoming)
      continue
    }
    const maxOverlap = Math.min(6, merged.length, incoming.length)
    let overlap = 0
    for (let size = maxOverlap; size >= 1; size -= 1) {
      let match = true
      for (let i = 0; i < size; i += 1) {
        if (normalizedWord(merged[merged.length - size + i]!) !== normalizedWord(incoming[i]!)) {
          match = false
          break
        }
      }
      if (match) {
        overlap = size
        break
      }
    }
    merged.push(...incoming.slice(overlap))
  }
  return merged.join(' ').replace(/\s+([,.;!?…:])/g, '$1').trim()
}
