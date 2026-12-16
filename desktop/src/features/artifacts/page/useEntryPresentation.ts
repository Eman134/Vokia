import { useI18n } from 'vue-i18n'
import { planArtifactId } from '../artifactApi'
import { planChip, planProgressOrCriteria } from '../planProgress'
import { useArtifacts } from '../useArtifacts'
import type { CatalogEntry } from './catalogEntry'

// Rótulo de tipo, selo de estado e progresso de um item do catálogo, iguais na grade e na lista.
export function useEntryPresentation() {
  const { t } = useI18n()
  const artifacts = useArtifacts()

  function kindLabelOf(kind: string): string {
    return artifacts.kinds.find((info) => info.kind === kind)?.label ?? kind
  }

  function kindOf(entry: CatalogEntry): string {
    return entry.document ? kindLabelOf(entry.document.kind) : t('artifacts.planKindLabel')
  }

  function chipOf(entry: CatalogEntry) {
    return entry.plan ? planChip(entry.plan.state, entry.plan.item.column) : undefined
  }

  function planProgressText(entry: CatalogEntry): string | undefined {
    const plan = entry.plan!
    const progress = planProgressOrCriteria(plan.stages, artifacts.progress[planArtifactId(plan.item.id)], plan.item.criteria)
    if (!progress) return undefined
    const key = progress.kind === 'stages' ? 'artifacts.progressStages' : 'artifacts.progressCriteria'
    return t(key, { done: progress.done, total: progress.total })
  }

  function progressOf(entry: CatalogEntry): string | undefined {
    if (entry.plan) return planProgressText(entry)
    const checklist = entry.document ? artifacts.progress[entry.document.id] : undefined
    return checklist && checklist.total > 0 ? t('artifacts.progressItems', { done: checklist.done, total: checklist.total }) : undefined
  }

  return { kindLabelOf, kindOf, chipOf, progressOf }
}
