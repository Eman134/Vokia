import { computed, onUnmounted, ref, watch } from 'vue'
import { useFeed } from '../../team/useFeed'
import { useRoster } from '../../team/useRoster'
import { configChanges, flowSourceFrom, toTeamFlowDraft, validationInputOf } from '../flowSync'
import { validateFlow } from '../flowValidation'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowProblem } from '../orchestrationTypes'
import type { FlowDraft } from '../useFlowDraft'
import { useOrchestration } from '../useOrchestration'

const SAVED_FEEDBACK_MS = 2500

// Validação local, gravação do fluxo no backend e descarte do rascunho.
export function useFlowSave(draft: FlowDraft, teamId: string, onDiscard: () => void) {
  const orchestration = useOrchestration()
  const roster = useRoster()
  const feed = useFeed()
  const saving = ref(false)
  const justSaved = ref(false)
  let savedTimer: ReturnType<typeof setTimeout> | null = null
  const snapshot = computed(() => orchestration.snapshot)

  // Validação local (mesmas regras V1 a V7 do backend): pinta início, fim e nós e trava o Salvar fluxo.
  const problems = computed(() => validateFlow(validationInputOf(draft), (id) => roster.nameOf(id)))
  // Recusa do backend mostra a lista dele até o desenho mudar.
  const refusedProblems = ref<FlowProblem[]>([])
  const shownProblems = computed(() => (refusedProblems.value.length > 0 ? refusedProblems.value : problems.value))
  // Cada caixinha do fluxo com problema recebe as mensagens dele (V1 a V7, do backend ou da validação local).
  const problemMessages = computed(() => {
    const byNode = new Map<string, string[]>()
    for (const problem of shownProblems.value) {
      if (problem.node !== null) byNode.set(problem.node, [...(byNode.get(problem.node) ?? []), problem.message])
    }
    return byNode
  })
  const canSave = computed(() => draft.dirty.value && problems.value.length === 0 && !saving.value && snapshot.value !== null)

  watch(problems, () => {
    refusedProblems.value = []
  })

  watch(
    () => draft.dirty.value,
    (dirty) => {
      if (dirty) justSaved.value = false
    },
  )

  onUnmounted(() => {
    if (savedTimer !== null) clearTimeout(savedTimer)
  })

  function markJustSaved(): void {
    justSaved.value = true
    if (savedTimer !== null) clearTimeout(savedTimer)
    savedTimer = setTimeout(() => {
      justSaved.value = false
      savedTimer = null
    }, SAVED_FEEDBACK_MS)
  }

  // As configurações dos agentes que mudaram são regravadas depois que a estrutura foi aceita.
  async function saveConfigs(): Promise<boolean> {
    const saved = orchestration.snapshot
    const changes = saved === null ? [] : configChanges(draft, saved, teamId)
    for (const change of changes) {
      if (!(await orchestration.placeAgent(change))) return false
    }
    return true
  }

  async function save(): Promise<void> {
    const current = snapshot.value
    if (current === null || !canSave.value) return
    const flow = toTeamFlowDraft(draft, current, teamId)
    if (flow === null) {
      feed.feed.push({ type: 'error', message: VIEW_COPY.noLayer })
      return
    }
    saving.value = true
    try {
      const result = await orchestration.saveFlow(teamId, flow)
      if (!result.saved) refusedProblems.value = result.problems
      else if (await saveConfigs()) {
        draft.markSaved()
        markJustSaved()
      }
    } finally {
      saving.value = false
    }
  }

  function discard(): void {
    const current = snapshot.value
    if (!current || !draft.dirty.value || saving.value) return
    onDiscard()
    refusedProblems.value = []
    justSaved.value = false
    draft.load(flowSourceFrom(current, teamId))
  }

  return { snapshot, saving, justSaved, canSave, shownProblems, problemMessages, save, discard }
}

export type FlowSave = ReturnType<typeof useFlowSave>
