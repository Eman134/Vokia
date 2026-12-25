export const CALL_REQUEST_STATUSES = ['done', 'waiting', 'running', 'failed'] as const
export type CallRequestStatus = (typeof CALL_REQUEST_STATUSES)[number]

export interface CallRecapRequest {
  text: string
  sentAt: number
  status: CallRequestStatus
  outcome?: string
}

export interface CallRecap {
  startedAt: number
  endedAt: number
  documentId?: string
  documentTitle?: string
  requests: CallRecapRequest[]
}

const RECAP_RE = /\s*<!-- vokia:call-recap:(\{[^\n]*\}) -->/

function isRequest(value: unknown): value is CallRecapRequest {
  const request = value as Partial<CallRecapRequest> | null
  return (
    typeof request?.text === 'string' &&
    typeof request.sentAt === 'number' &&
    CALL_REQUEST_STATUSES.some((status) => status === request.status)
  )
}

export function extractCallRecap(raw: string): { text: string; recap: CallRecap | null } {
  const match = RECAP_RE.exec(raw)
  if (!match) return { text: raw, recap: null }
  try {
    const recap = JSON.parse(match[1]) as CallRecap
    if (typeof recap.startedAt !== 'number' || typeof recap.endedAt !== 'number') return { text: raw, recap: null }
    if (!Array.isArray(recap.requests) || !recap.requests.every(isRequest)) return { text: raw, recap: null }
    return { text: raw.replace(RECAP_RE, '').trim(), recap }
  } catch {
    return { text: raw, recap: null }
  }
}
