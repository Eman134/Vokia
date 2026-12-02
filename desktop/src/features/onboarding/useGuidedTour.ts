import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import type { AppPage } from '../../shell/railNav'
import { useProjects } from '../projects/useProjects'
import { fetchSettings, GUIDED_TOUR_STATE_SETTING_KEY, saveSetting } from '../settings/settingsApi'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { useFeed } from '../team/useFeed'
import { useRequests } from '../team/useRequests'

export interface TourStep {
  id: string
  page: AppPage
  title: string
  description: string
  firstActionHint: string
  requiresProject?: boolean
  interactiveTest?: boolean
}

export const TOUR_STEPS: readonly TourStep[] = [
  {
    id: 'projetos',
    page: 'projetos',
    get title() {
      return t('onboarding.tour.steps.projetos.title')
    },
    get description() {
      return t('onboarding.tour.steps.projetos.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.projetos.firstActionHint')
    },
  },
  {
    id: 'novo-projeto',
    page: 'novo-projeto',
    get title() {
      return t('onboarding.tour.steps.novoProjeto.title')
    },
    get description() {
      return t('onboarding.tour.steps.novoProjeto.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.novoProjeto.firstActionHint')
    },
  },
  {
    id: 'agentes',
    page: 'agentes',
    get title() {
      return t('onboarding.tour.steps.agentes.title')
    },
    get description() {
      return t('onboarding.tour.steps.agentes.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.agentes.firstActionHint')
    },
  },
  {
    id: 'mapa',
    page: 'mapa',
    get title() {
      return t('onboarding.tour.steps.mapa.title')
    },
    get description() {
      return t('onboarding.tour.steps.mapa.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.mapa.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'teste-fluxo',
    page: 'mapa',
    get title() {
      return t('onboarding.tour.steps.testeFluxo.title')
    },
    get description() {
      return t('onboarding.tour.steps.testeFluxo.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.testeFluxo.firstActionHint')
    },
    requiresProject: true,
    interactiveTest: true,
  },
  {
    id: 'conversas',
    page: 'conversas',
    get title() {
      return t('onboarding.tour.steps.conversas.title')
    },
    get description() {
      return t('onboarding.tour.steps.conversas.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.conversas.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'backlog',
    page: 'backlog',
    get title() {
      return t('onboarding.tour.steps.backlog.title')
    },
    get description() {
      return t('onboarding.tour.steps.backlog.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.backlog.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'canvas',
    page: 'canvas',
    get title() {
      return t('onboarding.tour.steps.canvas.title')
    },
    get description() {
      return t('onboarding.tour.steps.canvas.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.canvas.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'diff',
    page: 'diff',
    get title() {
      return t('onboarding.tour.steps.diff.title')
    },
    get description() {
      return t('onboarding.tour.steps.diff.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.diff.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'memoria',
    page: 'memoria',
    get title() {
      return t('onboarding.tour.steps.memoria.title')
    },
    get description() {
      return t('onboarding.tour.steps.memoria.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.memoria.firstActionHint')
    },
    requiresProject: true,
  },
  {
    id: 'skills',
    page: 'skills',
    get title() {
      return t('onboarding.tour.steps.skills.title')
    },
    get description() {
      return t('onboarding.tour.steps.skills.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.skills.firstActionHint')
    },
  },
  {
    id: 'estatisticas',
    page: 'estatisticas',
    get title() {
      return t('onboarding.tour.steps.estatisticas.title')
    },
    get description() {
      return t('onboarding.tour.steps.estatisticas.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.estatisticas.firstActionHint')
    },
  },
  {
    id: 'config',
    page: 'config',
    get title() {
      return t('onboarding.tour.steps.config.title')
    },
    get description() {
      return t('onboarding.tour.steps.config.description')
    },
    get firstActionHint() {
      return t('onboarding.tour.steps.config.firstActionHint')
    },
  },
]

interface GuidedTourState {
  skippedAll: boolean
  seenPages: string[]
  tourCompleted: boolean
  firstProjectDone: boolean
}

const DEFAULT_STATE: GuidedTourState = {
  skippedAll: false,
  seenPages: [],
  tourCompleted: false,
  firstProjectDone: false,
}

export const useGuidedTour = defineStore('guidedTour', () => {
  const navigation = useNavigation()
  const projects = useProjects()
  const feed = useFeed()
  const requests = useRequests()

  const loaded = ref(false)
  const state = ref<GuidedTourState>({ ...DEFAULT_STATE })
  const tourActive = ref(false)
  const tourIndex = ref(0)
  const dismissedForNow = ref(false)

  const testStatus = ref<'idle' | 'running' | 'done' | 'error'>('idle')
  const testResultText = ref<string | null>(null)
  const testError = ref<string | null>(null)
  const testFeedStartIndex = ref(0)

  const presetPrompt = computed(() => t('onboarding.tour.defaultPresetPrompt'))

  const eligibleSteps = computed(() => {
    const hasProject = projects.selected !== null
    return TOUR_STEPS.filter((step) => {
      if (step.page === 'novo-projeto' && hasProject) return false
      if (step.requiresProject && !hasProject) return false
      return true
    })
  })

  const currentStep = computed<TourStep | null>(() => {
    if (!loaded.value || state.value.skippedAll || state.value.tourCompleted || navigation.page === 'onboarding') return null
    if (tourActive.value) {
      return eligibleSteps.value[tourIndex.value] ?? null
    }
    if (dismissedForNow.value) return null
    if (state.value.seenPages.includes(navigation.page)) return null
    return TOUR_STEPS.find((step) => !step.interactiveTest && step.page === navigation.page) ?? null
  })

  const totalSteps = computed(() => (tourActive.value ? eligibleSteps.value.length : 1))
  const currentStepNumber = computed(() => (tourActive.value ? tourIndex.value + 1 : 1))
  const isGuidedSequence = computed(() => tourActive.value)

  async function persist(): Promise<void> {
    try {
      await saveSetting(GUIDED_TOUR_STATE_SETTING_KEY, JSON.stringify(state.value))
    } catch {
      // Falha silenciosa para não interromper a navegação do usuário.
    }
  }

  function markStepSeen(stepId: string): void {
    if (state.value.seenPages.includes(stepId)) return
    state.value = {
      ...state.value,
      seenPages: [...state.value.seenPages, stepId],
    }
    void persist()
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
        }
      }
    } catch {
      state.value = { ...DEFAULT_STATE }
    } finally {
      loaded.value = true
    }
  }

  function startTour(startAtId?: string): void {
    if (state.value.skippedAll) return
    tourActive.value = true
    dismissedForNow.value = false
    const steps = eligibleSteps.value
    const idx = startAtId ? steps.findIndex((s) => s.id === startAtId || s.page === startAtId) : 0
    tourIndex.value = idx >= 0 ? idx : 0
    const target = steps[tourIndex.value]
    if (target && navigation.page !== target.page) {
      navigation.goTo(target.page)
    }
  }

  function onFirstProjectCreated(): void {
    if (state.value.firstProjectDone) return
    state.value = { ...state.value, firstProjectDone: true }
    void persist()
    if (!state.value.skippedAll && !state.value.tourCompleted) {
      startTour('agentes')
    }
  }

  function nextStep(): void {
    const active = currentStep.value
    if (active) markStepSeen(active.id)
    if (!tourActive.value) {
      dismissedForNow.value = false
      return
    }
    const nextIdx = tourIndex.value + 1
    if (nextIdx >= eligibleSteps.value.length) {
      tourActive.value = false
      state.value = { ...state.value, tourCompleted: true }
      void persist()
      return
    }
    tourIndex.value = nextIdx
    const next = eligibleSteps.value[nextIdx]
    if (next && navigation.page !== next.page) {
      navigation.goTo(next.page)
    }
  }

  function prevStep(): void {
    if (!tourActive.value || tourIndex.value <= 0) return
    tourIndex.value -= 1
    const prev = eligibleSteps.value[tourIndex.value]
    if (prev && navigation.page !== prev.page) {
      navigation.goTo(prev.page)
    }
  }

  function skipCurrent(): void {
    const active = currentStep.value
    if (active) markStepSeen(active.id)
    if (tourActive.value) {
      nextStep()
    } else {
      dismissedForNow.value = true
    }
  }

  function skipAll(): void {
    tourActive.value = false
    dismissedForNow.value = true
    state.value = {
      ...state.value,
      skippedAll: true,
      tourCompleted: true,
    }
    void persist()
  }

  function resetTour(): void {
    tourActive.value = false
    tourIndex.value = 0
    dismissedForNow.value = false
    state.value = { ...DEFAULT_STATE }
    void persist()
  }

  async function runTestPrompt(): Promise<void> {
    if (testStatus.value === 'running') return
    if (projects.selected === null) {
      testStatus.value = 'error'
      testError.value = t('onboarding.tour.selectProjectError')
      return
    }
    testStatus.value = 'running'
    testResultText.value = null
    testError.value = null
    testFeedStartIndex.value = feed.feed.length

    const sent = await requests.send(presetPrompt.value, DEFAULT_RECIPIENT)
    if (!sent) {
      testStatus.value = 'error'
      testError.value = t('onboarding.tour.sendTestError')
    }
  }

  watch(
    () => feed.feed.length,
    (len) => {
      if (testStatus.value !== 'running') return
      const slice = feed.feed.slice(testFeedStartIndex.value, len)
      for (let i = slice.length - 1; i >= 0; i -= 1) {
        const entry = slice[i]
        if (!entry) continue
        if (entry.type === 'message' && entry.from !== 'user' && entry.text.trim() !== '') {
          testResultText.value = entry.text
          testStatus.value = 'done'
          return
        }
        if (entry.type === 'error') {
          testError.value = entry.message
          testStatus.value = 'error'
          return
        }
      }
    },
  )

  watch(
    () => navigation.page,
    () => {
      dismissedForNow.value = false
    },
  )

  return {
    loaded,
    state,
    currentStep,
    totalSteps,
    currentStepNumber,
    isGuidedSequence,
    presetPrompt,
    testStatus,
    testResultText,
    testError,
    start,
    startTour,
    onFirstProjectCreated,
    nextStep,
    prevStep,
    skipCurrent,
    skipAll,
    resetTour,
    runTestPrompt,
  }
})
