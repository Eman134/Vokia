import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { parseProposal } from '../../backlog/planProposal'
import { useBacklog } from '../../backlog/useBacklog'
import { useItemPlan } from '../../backlog/useItemPlan'
import { planArtifactId } from '../artifactApi'
import { kindTabLabel } from '../artifactsCopy'
import { isTemporaryArtifactPath } from '../preview/artifactMedia'
import { stagesOf } from '../planProgress'
import { useArtifacts } from '../useArtifacts'
import { isFileDocument } from './documentSection'
import { DOCUMENT_SOURCE, PLAN_SOURCE, type CatalogEntry, type PlanView } from './catalogEntry'

export const ALL_FILTER = 'todos'
const PLANS_FILTER = 'planos'
export const FILES_FILTER = 'arquivos'
const GENERATING_STATE = 'gerando'
const EMPTY_PROPOSAL = parseProposal('')

// Planos e documentos do projeto e a aba de tipo escolhida (a aba não é salva por projeto).
export function useArtifactCatalog() {
  const { t } = useI18n()
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const artifacts = useArtifacts()
  const filter = ref<string>(ALL_FILTER)

  // Planos ainda sendo escritos (inclusive os importados) entram na grade para não sumirem até o agente responder.
  const plans = computed<PlanView[]>(() =>
    backlog.items.flatMap((item) => {
      const proposal = itemPlan.proposalFor(item)
      const state = itemPlan.stateFor(item)
      return proposal || state === GENERATING_STATE ? [{ item, proposal: proposal ?? EMPTY_PROPOSAL, state, stages: stagesOf(backlog.items, item.id) }] : []
    }),
  )
  // Arquivo temporário (worktree, /tmp) só entra na página depois de salvo.
  const documents = computed(() => artifacts.documents.filter((document) => !isTemporaryArtifactPath(document.filePath)).sort((a, b) => b.updatedAt - a.updatedAt))
  const total = computed(() => plans.value.length + documents.value.length)

  const filterOptions = computed(() => {
    const options = [
      { value: ALL_FILTER, label: `${t('artifacts.all')} ${total.value}` },
      { value: PLANS_FILTER, label: `${t('artifacts.plans')} ${plans.value.length}` },
    ]
    const fileCount = documents.value.filter(isFileDocument).length
    if (fileCount > 0) options.push({ value: FILES_FILTER, label: `${t('artifacts.filesSection')} ${fileCount}` })
    for (const info of artifacts.kinds) {
      const count = documents.value.filter((document) => document.kind === info.kind && !isFileDocument(document)).length
      if (count > 0) options.push({ value: info.kind, label: `${kindTabLabel(info.kind, info.label)} ${count}` })
    }
    return options
  })
  // Um tipo que ficou sem itens some do filtro; se estava selecionado, a tela volta para "Todos".
  watch(filterOptions, (options) => {
    if (!options.some((option) => option.value === filter.value)) filter.value = ALL_FILTER
  })

  const catalog = computed<CatalogEntry[]>(() => [
    ...plans.value.map((plan) => ({
      key: `${PLAN_SOURCE}:${plan.item.id}`,
      id: plan.item.id,
      title: plan.item.title,
      summary: plan.proposal.summary,
      state: plan.state,
      column: plan.item.column,
      updatedAt: artifacts.planUpdatedAt[planArtifactId(plan.item.id)],
      archivedAt: artifacts.planArchivedAt[planArtifactId(plan.item.id)] ?? null,
      plan,
    })),
    ...documents.value.map((document) => ({
      key: `${DOCUMENT_SOURCE}:${document.id}`,
      id: document.id,
      title: document.title,
      summary: document.summary,
      updatedAt: document.updatedAt,
      archivedAt: document.archivedAt ?? null,
      document,
    })),
  ])

  function inTab(entry: CatalogEntry): boolean {
    if (filter.value === ALL_FILTER) return true
    if (filter.value === PLANS_FILTER) return entry.plan !== undefined
    if (filter.value === FILES_FILTER) return entry.document !== undefined && isFileDocument(entry.document)
    return entry.document?.kind === filter.value && !isFileDocument(entry.document)
  }

  return { filter, filterOptions, plans, documents, total, catalog, inTab }
}
