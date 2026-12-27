import type { AppPage } from '../../shell/railNav'
import type { WorkView } from '../../shell/useNavigation'

export type TourCardSide = 'right' | 'left' | 'below' | 'above'

export type TourPlace =
  | { page: 'work-hub'; view: Exclude<WorkView['kind'], 'room'> }
  | { page: Exclude<AppPage, 'work-hub' | 'onboarding' | 'projetos' | 'config'> }

// 'thread' abre uma conversa nova a partir da tela inicial; 'general' envia ao #geral do projeto.
export type TourTrialDestination = 'thread' | 'general'

// O que o botão das dicas sem pedido abre; o nome é a chave do texto em `onboarding.tour.open`.
export type TourOpenTarget = 'newThreadMenu' | 'projectPage' | 'sidePanel'

// O `id` também é a chave dos textos em `onboarding.tour.steps`.
export interface TourStep {
  id: string
  // Sem lugar próprio, a etapa aparece sobre a página em que o usuário estiver.
  place: TourPlace | null
  // O primeiro visível é destacado; sem nenhum (ex.: páginas ocultas), o cartão fica no canto da janela, à esquerda se `side` for 'left'.
  targets: readonly string[]
  side: TourCardSide
  needs?: 'project' | 'no-project'
  // Para onde vai o pedido pronto da etapa; o texto dele é o `trialPrompt` dos textos.
  trial?: TourTrialDestination
  opens?: TourOpenTarget
  // Fora do trajeto do tour: só aparece na primeira visita à página.
  hintOnly?: boolean
}

export const FIRST_PROJECT_STEP_ID = 'pedido'

const testId = (id: string): string => `[data-testid="${id}"]`
export const NEW_THREAD_TARGET = testId('work-hub-new-thread')
const COMPOSER_TARGET = '[data-composer-drop-zone]'
const PAGES_TARGETS = ['project-pages-island', 'project-pages-dock', 'project-pages-bar'].map(testId)

export const SECOND_PROJECT_STEPS: readonly TourStep[] = [
  { id: 'trocar-projeto-direita', place: null, targets: [testId('project-pages-picker')], side: 'left' },
  { id: 'trocar-projeto-esquerda', place: null, targets: [testId('rail-project-switcher')], side: 'right' },
]

export const TOUR_STEPS: readonly TourStep[] = [
  { id: 'inicio', place: { page: 'work-hub', view: 'home' }, targets: [COMPOSER_TARGET], side: 'right', trial: 'thread' },
  { id: 'novo-projeto', place: { page: 'novo-projeto' }, targets: [], side: 'left', needs: 'no-project' },
  { id: FIRST_PROJECT_STEP_ID, place: { page: 'work-hub', view: 'conversation' }, targets: [COMPOSER_TARGET], side: 'above', needs: 'project', trial: 'general' },
  { id: 'backlog', place: { page: 'backlog' }, targets: [testId('project-page-backlog')], side: 'left', needs: 'project', trial: 'general' },
  { id: 'agentes', place: { page: 'agentes' }, targets: [testId('project-page-agentes')], side: 'left', needs: 'project', trial: 'general' },
  { id: 'canvas', place: { page: 'canvas' }, targets: [testId('project-page-canvas')], side: 'left', needs: 'project' },
  // Dicas contextuais: só aparecem na primeira visita à tela, sem alongar o primeiro acesso.
  { id: 'sidebar', place: { page: 'work-hub', view: 'home' }, targets: [testId('app-sidebar')], side: 'right', hintOnly: true, opens: 'newThreadMenu' },
  { id: 'paginas', place: { page: 'work-hub', view: 'conversation' }, targets: PAGES_TARGETS, side: 'left', needs: 'project', hintOnly: true, opens: 'projectPage' },
  { id: 'diff', place: { page: 'diff' }, targets: [testId('project-page-diff')], side: 'left', needs: 'project', hintOnly: true },
  { id: 'memoria', place: { page: 'memoria' }, targets: [testId('topbar-project-memory')], side: 'below', needs: 'project', hintOnly: true },
  { id: 'painel', place: { page: 'work-hub', view: 'conversation' }, targets: [testId('topbar-panel-button')], side: 'below', needs: 'project', hintOnly: true, opens: 'sidePanel' },
  { id: 'inbox', place: { page: 'inbox' }, targets: [testId('sidebar-inbox')], side: 'right', needs: 'project', hintOnly: true },
  { id: 'config', place: null, targets: [testId('sidebar-settings')], side: 'right', needs: 'project', hintOnly: true },
  { id: 'skills', place: { page: 'skills' }, targets: [], side: 'right', hintOnly: true },
  { id: 'estatisticas', place: { page: 'estatisticas' }, targets: [], side: 'right', hintOnly: true },
]
