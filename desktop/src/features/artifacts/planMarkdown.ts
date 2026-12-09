import { t } from '../../i18n'
import { STATE_CHIP } from '../backlog/backlogLabels'
import type { BacklogItem, BacklogState } from '../backlog/backlogTypes'
import type { ParsedProposal } from '../backlog/planProposal'
import type { ArtifactCriterion } from './artifactApi'
import { planStages, type PlanStageView } from './planDocument'

export const PLAN_BLOCK_LANGUAGE = 'vokia-plano'
const FENCE_CHAR = '`'
const MIN_FENCE_LENGTH = 4
const BACKTICK_RUNS = /`+/g
const FENCE_LINE = /^(`{3,})\s*(\S*)\s*$/
const TITLE_LINE = /^#\s+(.+?)\s*#*\s*$/
const FILE_EXTENSION = /\.[^./\\]+$/
const PLAN_FILE_PREFIX = 'plano-'
const PLAN_FILE_EXTENSION = '.md'
const SLUG_MAX_LENGTH = 60
const DIACRITICS = /[̀-ͯ]/g
const NON_SLUG_CHARS = /[^a-z0-9]+/g
const EDGE_DASHES = /^-+|-+$/g
// Caracteres que o Windows recusa em nome de arquivo.
const WINDOWS_INVALID_CHARS = /[<>:"/\\|?*\u0000-\u001f]/g
const LINE_SEPARATOR = '\n'
const LIST_JOINER = ', '
const LABEL_JOINER = ' · '

export interface PlanMarkdownInput {
  item: BacklogItem
  proposal: ParsedProposal
  rawText: string
  stages: readonly BacklogItem[]
  criteria: readonly ArtifactCriterion[]
  state: BacklogState
}

function bullets(values: readonly string[], indent = ''): string[] {
  return values.map((value) => `${indent}- ${value}`)
}

function field(label: string, value: string): string[] {
  return value ? [`- ${label}: ${value}`] : []
}

function listField(label: string, values: readonly string[], numbered = false): string[] {
  if (values.length === 0) return []
  const items = numbered ? values.map((value, index) => `  ${index + 1}. ${value}`) : bullets(values, '  ')
  return [`- ${label}:`, ...items]
}

// Mesma ordem e rótulos da página do plano e do brief de delegação: quem, 4W, tarefa, pronto quando, limites.
function stageLines(stage: PlanStageView): string[] {
  const who = [stage.who, stage.model].filter(Boolean).join(LABEL_JOINER)
  return [
    '',
    `### ${stage.n}. ${stage.title}`,
    '',
    ...field(t('artifacts.planStage.who'), who),
    `- ${t('artifacts.planMarkdown.status')}: ${stage.status.label}`,
    ...field(t('artifacts.planStage.what'), stage.what),
    ...field(t('artifacts.planStage.why'), stage.why),
    ...field(t('artifacts.planStage.where'), stage.where.join(LIST_JOINER)),
    ...field(t('artifacts.planStage.when'), stage.when),
    ...listField(t('artifacts.planStage.task'), stage.tasks),
    ...listField(t('artifacts.planStage.steps'), stage.steps, true),
    ...listField(t('artifacts.planStage.done'), stage.done),
    ...listField(t('artifacts.planStage.limits'), stage.limits),
  ]
}

// A cerca precisa ser mais longa que qualquer sequência de crases do conteúdo, senão o bloco fecha no meio.
function fenceFor(content: string): string {
  const longest = Math.max(0, ...(content.match(BACKTICK_RUNS) ?? []).map((run) => run.length))
  return FENCE_CHAR.repeat(Math.max(MIN_FENCE_LENGTH, longest + 1))
}

export function planToMarkdown({ item, proposal, rawText, stages, criteria, state }: PlanMarkdownInput): string {
  const estimate = proposal.estimate || item.estimate
  const header = [`${t('artifacts.planMarkdown.card')}: ${item.id}`, `${t('artifacts.planMarkdown.state')}: ${STATE_CHIP[state]}`]
  if (estimate) header.push(`${t('artifacts.planMarkdown.estimate')}: ${estimate}`)

  const lines = [`# ${item.title}`, '', header.join(LABEL_JOINER)]
  if (proposal.summary) lines.push('', proposal.summary)
  const stageViews = planStages(item, proposal, stages)
  if (stageViews.length) {
    lines.push('', `## ${t('artifacts.planMarkdown.stagesHeading')}`)
    stageViews.forEach((stage) => lines.push(...stageLines(stage)))
  }
  if (criteria.length) {
    lines.push('', `## ${t('artifacts.planMarkdown.criteriaHeading')}`, '', ...criteria.map((criterion) => `- [${criterion.done ? 'x' : ' '}] ${criterion.text}`))
  }
  if (proposal.risk) lines.push('', `## ${t('artifacts.planMarkdown.risksHeading')}`, '', `- ${proposal.risk}`)
  if (proposal.tags.length) lines.push('', `${t('artifacts.planMarkdown.tags')}: ${proposal.tags.join(LIST_JOINER)}`)

  const content = rawText.trim()
  const fence = fenceFor(content)
  lines.push('', `${fence}${PLAN_BLOCK_LANGUAGE}`, content, fence, '')
  return lines.join(LINE_SEPARATOR)
}

export function extractPlanBlock(text: string): string | undefined {
  const lines = text.replace(/\r\n?/g, LINE_SEPARATOR).split(LINE_SEPARATOR)
  const start = lines.findIndex((line) => {
    const fence = FENCE_LINE.exec(line.trim())
    return fence !== null && fence[2] === PLAN_BLOCK_LANGUAGE
  })
  if (start === -1) return undefined
  const openLength = FENCE_LINE.exec(lines[start].trim())![1].length
  const body: string[] = []
  for (const line of lines.slice(start + 1)) {
    const fence = FENCE_LINE.exec(line.trim())
    if (fence && fence[2] === '' && fence[1].length >= openLength) {
      const block = body.join(LINE_SEPARATOR).trim()
      return block === '' ? undefined : block
    }
    body.push(line)
  }
  return undefined
}

export function titleFromText(text: string, fileName: string): string {
  for (const line of text.replace(/\r\n?/g, LINE_SEPARATOR).split(LINE_SEPARATOR)) {
    const title = TITLE_LINE.exec(line.trim())?.[1]
    if (title) return title
  }
  return fileName.replace(FILE_EXTENSION, '').trim()
}

function slugOf(text: string): string {
  return text
    .normalize('NFD')
    .replace(DIACRITICS, '')
    .toLowerCase()
    .replace(NON_SLUG_CHARS, '-')
    .slice(0, SLUG_MAX_LENGTH)
    .replace(EDGE_DASHES, '')
}

export function planFileName(item: BacklogItem): string {
  const card = item.id.replace(WINDOWS_INVALID_CHARS, '-')
  const slug = slugOf(item.title)
  return `${PLAN_FILE_PREFIX}${card}${slug ? `-${slug}` : ''}${PLAN_FILE_EXTENSION}`
}
