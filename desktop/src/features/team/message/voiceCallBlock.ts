export interface VoiceCallNote {
  label: string
  value: string
}

export interface VoiceCallInfo {
  // Instante em que a chamada começou: o mesmo em todas as falas dela.
  call: number
  first: boolean
  notes: VoiceCallNote[]
}

export interface VoiceCallSplit {
  text: string
  // Bloco como foi enviado, para devolver ao texto depois de uma edição.
  block: string
  voice: VoiceCallInfo | null
}

const BLOCK_RE = /\s*<!-- vokia:voice-call:(\{[^\n]*?\}) -->([\s\S]*?)<!-- \/vokia:voice-call -->/g
const BLOCK_CLOSE = '<!-- /vokia:voice-call -->'
const NOTE_PREFIX = '- '
const LABEL_SEPARATOR = ': '

function parseNotes(body: string): VoiceCallNote[] {
  return body.split('\n').flatMap((line) => {
    const separator = line.indexOf(LABEL_SEPARATOR)
    if (!line.startsWith(NOTE_PREFIX) || separator === -1) return []
    return [{ label: line.slice(NOTE_PREFIX.length, separator), value: line.slice(separator + LABEL_SEPARATOR.length) }]
  })
}

function parseHeader(json: string): Pick<VoiceCallInfo, 'call' | 'first'> | null {
  try {
    const parsed = JSON.parse(json) as Record<string, unknown>
    return typeof parsed.call === 'number' ? { call: parsed.call, first: parsed.first === true } : null
  } catch {
    return null
  }
}

// A fala vem primeiro; o contexto que só interessa ao agente fica no bloco, que a conversa mostra recolhido.
export function voiceCallMessage(speech: string, info: VoiceCallInfo): string {
  const header = `<!-- vokia:voice-call:${JSON.stringify({ call: info.call, first: info.first })} -->`
  const notes = info.notes.map(({ label, value }) => `${NOTE_PREFIX}${label}${LABEL_SEPARATOR}${value.replace(/\s+/g, ' ').trim()}`)
  return `${speech}\n\n${[header, ...notes, BLOCK_CLOSE].join('\n')}`
}

export function splitVoiceCall(raw: string): VoiceCallSplit {
  const [match] = raw.matchAll(BLOCK_RE)
  const header = match ? parseHeader(match[1]) : null
  if (!match || !header) return { text: raw, block: '', voice: null }
  return { text: withoutVoiceCall(raw), block: match[0], voice: { ...header, notes: parseNotes(match[2]) } }
}

// O pedido literal de um card acumula várias falas: todos os blocos saem.
export function withoutVoiceCall(raw: string): string {
  return raw.replace(BLOCK_RE, '').trim()
}
