import { t } from '../../../i18n'
import { isFinalReply, parseProposal } from '../../backlog/planProposal'
import { plainChip, type ActivityRowModel, type RowIconKind } from './activityRowModel'
import { truncateAtWord } from './activitySentence'
import { groupRepeatedRows } from './groupRepeatedRows'

const LINE_BREAK = '\n'
const WRAPPING_QUOTES = /^(["'])([\s\S]*)\1$/
const PLAN_TITLE_MAX_CHARS = 60
const OBJECTIVE_PREFIX = /^Objetivo:\s*/i

// Prompts de protocolo que o orquestrador manda ao agente: viram uma linha em vez da mensagem inteira.
const PROTOCOL_PREFIXES: ReadonlyArray<{ prefix: string; verbKey: string; quoted?: boolean; isTriage?: boolean }> = [
  { prefix: 'Triagem do item ', verbKey: 'activity.protocol.triage', isTriage: true },
  { prefix: 'Ajuste o plano do item ', verbKey: 'activity.protocol.planAdjust' },
  { prefix: 'Triage of item ', verbKey: 'activity.protocol.triage', isTriage: true },
  { prefix: 'Adjust the plan of item ', verbKey: 'activity.protocol.planAdjust' },
  { prefix: 'Plano "', verbKey: 'activity.protocol.planning', quoted: true },
  { prefix: 'Plan "', verbKey: 'activity.protocol.planning', quoted: true },
]

// Confirmações que as ferramentas do Vokia devolvem em texto ("Card X criado: título."); só linhas inteiras casam.
const CONFIRMATION_LINE =
  /^(Card|Etapa|Artefato|Stage|Artifact) (\S+) (criado|atualizado|removido|arquivado|restaurado|movido para .+?|já está em .+?|(?:created|updated|removed|archived|restored|moved to .+?|is already in .+?))(?:: (.+?))?\.$/
const RESPONSIBLE_LINE = /^(?:Responsible of card (\S+) set to|Responsável do card (\S+) definido:) (.+)\.$/
const LABEL_LINE = /^(?:Label (.+?) (added to|removed from) card (\S+)|Etiqueta (.+?) (adicionada ao|removida do) card (\S+))\.$/
const EFFORT_LINE = /^(?:Effort of card (\S+) set to|Esforço do card (\S+) definido como) (Fib \S+)\.$/
const STYLE_LINE = /^(?:Execution mode of card (\S+) set to|Modo de execução do card (\S+) definido como) (.+)\.$/
const STAGES_LINE = /^(?:Stages completed in|Etapas concluídas em) (\S+): (.+)\.$/
const PLAN_SAVED_LINE = /^Plano do card (\S+) gravado\.$/
const CRITERION_LINE = /^Critério (\S+) do plano (\S+) (.+)\.$/
const CONFIRMATION_ID_PREFIX = 'confirmation-'
const CONFIRMATION_ICON: Record<string, RowIconKind> = {
  Card: 'backlog',
  Etapa: 'backlog',
  Stage: 'backlog',
  Artefato: 'artifact',
  Artifact: 'artifact',
}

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

function confirmationRow(
  id: string,
  icon: RowIconKind,
  verb: string,
  itemId: string,
  detail: string,
  meta?: string,
): ActivityRowModel {
  return { id, icon, verb, chip: plainChip(itemId, detail), meta, failed: false }
}

function parseConfirmationLine(line: string, index: number): ActivityRowModel | null {
  const id = `${CONFIRMATION_ID_PREFIX}${index}`
  const cardMatch = CONFIRMATION_LINE.exec(line)
  if (cardMatch) {
    const [, subject, itemId, action, title] = cardMatch
    return { id, icon: CONFIRMATION_ICON[subject], verb: `${subject} ${action}`, chip: plainChip(title ?? itemId, itemId), failed: false }
  }
  const responsibleMatch = RESPONSIBLE_LINE.exec(line)
  if (responsibleMatch) {
    const itemId = responsibleMatch[1] ?? responsibleMatch[2]
    const agentName = responsibleMatch[3].trim()
    return confirmationRow(id, 'backlog', t('activity.confirmations.responsibleSet'), itemId, `${itemId} → ${agentName}`, agentName)
  }
  const labelMatch = LABEL_LINE.exec(line)
  if (labelMatch) {
    const label = (labelMatch[1] ?? labelMatch[4]).trim()
    const action = labelMatch[2] ?? labelMatch[5]
    const itemId = labelMatch[3] ?? labelMatch[6]
    const added = action === 'added to' || action === 'adicionada ao'
    return confirmationRow(id, 'backlog', t(added ? 'activity.confirmations.labelAdded' : 'activity.confirmations.labelRemoved'), itemId, `${itemId} (${label})`, label)
  }
  const effortMatch = EFFORT_LINE.exec(line)
  if (effortMatch) {
    const itemId = effortMatch[1] ?? effortMatch[2]
    const effort = effortMatch[3].trim()
    return confirmationRow(id, 'backlog', t('activity.confirmations.effortSet'), itemId, `${itemId} → ${effort}`, effort)
  }
  const styleMatch = STYLE_LINE.exec(line)
  if (styleMatch) {
    const itemId = styleMatch[1] ?? styleMatch[2]
    const style = styleMatch[3].trim()
    return confirmationRow(id, 'backlog', t('activity.confirmations.styleSet'), itemId, `${itemId} → ${style}`, style)
  }
  const stagesMatch = STAGES_LINE.exec(line)
  if (stagesMatch) {
    const [, itemId, stages] = stagesMatch
    return confirmationRow(id, 'backlog', t('activity.confirmations.stagesCompleted'), itemId, `${itemId}: ${stages}`, stages)
  }
  const planMatch = PLAN_SAVED_LINE.exec(line)
  if (planMatch) {
    return confirmationRow(id, 'artifact', t('activity.confirmations.planSaved'), planMatch[1], planMatch[1])
  }
  const criterionMatch = CRITERION_LINE.exec(line)
  if (criterionMatch) {
    const [, criterionId, artifactId, status] = criterionMatch
    return confirmationRow(id, 'artifact', t('activity.confirmations.criterionUpdated'), artifactId, `${artifactId} · ${criterionId} (${status})`, `${criterionId} · ${status}`)
  }
  return null
}

export function splitVokiaConfirmations(text: string): VokiaConfirmations {
  const rows: ActivityRowModel[] = []
  const rest: string[] = []
  for (const line of text.split(LINE_BREAK)) {
    const row = parseConfirmationLine(line.trim(), rows.length)
    if (!row) {
      rest.push(line)
      continue
    }
    rows.push(row)
  }
  return rows.length === 0 ? { rows, rest: text } : { rows: groupRepeatedRows(rows), rest: rest.join(LINE_BREAK).trim() }
}
