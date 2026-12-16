import { computed, ref, watch, type ComputedRef, type Ref } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { useProjects } from '../../projects/useProjects'
import { useArtifacts } from '../useArtifacts'
import { DOCUMENT_SOURCE, PLAN_SOURCE, type CatalogEntry, type OpenedArtifact, type PlanView } from './catalogEntry'

// Qual plano ou documento está aberto: vem da lista ou de outra página (via navegação pendente).
export function useOpenedArtifact(plans: ComputedRef<PlanView[]>, groupFilter: Ref<string>) {
  const navigation = useNavigation()
  const artifacts = useArtifacts()
  const projects = useProjects()

  const pendingPlanId = navigation.takePendingPlanId()
  const pendingDocId = navigation.takePendingArtifactDocumentId()
  const pendingGroupId = navigation.takePendingArtifactGroupId()
  if (pendingGroupId !== null) groupFilter.value = pendingGroupId
  const opened = ref<OpenedArtifact | null>(
    pendingPlanId !== null ? { source: PLAN_SOURCE, id: pendingPlanId } : pendingDocId !== null ? { source: DOCUMENT_SOURCE, id: pendingDocId } : null,
  )
  if (pendingDocId !== null && artifacts.loadedProjectId !== null) void artifacts.openDocument(pendingDocId)

  const openedPlan = computed(() => (opened.value?.source === PLAN_SOURCE ? plans.value.find((plan) => plan.item.id === opened.value?.id) : undefined))
  const viewingDocument = computed(() => opened.value?.source === DOCUMENT_SOURCE)
  const openedDocument = computed(() => (viewingDocument.value && artifacts.current?.id === opened.value?.id ? artifacts.current : null))

  function openPlan(id: string): void {
    artifacts.closeDocument()
    opened.value = { source: PLAN_SOURCE, id }
  }

  function openDocument(id: string): void {
    opened.value = { source: DOCUMENT_SOURCE, id }
    void artifacts.openDocument(id)
  }

  function openEntry(entry: CatalogEntry): void {
    if (entry.plan) opened.value = { source: PLAN_SOURCE, id: entry.plan.item.id }
    else if (entry.document) openDocument(entry.document.id)
  }

  function back(): void {
    artifacts.closeDocument()
    opened.value = null
  }

  function isOpen(...ids: string[]): boolean {
    return opened.value !== null && ids.includes(opened.value.id)
  }

  watch(
    () => navigation.pendingArtifactPlanId,
    (nextId) => {
      if (nextId === null) return
      const id = navigation.takePendingPlanId()
      opened.value = id === null ? null : { source: PLAN_SOURCE, id }
    },
  )
  watch(
    () => navigation.pendingArtifactDocumentId,
    (nextId) => {
      const id = nextId === null ? null : navigation.takePendingArtifactDocumentId()
      if (id !== null) openDocument(id)
    },
  )
  watch(
    () => navigation.pendingArtifactGroupId,
    (nextId) => {
      const id = nextId === null ? null : navigation.takePendingArtifactGroupId()
      if (id === null) return
      back()
      groupFilter.value = id
    },
  )
  watch(
    () => artifacts.loadedProjectId,
    (projectId) => {
      if (projectId !== null && viewingDocument.value && opened.value && artifacts.current?.id !== opened.value.id) void artifacts.openDocument(opened.value.id)
    },
  )
  // O documento aberto sumiu (excluído por outro lado): volta para a lista em vez de ficar numa tela vazia.
  watch(
    () => artifacts.current,
    (current) => {
      if (viewingDocument.value && current === null && !artifacts.opening && !artifacts.error) back()
    },
  )
  watch(
    () => projects.selected?.id,
    () => (opened.value = null),
  )

  return { opened, openedPlan, openedDocument, viewingDocument, openPlan, openDocument, openEntry, back, isOpen }
}
