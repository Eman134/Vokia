import { t } from '../../../i18n'
import { isFinalReply, parseProposal } from '../../backlog/planProposal'
import { plainChip, type ActivityRowModel, type RowIconKind } from './activityRowModel'
import { truncateAtWord } from './activitySentence'

const LINE_BREAK = '\n'
const WRAPPING_QUOTES = /^(["'])([\s\S]*)\1$/
const PLAN_TITLE_MAX_CHARS = 60
const OBJECTIVE_PREFIX = /^Objetivo:\s*/i

// Prompts de protocolo que o orquestrador manda ao agente: viram uma linha em vez da mensagem inteira.
const PROTOCOL_PREFIXES: ReadonlyArray<{ prefix: string; verbKey: string; quoted?: boolean; isTriage?: boolean }> = [
  { prefix: 'Triagem do item ', verbKey: 'activity.protocol.triage', isTriage: true },
  { prefix: 'Ajuste o plano do item ', verbKey: 'activity.protocol.planAdjust' },
  { prefix: 'Plano "', verbKey: 'activity.protocol.planning', quoted: true },
]

// Confirmações que as ferramentas do Vokia devolvem em texto ("Card X criado: título."); só linhas inteiras casam.
const CONFIRMATION_LINE = /^(Card|Etapa|Artefato) (\S+) (criado|atualizado|removido|arquivado|restaurado|movido para .+?|já está em .+?)(?:: (.+?))?\.$/
const CONFIRMATION_ID_PREFIX = 'confirmation-'
const CONFIRMATION_ICON: Record<string, RowIconKind> = { Card: 'backlog', Etapa: 'backlog', Artefato: 'artifact' }

export interface VokiaConfirmations {
  rows: ActivityRowModel[]
  rest: string
}

function extractProtocolTitle(firstLine: string, prefix: string, quoted?: boolean): string {
  const rest = firstLine.slice(prefix.length).trim()
  if (!quoted) return rest.replace(WRAPPING_QUOTES, '$2').trim()
  const endQuote = rest.indexOf('"')
  return endQuote >= 0 ? rest.slice(0, endQuote).trim() : rest
}

function compactPlanTitle(raw: string): string {
  const cleaned = raw
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .split(LINE_BREAK, 1)[0]
    ?.replace(OBJECTIVE_PREFIX, '')
    .trim()
  return cleaned ? truncateAtWord(cleaned, PLAN_TITLE_MAX_CHARS) : t('activity.protocol.planFallback')
}

function planReadyRow(text: string): ActivityRowModel {
  const parsed = parseProposal(text)
  const rawTitle = (parsed.summary || text.split(LINE_BREAK, 1)[0] || t('activity.protocol.planFallback')).trim()
  return { id: 'protocol-plan-ready', icon: 'artifact', verb: t('activity.protocol.planReady'), chip: { label: compactPlanTitle(rawTitle), title: '', icon: 'document' }, failed: false }
}

export function protocolMessageRow(text: string): ActivityRowModel | null {
  if (isFinalReply(text)) return planReadyRow(text)
  const protocol = PROTOCOL_PREFIXES.find(({ prefix }) => text.startsWith(prefix))
  if (!protocol) return null
  const title = extractProtocolTitle(text.split(LINE_BREAK, 1)[0] ?? '', protocol.prefix, protocol.quoted)
  return {
    id: 'protocol-prompt',
    icon: 'artifact',
    verb: t(protocol.verbKey),
    chip: plainChip(title),
    items: protocol.isTriage ? undefined : text.split(LINE_BREAK).filter((line) => line.trim() !== ''),
    failed: false,
  }
}

export function splitVokiaConfirmations(text: string): VokiaConfirmations {
  const rows: ActivityRowModel[] = []
  const rest: string[] = []
  for (const line of text.split(LINE_BREAK)) {
    const match = CONFIRMATION_LINE.exec(line.trim())
    if (!match) {
      rest.push(line)
      continue
    }
    const [, subject, id, action, title] = match
    rows.push({ id: `${CONFIRMATION_ID_PREFIX}${rows.length}`, icon: CONFIRMATION_ICON[subject], verb: `${subject} ${action}`, chip: plainChip(title ?? id, id), failed: false })
  }
  return rows.length === 0 ? { rows, rest: text } : { rows, rest: rest.join(LINE_BREAK).trim() }
}
