import { i18n, t } from '../../i18n'
import { FLOW_STATE_LABEL, MICRO_STATUS_BADGE } from '../backlog/backlogLabels'
import { isUnassigned, type BacklogItem, type ScriptBlock } from '../backlog/backlogTypes'
import { flowDetails, type StageFlow } from '../backlog/planBreakdown'
import { splitTasks, type ParsedProposal } from '../backlog/planProposal'
import { matchStages, stageChip } from './planProgress'

const NUMBER_JOINER = ', '
const EMPTY_SCRIPT: ScriptBlock = { context: '', files: [], steps: [], done: [], limits: [] }

export interface PlanStageView {
  key: string
  n: number
  title: string
  card?: BacklogItem
  // Etapa que vem de um #lote do plano: só ela tem 4W e pode ser editada pela página.
  fromPlan: boolean
  who?: string
  model?: string
  status: ReturnType<typeof stageChip>
  layer?: string
  what: string
  why: string
  where: readonly string[]
  when: string
  tasks: readonly string[]
  steps: readonly string[]
  done: readonly string[]
  limits: readonly string[]
}

// Sem `apos:` a etapa espera a anterior; `apos:0` (lista vazia) começa junto da primeira.
export function whenLabel(n: number, after: readonly number[] | undefined): string {
  if (n === 1 || after?.length === 0) return t('artifacts.planStage.whenStart')
  if (after === undefined) return t('artifacts.planStage.whenPrevious')
  return i18n.global.t('artifacts.planStage.whenAfter', { stages: after.join(NUMBER_JOINER) }, after.length)
}

// "voce" é o dono padrão de card sem responsável, não alguém que assume a etapa.
function ownerOf(card: BacklogItem | undefined): string | undefined {
  return card && !isUnassigned(card) ? card.who.trim() : undefined
}

function statusOf(card: BacklogItem | undefined, flow: StageFlow | undefined): Pick<PlanStageView, 'status' | 'layer'> {
  if (!card) return { status: { label: t('artifacts.planMarkdown.proposedStatus'), status: 'backlog' } }
  const chip = stageChip(card)
  const details = flowDetails(card.id, 'pronto', flow)
  if (details.flowState === undefined) return { status: chip }
  return {
    status: { label: FLOW_STATE_LABEL[details.flowState], status: MICRO_STATUS_BADGE[details.status] },
    ...(details.layer ? { layer: details.layer } : {}),
  }
}

// O casamento etapa/card segue matchStages (título primeiro, posição depois), como o backend.
// Card filho sem lote no plano (etapa removida depois de iniciada, filho criado à mão) continua listado, só com o que o card sabe.
export function planStages(
  item: BacklogItem,
  proposal: ParsedProposal,
  stages: readonly BacklogItem[],
  flow?: StageFlow,
): PlanStageView[] {
  const cards = matchStages(item.id, stages, proposal.lots.map((lot) => lot.title))
  const views = proposal.lots.map((lot, index): PlanStageView => {
    const card = cards[index]
    const script = lot.script?.block ?? EMPTY_SCRIPT
    const who = ownerOf(card) || lot.script?.who
    return {
      key: card?.id ?? `${lot.n}`,
      n: lot.n,
      title: lot.title,
      ...(card ? { card } : {}),
      fromPlan: true,
      ...(who ? { who } : {}),
      ...(lot.script?.model ? { model: lot.script.model } : {}),
      ...statusOf(card, flow),
      what: lot.meta,
      why: script.context,
      where: script.files,
      when: whenLabel(lot.n, lot.script?.after),
      tasks: splitTasks(lot.tasks),
      steps: script.steps,
      done: script.done,
      limits: script.limits,
    }
  })
  const matched = new Set(cards.flatMap((card) => card?.id ?? []))
  const orphans = stages.filter((stage) => !matched.has(stage.id))
  return [
    ...views,
    ...orphans.map((card, index): PlanStageView => ({
      key: card.id,
      n: views.length + index + 1,
      title: card.title,
      card,
      fromPlan: false,
      ...(ownerOf(card) ? { who: ownerOf(card) } : {}),
      ...statusOf(card, flow),
      what: card.description ?? '',
      why: '',
      where: [],
      when: '',
      tasks: [],
      steps: [],
      done: [],
      limits: [],
    })),
  ]
}
