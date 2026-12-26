import { t } from '../../i18n'
import type { ArtifactGroupId, StateFilter } from './artifactBrowse'
import type { ArtifactsLayout } from './artifactsView'

const MS_PER_MINUTE = 60_000
const MINUTES_PER_HOUR = 60
const HOURS_PER_DAY = 24

export const EDITOR_TITLE_MAX_CHARS = 200

export function updatedAgo(updatedAt: number, now: number = Date.now()): string {
  const minutes = Math.max(0, Math.floor((now - updatedAt) / MS_PER_MINUTE))
  if (minutes < 1) return t('artifacts.updatedNow')
  if (minutes < MINUTES_PER_HOUR) return t('artifacts.updatedMinutes', { count: minutes })
  const hours = Math.floor(minutes / MINUTES_PER_HOUR)
  if (hours < HOURS_PER_DAY) return t('artifacts.updatedHours', { count: hours })
  return t('artifacts.updatedDays', { count: Math.floor(hours / HOURS_PER_DAY) })
}

const PLURAL_KINDS = new Set(['documento', 'especificacao', 'checklist', 'arquitetura', 'decisao', 'prototipo', 'link'])

export function kindTabLabel(kind: string, label: string): string {
  return PLURAL_KINDS.has(kind) ? t(`artifacts.kindPlural.${kind}`) : label
}

const HEADING_LINE = /^#{1,6}\s/
const INLINE_HEADING = /(^|\s)#{1,6}\s+/g
const LIST_MARKER = /^(?:[-*+]|\d+\.)\s+/
const EMPHASIS = /\*\*|__/g
const CODE_TICKS = /`+/g
const SPACES = /\s+/g

// Só "**", "__" e crases saem: um "_" sozinho costuma ser parte de identificador (run_turns).
export function plainSummary(text: string): string {
  const lines = text.split('\n').map((line) => line.trim()).filter(Boolean)
  const body = lines.length > 1 ? lines.filter((line) => !HEADING_LINE.test(line)) : lines
  return (body.length > 0 ? body : lines)
    .map((line) => line.replace(LIST_MARKER, ''))
    .join(' ')
    .replace(INLINE_HEADING, '$1')
    .replace(EMPHASIS, '')
    .replace(CODE_TICKS, '')
    .replace(SPACES, ' ')
    .trim()
}

export function groupLabel(id: ArtifactGroupId): string {
  return t(`artifacts.groups.${id}`)
}

export function stateFilterOptions(): readonly { value: StateFilter; label: string }[] {
  return [
    { value: 'todos', label: t('artifacts.states.todos') },
    { value: 'proposta', label: t('artifacts.states.proposta') },
    { value: 'pronto', label: t('artifacts.states.pronto') },
    { value: 'execucao', label: t('artifacts.states.execucao') },
    { value: 'concluido', label: t('artifacts.states.concluido') },
  ]
}

export function layoutOptions(): readonly { value: ArtifactsLayout; label: string }[] {
  return [
    { value: 'grade', label: t('artifacts.layout.grade') },
    { value: 'lista', label: t('artifacts.layout.lista') },
  ]
}
