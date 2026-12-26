import { plainText } from '../../conversation/threadRecap'
import { extractCallRecap, type CallRecapRequest } from '../../message/callRecapBlock'
import type { CallReply } from './callReplies'

const QUESTION_RE = /\?\s*$/

// Sem uma chamada extra ao modelo: o que foi feito é a última resposta do agente ao pedido.
export function outcomeOf(replies: readonly CallReply[]): Pick<CallRecapRequest, 'status' | 'outcome'> | null {
  const reply = replies.filter((candidate) => extractCallRecap(candidate.text).recap === null).at(-1)
  if (!reply) return null
  const outcome = plainText(reply.text)
  if (reply.isError) return { status: 'failed', outcome }
  return { status: QUESTION_RE.test(reply.text) ? 'waiting' : 'done', outcome }
}
