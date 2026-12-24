// Hora em base 36: oito caracteres, em vez dos treze dígitos, e ainda exata. parse_message_ref (Rust) lê o mesmo formato.
const REF_RADIX = 36
// Referências antigas (hora decimal, com ou sem id) continuam valendo em conversas já gravadas.
const MESSAGE_REF = /(?<![\w-])#?msg-(?:(\d{13})(?:-\d+)?|([0-9a-z]{8}))(?![\w-])/g

export interface ReferencedMessage {
  time: number
  from: string
  text: string
  channelId?: number | null
  itemId?: string | null
}

export type MessageLookup = (time: number) => ReferencedMessage | null

export interface MessageRefSpan {
  start: number
  end: number
  time: number
  message: ReferencedMessage | null
}

export function formatMessageRef(time: number): string {
  return `msg-${time.toString(REF_RADIX)}`
}

// Uma palavra comum de oito letras (ex.: msg-received) só é referência se a mensagem existir.
export function findMessageRefs(text: string, lookup: MessageLookup): MessageRefSpan[] {
  return Array.from(text.matchAll(MESSAGE_REF), (match) => {
    const time = match[1] ? Number(match[1]) : Number.parseInt(match[2] ?? '', REF_RADIX)
    return { start: match.index, end: match.index + match[0].length, time, message: lookup(time), isWord: !/\d/.test(match[0]) }
  })
    .filter(({ message, isWord }) => message !== null || !isWord)
    .map(({ start, end, time, message }) => ({ start, end, time, message }))
}
