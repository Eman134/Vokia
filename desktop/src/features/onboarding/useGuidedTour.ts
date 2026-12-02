import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { i18n } from '../../i18n'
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
    title: 'Seus projetos',
    description: 'Centralize seus repositórios e pastas de trabalho. Aqui você cria, fixa e alterna entre projetos.',
    firstActionHint: 'Primeira ação: clique em "+ Novo projeto" para conectar uma pasta ou repositório GitHub.',
  },
  {
    id: 'novo-projeto',
    page: 'novo-projeto',
    title: 'Criar primeiro projeto',
    description: 'Escolha uma pasta local ou conecte um repositório GitHub para os agentes trabalharem.',
    firstActionHint: 'Primeira ação: selecione a origem, dê um nome e conclua a criação.',
  },
  {
    id: 'agentes',
    page: 'agentes',
    title: '1. Configurar os agentes',
    description: 'Ajuste o modelo, instruções, permissões, habilidades e opções avançadas de cada agente do elenco.',
    firstActionHint: 'Primeira ação: clique em um agente para revisar o modelo e as instruções do papel.',
  },
  {
    id: 'mapa',
    page: 'mapa',
    title: '2. Criar times e fazer o fluxo',
    description: 'Organize seus times, posicione os agentes no diagrama, defina o líder e conecte as etapas do fluxo.',
    firstActionHint: 'Primeira ação: clique em um agente no diagrama e escolha "Configurar" para ajustar instâncias.',
    requiresProject: true,
  },
  {
    id: 'teste-fluxo',
    page: 'mapa',
    title: '3. Testar criação de time e fluxo',
    description: 'Execute um pedido pronto para pedir ao orquestrador que monte um time e configure o fluxo automaticamente.',
    firstActionHint: 'Clique em "Executar" abaixo para rodar o teste e ver o resultado em tempo real.',
    requiresProject: true,
    interactiveTest: true,
  },
  {
    id: 'conversas',
    page: 'conversas',
    title: '4. Iniciar um pedido',
    description: 'Converse com o orquestrador, acompanhe delegações em paralelo e veja cada etapa executada.',
    firstActionHint: 'Primeira ação: envie um pedido na barra inferior ou use @ para chamar um agente específico.',
    requiresProject: true,
  },
  {
    id: 'backlog',
    page: 'backlog',
    title: '5. Backlog e execução',
    description: 'Organize cards em colunas (Backlog, Ready, In progress, In review, Done) e acompanhe critérios.',
    firstActionHint: 'Primeira ação: crie um card ou mova uma tarefa para iniciar o fluxo dos agentes.',
    requiresProject: true,
  },
  {
    id: 'canvas',
    page: 'canvas',
    title: '6. Artefatos',
    description: 'Consulte planos técnicos, especificações e arquivos gerados pelos agentes em um só lugar.',
    firstActionHint: 'Primeira ação: abra um plano ou documento criado durante uma tarefa.',
    requiresProject: true,
  },
  {
    id: 'diff',
    page: 'diff',
    title: '7. Revisão de código (Diff)',
    description: 'Revise as alterações de arquivos produzidas pelos agentes antes de aprovar ou commitar.',
    firstActionHint: 'Primeira ação: selecione um arquivo modificado para inspecionar o diff.',
    requiresProject: true,
  },
  {
    id: 'memoria',
    page: 'memoria',
    title: '8. Memória do projeto',
    description: 'Veja fatos, decisões e aprendizados duráveis que o time registra entre conversas.',
    firstActionHint: 'Primeira ação: explore as memórias salvas ou remova itens desatualizados.',
    requiresProject: true,
  },
  {
    id: 'skills',
    page: 'skills',
    title: '9. Habilidades (Skills)',
    description: 'Crie e gerencie habilidades reutilizáveis para orientar o comportamento dos agentes.',
    firstActionHint: 'Primeira ação: crie uma skill e atribua aos agentes que devem segui-la.',
  },
  {
    id: 'estatisticas',
    page: 'estatisticas',
    title: '10. Estatísticas e uso',
    description: 'Acompanhe o consumo dos provedores, janelas de limite e histórico de uso do time.',
    firstActionHint: 'Primeira ação: confira o ritmo de uso do provedor principal.',
  },
  {
    id: 'config',
    page: 'config',
    title: '11. Configurações',
    description: 'Ajuste tema, idioma, provedores de IA, notificações e momentos como a Festa.',
    firstActionHint: 'Primeira ação: revise as preferências de Momentos e notificações.',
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

  const presetPrompt = computed(() => {
    const locale = String(i18n.global.locale.value || 'pt-BR').toLowerCase()
    if (locale.startsWith('en')) {
      return 'Create a team for this project with the available agents and configure a complete orchestration flow between them.'
    }
    return 'Crie um time para este projeto com os agentes disponíveis e configure um fluxo de orquestração completo entre eles.'
  })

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
      testError.value = 'Selecione ou crie um projeto antes de executar o teste.'
      return
    }
    testStatus.value = 'running'
    testResultText.value = null
    testError.value = null
    testFeedStartIndex.value = feed.feed.length

    const sent = await requests.send(presetPrompt.value, DEFAULT_RECIPIENT)
    if (!sent) {
      testStatus.value = 'error'
      testError.value = 'Não foi possível enviar o pedido de teste.'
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
