import type { AppPage } from '../../shell/railNav'
import type { WorkView } from '../../shell/useNavigation'

export type TourCardSide = 'right' | 'left' | 'below' | 'above'

export type TourPlace =
  | { page: 'work-hub'; view: Exclude<WorkView['kind'], 'room'> }
  | { page: Exclude<AppPage, 'work-hub' | 'onboarding' | 'projetos' | 'config'> }

// O `id` também é a chave dos textos em `onboarding.tour.steps`.
export interface TourStep {
  id: string
  // Sem lugar próprio, a etapa aparece sobre a página em que o usuário estiver.
  place: TourPlace | null
  // O primeiro visível é destacado; sem nenhum (ex.: páginas ocultas), o cartão fica no canto da janela, à esquerda se `side` for 'left'.
  targets: readonly string[]
  side: TourCardSide
  needs?: 'project' | 'no-project'
  trial?: boolean
  // Fora do trajeto do tour: só aparece na primeira visita à página.
  hintOnly?: boolean
}

export const FIRST_PROJECT_STEP_ID = 'pedido'

const testId = (id: string): string => `[data-testid="${id}"]`
const COMPOSER_TARGET = '[data-composer-drop-zone]'
const PAGES_TARGETS = ['project-pages-island', 'project-pages-dock', 'project-pages-bar'].map(testId)

export const TOUR_STEPS: readonly TourStep[] = [
  { id: 'inicio', place: { page: 'work-hub', view: 'home' }, targets: [COMPOSER_TARGET], side: 'right' },
  { id: 'sidebar', place: { page: 'work-hub', view: 'home' }, targets: [testId('app-sidebar')], side: 'right' },
  { id: 'novo-projeto', place: { page: 'novo-projeto' }, targets: [], side: 'left', needs: 'no-project' },
  { id: FIRST_PROJECT_STEP_ID, place: { page: 'work-hub', view: 'conversation' }, targets: [COMPOSER_TARGET], side: 'above', needs: 'project', trial: true },
  { id: 'paginas', place: { page: 'work-hub', view: 'conversation' }, targets: PAGES_TARGETS, side: 'left', needs: 'project' },
  { id: 'agentes', place: { page: 'agentes' }, targets: [testId('project-page-agentes')], side: 'left', needs: 'project' },
  { id: 'backlog', place: { page: 'backlog' }, targets: [testId('project-page-backlog')], side: 'left', needs: 'project' },
  { id: 'canvas', place: { page: 'canvas' }, targets: [testId('project-page-canvas')], side: 'left', needs: 'project' },
  { id: 'diff', place: { page: 'diff' }, targets: [testId('project-page-diff')], side: 'left', needs: 'project' },
  { id: 'memoria', place: { page: 'memoria' }, targets: [testId('topbar-project-memory')], side: 'below', needs: 'project' },
  { id: 'painel', place: { page: 'work-hub', view: 'conversation' }, targets: [testId('topbar-panel-button')], side: 'below', needs: 'project' },
  { id: 'inbox', place: { page: 'inbox' }, targets: [testId('sidebar-inbox')], side: 'right', needs: 'project' },
  { id: 'config', place: null, targets: [testId('sidebar-settings')], side: 'right', needs: 'project' },
  { id: 'skills', place: { page: 'skills' }, targets: [], side: 'right', hintOnly: true },
  { id: 'estatisticas', place: { page: 'estatisticas' }, targets: [], side: 'right', hintOnly: true },
]
