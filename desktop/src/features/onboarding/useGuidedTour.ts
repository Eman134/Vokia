import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useNavigation } from '../../shell/useNavigation'
import { useProjects } from '../projects/useProjects'
import { fetchSettings, GUIDED_TOUR_STATE_SETTING_KEY, saveSetting } from '../settings/settingsApi'
import { FIRST_PROJECT_STEP_ID, SECOND_PROJECT_STEPS, TOUR_STEPS, type TourStep } from './tourSteps'

interface GuidedTourState {
  skippedAll: boolean
  // Ids das etapas já vistas; o nome do campo é o que está gravado nas instalações existentes.
  seenPages: string[]
  tourCompleted: boolean
  firstProjectDone: boolean
  secondProjectDone: boolean
}

const DEFAULT_STATE: GuidedTourState = {
  skippedAll: false,
  seenPages: [],
  tourCompleted: false,
  firstProjectDone: false,
  secondProjectDone: false,
}

export const useGuidedTour = defineStore('guidedTour', () => {
  const navigation = useNavigation()
  const projects = useProjects()

  const loaded = ref(false)
  const state = ref<GuidedTourState>({ ...DEFAULT_STATE })
  const isGuidedSequence = ref(false)
  const isSecondProjectSequence = ref(false)
  const activeStepId = ref<string | null>(null)

  const availableSteps = computed(() => {
    const available = projects.selected === null ? 'no-project' : 'project'
    return TOUR_STEPS.filter((step) => step.needs === undefined || step.needs === available)
  })
  const sequence = computed(() => availableSteps.value.filter((step) => !step.hintOnly))
  const activeSequence = computed(() => (isSecondProjectSequence.value ? SECOND_PROJECT_STEPS : sequence.value))
  const activeIndex = computed(() => activeSequence.value.findIndex((step) => step.id === activeStepId.value))

  const currentStep = computed<TourStep | null>(() => {
    if (!loaded.value || state.value.skippedAll || navigation.page === 'onboarding') return null
    if (isSecondProjectSequence.value) return activeSequence.value[activeIndex.value] ?? null
    if (state.value.tourCompleted) return null
    if (isGuidedSequence.value) return sequence.value[activeIndex.value] ?? null
    // Uma tela pode ter várias dicas: vistas as primeiras, vêm as seguintes.
    return availableSteps.value.find((step) => isHere(step) && !state.value.seenPages.includes(step.id)) ?? null
  })
  const totalSteps = computed(() => activeSequence.value.length)
  const currentStepNumber = computed(() => activeIndex.value + 1)
  const isLastStep = computed(() => activeIndex.value === activeSequence.value.length - 1)

  function isHere({ place }: TourStep): boolean {
    return place !== null && navigation.page === place.page && (place.page !== 'work-hub' || navigation.workView.kind === place.view)
  }

  async function persist(): Promise<void> {
    try {
      await saveSetting(GUIDED_TOUR_STATE_SETTING_KEY, JSON.stringify(state.value))
    } catch {
      // Falha silenciosa para não interromper a navegação do usuário.
    }
  }

  function patchState(changes: Partial<GuidedTourState>): void {
    state.value = { ...state.value, ...changes }
    void persist()
  }

  function markStepSeen(stepId: string): void {
    if (!state.value.seenPages.includes(stepId)) patchState({ seenPages: [...state.value.seenPages, stepId] })
  }

  async function start(): Promise<void> {
    if (loaded.value) return
    try {
      const settings = await fetchSettings()
      const raw = settings[GUIDED_TOUR_STATE_SETTING_KEY]
      if (raw) {
        const parsed = JSON.parse(raw) as Partial<GuidedTourState>
        state.value = {
          skippedAll: Boolean(parsed.skippedAll),
          seenPages: Array.isArray(parsed.seenPages) ? parsed.seenPages.map(String) : [],
          tourCompleted: Boolean(parsed.tourCompleted),
          firstProjectDone: Boolean(parsed.firstProjectDone),
          secondProjectDone: Boolean(parsed.secondProjectDone),
        }
      }
    } catch {
      state.value = { ...DEFAULT_STATE }
    } finally {
      loaded.value = true
    }
  }

  function showStep(step: TourStep): void {
    activeStepId.value = step.id
    if (step.place === null || isHere(step)) return
    if (step.place.page !== 'work-hub') navigation.goTo(step.place.page)
    else if (step.place.view === 'home') navigation.openHome()
    else navigation.openConversation()
  }

  function startTour(startAtId?: string): void {
    if (state.value.skippedAll || state.value.tourCompleted) return
    const first = sequence.value.find((step) => step.id === startAtId) ?? sequence.value[0]
    if (!first) return
    isGuidedSequence.value = true
    showStep(first)
  }

  function onFirstProjectCreated(): void {
    if (state.value.firstProjectDone) return
    patchState({ firstProjectDone: true })
    startTour(FIRST_PROJECT_STEP_ID)
  }

  function onSecondProjectCreated(): void {
    if (state.value.secondProjectDone || state.value.skippedAll) return
    patchState({ secondProjectDone: true })
    isSecondProjectSequence.value = true
    isGuidedSequence.value = true
    activeStepId.value = SECOND_PROJECT_STEPS[0]!.id
  }

  function stopTour(): void {
    isGuidedSequence.value = false
    isSecondProjectSequence.value = false
    activeStepId.value = null
  }

  function nextStep(): void {
    if (currentStep.value) markStepSeen(currentStep.value.id)
    if (!isGuidedSequence.value) return
    const next = activeSequence.value[activeIndex.value + 1]
    if (next) {
      showStep(next)
      return
    }
    const wasSecondProject = isSecondProjectSequence.value
    stopTour()
    // Sem projeto só metade do tour existe: o restante começa quando o primeiro for criado.
    if (!wasSecondProject && projects.selected !== null) patchState({ tourCompleted: true })
  }

  function prevStep(): void {
    const previous = activeSequence.value[activeIndex.value - 1]
    if (previous) showStep(previous)
  }

  function skipAll(): void {
    stopTour()
    patchState({ skippedAll: true, tourCompleted: true })
  }

  function resetTour(): void {
    stopTour()
    state.value = { ...DEFAULT_STATE }
    void persist()
  }

  // Quem abre a próxima tela por conta própria avança o tour, em vez de ficar com o cartão da tela anterior.
  function followNavigation(): void {
    const active = sequence.value[activeIndex.value]
    if (!isGuidedSequence.value || isSecondProjectSequence.value || (active && isHere(active))) return
    const target = sequence.value.slice(activeIndex.value + 1).find(isHere) ?? sequence.value.find(isHere)
    if (!target) return
    if (active) markStepSeen(active.id)
    activeStepId.value = target.id
  }

  watch([() => navigation.page, () => navigation.workView.kind], followNavigation)

  return {
    loaded,
    state,
    currentStep,
    totalSteps,
    currentStepNumber,
    isLastStep,
    isGuidedSequence,
    start,
    startTour,
    onFirstProjectCreated,
    onSecondProjectCreated,
    nextStep,
    prevStep,
    skipAll,
    resetTour,
  }
})
