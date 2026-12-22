import type { Component } from 'vue'
import {
  BarChart3,
  Brain,
  FolderKanban,
  GitCompareArrows,
  Inbox,
  ListTodo,
  MessagesSquare,
  Network,
  NotebookPen,
  Sparkles,
  Users,
} from 'lucide-vue-next'
import { PROJECT_ICONS } from '../features/projects/projectIcons'
import { i18n } from '../i18n'

export type RailPage =
  | 'inbox'
  | 'work-hub'
  | 'projetos'
  | 'agentes'
  | 'estatisticas'
  | 'skills'
  | 'mapa'
  | 'backlog'
  | 'conversas'
  | 'canvas'
  | 'diff'
  | 'memoria'
  | 'config'

export type AppPage = RailPage | 'novo-projeto' | 'onboarding'

export interface RailItem {
  page: RailPage
  readonly label: string
  path: string
  icon: Component
  hidden?: boolean
}

export const PAGE_LABELS: Record<AppPage, string> = {
  get inbox() {
    return i18n.global.t('nav.inbox')
  },
  get 'work-hub'() {
    return i18n.global.t('nav.conversas')
  },
  get projetos() {
    return i18n.global.t('nav.projetos')
  },
  get agentes() {
    return i18n.global.t('nav.agentes')
  },
  get estatisticas() {
    return i18n.global.t('nav.estatisticas')
  },
  get skills() {
    return i18n.global.t('nav.skills')
  },
  get mapa() {
    return i18n.global.t('nav.mapa')
  },
  get backlog() {
    return i18n.global.t('nav.backlog')
  },
  get conversas() {
    return i18n.global.t('nav.conversas')
  },
  get canvas() {
    return i18n.global.t('nav.canvas')
  },
  get diff() {
    return i18n.global.t('nav.diff')
  },
  get memoria() {
    return i18n.global.t('nav.memoria')
  },
  get config() {
    return i18n.global.t('nav.config')
  },
  get 'novo-projeto'() {
    return i18n.global.t('nav.novoProjeto')
  },
  get onboarding() {
    return i18n.global.t('nav.onboarding')
  },
}

export const DEFAULT_PAGE: AppPage = 'work-hub'

export const PROJECT_LIST_PAGE: AppPage = 'work-hub'

export const BACKLOG_ICON_PATH = 'M2.8 3.6 Q3.5 3.1 4.4 3.6 M2.7 8 Q3.5 7.5 4.4 8 M2.8 12.4 Q3.5 11.9 4.4 12.4 M6.8 3.5 Q10 3.1 13.4 3.6 M6.8 8 Q10.2 7.6 13.3 8.1 M6.8 12.4 Q9.8 12 13.2 12.4'

export const RAIL_COLLAPSED_WIDTH = 56
export const RAIL_EXPANDED_WIDTH = 252

// Skills e Memória ficam fora do trilho até terem persistência completa; Diff entra como ferramenta de projeto.
export const WORKSPACE_ITEMS: readonly RailItem[] = [
  {
    page: 'inbox',
    get label() {
      return PAGE_LABELS.inbox
    },
    path: 'M2.5 4.5h11v7h-11z M2.5 8.5h3l1.2 1.5h2.6l1.2-1.5h3',
    icon: Inbox,
  },
  {
    page: 'work-hub',
    get label() {
      return PAGE_LABELS['work-hub']
    },
    path: 'M2.3 3.9 Q8 2.9 13.6 3.8 Q14.1 8 13.5 12.1 Q8 13 2.4 12.1 Q1.9 8 2.3 3.9 M8.8 5.1 L6.4 8.1 L8.3 8.1 L7.2 10.9 L9.9 7.6 L8 7.6 Z',
    icon: MessagesSquare,
  },
  {
    page: 'projetos',
    hidden: true,
    get label() {
      return PAGE_LABELS.projetos
    },
    path: 'M2.3 2.7 Q4.6 2.2 6.8 2.8 Q7.1 4.9 6.7 6.9 Q4.5 7.3 2.4 6.8 Q2.1 4.8 2.3 2.7 M9.1 2.5 Q11.4 2.1 13.6 2.7 Q13.9 4.8 13.5 6.8 Q11.3 7.2 9.2 6.7 Q8.9 4.7 9.1 2.5 M2.4 9.5 Q4.7 9.1 6.8 9.6 Q7 11.6 6.6 13.4 Q4.5 13.8 2.5 13.3 Q2.1 11.4 2.4 9.5 M9.2 9.4 Q11.4 9 13.5 9.6 Q13.8 11.5 13.4 13.3 Q11.3 13.7 9.3 13.2 Q8.9 11.3 9.2 9.4',
    icon: FolderKanban,
  },
  {
    page: 'estatisticas',
    hidden: true,
    get label() {
      return PAGE_LABELS.estatisticas
    },
    path: 'M2 13.5h12M4 11V8M7 11V4.5M10 11V6.5M13 11V3',
    icon: BarChart3,
  },
  {
    page: 'skills',
    hidden: true,
    get label() {
      return PAGE_LABELS.skills
    },
    path: 'M8 2.5l1.3 3.2L12.5 7l-3.2 1.3L8 11.5 6.7 8.3 3.5 7l3.2-1.3z',
    icon: Sparkles,
  },
  {
    page: 'mapa',
    hidden: true,
    get label() {
      return PAGE_LABELS.mapa
    },
    path: PROJECT_ICONS.diagram.path,
    icon: Network,
  },
]

