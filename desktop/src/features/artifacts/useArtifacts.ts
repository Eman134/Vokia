import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { useProjects } from '../projects/useProjects'
import {
  archiveArtifact,
  assignArtifactsGroup,
  createArtifact,
  createArtifactGroup,
  deleteArtifact,
  deleteArtifactGroup,
  fetchArtifact,
  fetchArtifactGroups,
  fetchArtifactKinds,
  fetchArtifacts,
  fetchPlanArtifactById,
  isArtifactConflict,
  PLAN_KIND,
  refreshArtifactLink,
  setArtifactCheck,
  updateArtifact,
  updateArtifactGroup,
  type ArtifactDocument,
  type ArtifactGroup,
  type ArtifactGroupPatch,
  type ArtifactKindInfo,
  type ArtifactPatch,
  type ArtifactSummary,
  type NewArtifactGroupInput,
  type NewArtifactInput,
} from './artifactApi'
import { checklistProgress, type ChecklistProgress } from './artifactChecks'
import { criteriaProgress } from './planProgress'

const CHECKLIST_KIND = 'checklist'

interface CachedProgress extends ChecklistProgress {
  updatedAt: number
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

export const useArtifacts = defineStore('artifacts', () => {
  const kinds = ref<ArtifactKindInfo[]>([])
  const documents = ref<ArtifactSummary[]>([])
  const groups = ref<ArtifactGroup[]>([])
  const planUpdatedAt = ref<Record<string, number>>({})
  const planArchivedAt = ref<Record<string, number | null>>({})
  const current = ref<ArtifactDocument | null>(null)
  const progress = ref<Record<string, CachedProgress>>({})
  const loadedProjectId = ref<number | null>(null)
  const loading = ref(false)
  const opening = ref(false)
  const saving = ref(false)
  const error = ref<string | null>(null)
  const conflict = ref(false)
  const projects = useProjects()
  // loadSeq muda a cada troca de projeto; refreshSeq ordena as releituras da lista dentro do mesmo projeto.
  let loadSeq = 0
  let refreshSeq = 0

  function clear(): void {
    loadSeq += 1
    documents.value = []
    groups.value = []
    planUpdatedAt.value = {}
    planArchivedAt.value = {}
    current.value = null
    progress.value = {}
    loadedProjectId.value = null
    loading.value = false
    opening.value = false
    clearFeedback()
  }

  function clearFeedback(): void {
    error.value = null
    conflict.value = false
  }

  function fail(cause: unknown): void {
    const message = messageOf(cause)
    error.value = message
    conflict.value = isArtifactConflict(message)
  }

  // Os planos continuam vindo do backlog; aqui ficam os documentos livres e só a data de atualização de cada plano.
  async function readList(
    projectId: number,
  ): Promise<{
    documents: ArtifactSummary[]
    plans: Record<string, number>
    planArchived: Record<string, number | null>
    groups: ArtifactGroup[]
  }> {
    const [summaries, loadedGroups] = await Promise.all([fetchArtifacts(projectId), fetchArtifactGroups(projectId)])
    const planSummaries = summaries.filter((summary) => summary.kind === PLAN_KIND)
    return {
      documents: summaries.filter((summary) => summary.kind !== PLAN_KIND),
      plans: Object.fromEntries(planSummaries.map((summary) => [summary.id, summary.updatedAt])),
      planArchived: Object.fromEntries(planSummaries.map((summary) => [summary.id, summary.archivedAt ?? null])),
      groups: loadedGroups,
    }
  }

  // O resumo não traz o corpo; o progresso de checklists e dos critérios de planos vem da leitura do artefato, refeita só quando mudou.
  async function loadProgress(projectId: number, seq: number): Promise<void> {
    const stale = documents.value.filter(
      (summary) => summary.kind === CHECKLIST_KIND && progress.value[summary.id]?.updatedAt !== summary.updatedAt,
    )
    const stalePlans = Object.entries(planUpdatedAt.value).filter(
      ([id, updatedAt]) => progress.value[id]?.updatedAt !== updatedAt,
    )
    const [loadedDocs, loadedPlans] = await Promise.all([
      Promise.all(
        stale.map(async (summary) => {
          try {
            const document = await fetchArtifact(projectId, summary.id)
            return { id: summary.id, value: { ...checklistProgress(document.body), updatedAt: document.updatedAt } }
          } catch {
            return null
          }
        }),
      ),
      Promise.all(
        stalePlans.map(async ([id]) => {
          try {
            const plan = await fetchPlanArtifactById(projectId, id)
            const counts = criteriaProgress(plan.criteria)
            return {
              id,
              value: {
                done: counts?.done ?? 0,
                total: counts?.total ?? 0,
                percent: counts?.percent ?? 0,
                updatedAt: plan.updatedAt,
              },
            }
          } catch {
            return null
          }
        }),
      ),
    ])
    if (seq !== loadSeq) return
    const next = { ...progress.value }
    for (const entry of [...loadedDocs, ...loadedPlans]) if (entry) next[entry.id] = entry.value
    progress.value = next
  }

  async function load(projectId: number): Promise<void> {
    clear()
    const seq = loadSeq
    loading.value = true
    try {
      if (kinds.value.length === 0) kinds.value = await fetchArtifactKinds()
      const list = await readList(projectId)
      if (seq !== loadSeq) return
      documents.value = list.documents
      groups.value = list.groups
      planUpdatedAt.value = list.plans
      planArchivedAt.value = list.planArchived
      loadedProjectId.value = projectId
      await loadProgress(projectId, seq)
    } catch (cause) {
      if (seq === loadSeq) error.value = messageOf(cause)
    } finally {
      if (seq === loadSeq) loading.value = false
    }
  }

  async function refreshList(projectId: number): Promise<void> {
    const generation = loadSeq
    const order = (refreshSeq += 1)
    const list = await readList(projectId)
    if (generation !== loadSeq || order !== refreshSeq || loadedProjectId.value !== projectId) return
    documents.value = list.documents
    groups.value = list.groups
    planUpdatedAt.value = list.plans
    planArchivedAt.value = list.planArchived
    await loadProgress(projectId, generation)
  }

  async function refreshCurrent(projectId: number): Promise<void> {
    const open = current.value
    if (!open) return
    if (!documents.value.some((summary) => summary.id === open.id)) {
      current.value = null
      return
    }
    current.value = await fetchArtifact(projectId, open.id)
  }

  // Outro projeto, CLI ou agente gravou: só recarrega quando o evento é do projeto que está carregado.
  async function reloadIfCurrent(projectId: number): Promise<void> {
    if (loadedProjectId.value !== projectId) return
    try {
      await refreshList(projectId)
      await refreshCurrent(projectId)
    } catch (cause) {
      error.value = messageOf(cause)
    }
  }

  async function openDocument(id: string): Promise<void> {
    const projectId = loadedProjectId.value
    if (projectId === null) return
    opening.value = true
    current.value = null
    try {
      const document = await fetchArtifact(projectId, id)
      if (loadedProjectId.value === projectId) current.value = document
    } catch (cause) {
      error.value = messageOf(cause)
    } finally {
      opening.value = false
    }
  }

  // Gravação feita pela própria tela (ex.: canvas de protótipo): troca o documento no lugar, sem desmontar a vista.
  function replaceCurrent(document: ArtifactDocument): void {
    if (current.value?.id === document.id) current.value = document
  }

  function closeDocument(): void {
    current.value = null
  }

  async function reloadCurrent(): Promise<ArtifactDocument | null> {
    const projectId = loadedProjectId.value
    const open = current.value
    if (projectId === null || !open) return null
    clearFeedback()
    try {
      const document = await fetchArtifact(projectId, open.id)
      current.value = document
      await refreshList(projectId)
      return document
    } catch (cause) {
      fail(cause)
      return null
    }
  }

  // Uma gravação por vez: o duplo clique em "Criar" não gera dois artefatos.
  async function write<T>(action: (projectId: number) => Promise<T>): Promise<T | null> {
    const projectId = loadedProjectId.value
    if (projectId === null || saving.value) return null
    try {
      return await commit(projectId, action)
    } catch (cause) {
      fail(cause)
      return null
    }
  }

  // Lança o erro em vez de publicá-lo em `error`, que a página limpa ao avisar: quem chama mostra o motivo no lugar certo.
  async function commit<T>(projectId: number, action: (projectId: number) => Promise<T>): Promise<T> {
    saving.value = true
    clearFeedback()
    try {
      const result = await action(projectId)
      // A gravação já valeu: falhar aqui levaria a um novo clique em "Criar" e a um artefato duplicado.
      await refreshList(projectId).catch(fail)
      return result
    } finally {
      saving.value = false
    }
  }

  async function create(input: NewArtifactInput): Promise<ArtifactDocument | null> {
    return write((projectId) => createArtifact(projectId, input))
  }

  async function refreshLink(id: string): Promise<void> {
    const document = await write((projectId) => refreshArtifactLink(projectId, id))
    if (document) replaceCurrent(document)
  }

  async function save(id: string, patch: ArtifactPatch): Promise<ArtifactDocument | null> {
    const document = await write((projectId) => updateArtifact(projectId, id, patch))
    if (document && current.value?.id === id) current.value = document
    return document
  }

  async function remove(id: string): Promise<boolean> {
    const wasCurrent = current.value?.id === id
    if (wasCurrent) current.value = null
    const removed = await write(async (projectId) => {
      await deleteArtifact(projectId, id)
      return true
    })
    return removed === true
  }

  async function toggleCheck(id: string, index: number, done: boolean): Promise<void> {
    const document = await write((projectId) => setArtifactCheck(projectId, id, index, done))
    if (document && current.value?.id === id) current.value = document
  }

  async function createGroup(input: NewArtifactGroupInput): Promise<ArtifactGroup | null> {
    return write((projectId) => createArtifactGroup(projectId, input))
  }

  async function updateGroup(id: string, patch: ArtifactGroupPatch): Promise<ArtifactGroup | null> {
    return write((projectId) => updateArtifactGroup(projectId, id, patch))
  }

  async function deleteGroup(id: string): Promise<boolean> {
    const removed = await write(async (projectId) => {
      await deleteArtifactGroup(projectId, id)
      return true
    })
    return removed === true
  }

  async function assignGroup(artifactIds: string[], groupId: string | null): Promise<boolean> {
    const count = await write((projectId) => assignArtifactsGroup(projectId, artifactIds, groupId))
    if (count !== null && current.value && artifactIds.includes(current.value.id)) {
      current.value = { ...current.value, groupId: groupId ?? undefined }
    }
    return count !== null
  }

  watch(
    () => projects.selected?.id,
    (projectId) => {
      if (projectId === undefined) {
        clear()
        return
      }
      void load(projectId)
    },
    { immediate: true },
  )

  async function setArchived(id: string, archived: boolean): Promise<boolean> {
    const projectId = loadedProjectId.value
    if (projectId === null) return false
    saving.value = true
    clearFeedback()
    try {
      await archiveArtifact(projectId, id, archived)
      await refreshList(projectId)
      await refreshCurrent(projectId)
      return true
    } catch (cause) {
      fail(cause)
      return false
    } finally {
      saving.value = false
    }
  }

  return {
    kinds,
    documents,
    groups,
    planUpdatedAt,
    planArchivedAt,
    current,
    progress,
    loading,
    opening,
    saving,
    error,
    conflict,
    loadedProjectId,
    load,
    reloadIfCurrent,
    reloadCurrent,
    openDocument,
    replaceCurrent,
    closeDocument,
    create,
    commit,
    refreshLink,
    save,
    remove,
    setArchived,
    toggleCheck,
    createGroup,
    updateGroup,
    deleteGroup,
    assignGroup,
    clearFeedback,
  }
})

export function registerArtifactEvents(): void {
  onEvent('artifacts-changed', (event) => void useArtifacts().reloadIfCurrent(event.projectId))
  onEvent('backlog-changed', (event) => void useArtifacts().reloadIfCurrent(event.projectId))
}