export const VISIBLE_WORKSPACE_ITEMS: readonly RailItem[] = WORKSPACE_ITEMS.filter((item) => !item.hidden)

export const PROJECT_TOOLS: readonly RailItem[] = [
  {
    page: 'backlog',
    get label() {
      return PAGE_LABELS.backlog
    },
    path: BACKLOG_ICON_PATH,
    icon: ListTodo,
  },
  {
    page: 'conversas',
    get label() {
      return PAGE_LABELS.conversas
    },
    path: 'M2.3 3.9 Q8 2.9 13.6 3.8 Q14.1 8 13.5 12.1 Q8 13 2.4 12.1 Q1.9 8 2.3 3.9 M8.8 5.1 L6.4 8.1 L8.3 8.1 L7.2 10.9 L9.9 7.6 L8 7.6 Z',
    icon: MessagesSquare,
  },
  {
    page: 'agentes',
    get label() {
      return PAGE_LABELS.agentes
    },
    path: 'M6 7.4 C4.4 7.4 3.4 6.3 3.5 4.8 C3.6 3.3 4.6 2.3 6 2.3 C7.4 2.3 8.4 3.4 8.3 4.9 C8.2 6.4 7.3 7.4 6 7.4 M1.8 13.8 C1.9 11.1 3.7 9.7 6 9.8 C8.3 9.9 10 11.2 10.1 13.7 M10.9 3.1 C12.4 3.3 13.1 4.3 13 5.5 C12.9 6.6 12.1 7.2 11 7.3 M12.1 9.9 C13.5 10.5 14.3 11.8 14.3 13.7',
    icon: Users,
  },
  {
    page: 'canvas',
    get label() {
      return PAGE_LABELS.canvas
    },
    path: 'M2.3 2.8 Q4.7 2.3 6.9 2.8 Q7.1 4.7 6.8 6.4 Q4.5 6.8 2.4 6.4 Q2.1 4.6 2.3 2.8 M11.8 7.3 C13.3 7.3 14.3 8.4 14.2 9.9 C14.1 11.4 13.1 12.4 11.7 12.4 C10.3 12.4 9.3 11.3 9.4 9.8 C9.5 8.3 10.5 7.3 11.8 7.3 M2.2 13.3 L5 9.2 L7.9 13.2 Q5 13.5 2.2 13.3 M7.2 4.4 Q9.4 4.2 10.6 4.5 Q10.8 5.9 10.5 7.2',
    icon: NotebookPen,
  },
  {
    page: 'diff',
    get label() {
      return PAGE_LABELS.diff
    },
    path: 'M4 2v8M4 12.5a1.5 1.5 0 100-.1M12 3.5a1.5 1.5 0 100-.1M12 5v2c0 2-2 3-5.5 3.5',
    icon: GitCompareArrows,
  },
  {
    page: 'memoria',
    hidden: true,
    get label() {
      return PAGE_LABELS.memoria
    },
    path: 'M8 3.2C5.9 2.2 3.2 3.4 3.2 5.9c0 .7.2 1.3.5 1.8-.6.6-.9 1.4-.9 2.3 0 1.9 1.4 3.3 3.3 3.3.7 0 1.4-.2 1.9-.6 M8 3.2c2.1-1 4.8.2 4.8 2.7 0 .7-.2 1.3-.5 1.8.6.6.9 1.4.9 2.3 0 1.9-1.4 3.3-3.3 3.3-.7 0-1.4-.2-1.9-.6 M8 3.2v9.5 M5.2 6.5h1.3 M9.5 6.5h1.3 M5 9.8h1.5 M9.5 9.8h1.5',
    icon: Brain,
  },
]

export const VISIBLE_PROJECT_TOOLS: readonly RailItem[] = PROJECT_TOOLS.filter(
  (item) => !item.hidden && item.page !== 'conversas',
)

const WORKSPACE_UNIFIED_PAGES: ReadonlySet<AppPage> = new Set(['inbox', 'work-hub', 'backlog', 'agentes', 'canvas', 'diff'])

export function projectToolsFor(_hasGit: boolean): readonly RailItem[] {
  return VISIBLE_PROJECT_TOOLS
}

export function isWorkspaceUnifiedPage(page: AppPage): boolean {
  return WORKSPACE_UNIFIED_PAGES.has(page)
}

const PROJECT_PAGES: ReadonlySet<AppPage> = new Set(PROJECT_TOOLS.map((item) => item.page))

export function isProjectPage(page: AppPage): boolean {
  return PROJECT_PAGES.has(page)
}
