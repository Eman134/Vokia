import { PROJECT_ICONS } from '../features/projects/projectIcons'
import { i18n } from '../i18n'

export type RailPage =
  | 'projetos'
  | 'agentes'
  | 'estatisticas'
  | 'skills'
  | 'mapa'
  | 'backlog'
  | 'conversas'
  | 'live-canvas'
  | 'canvas'
  | 'diff'
  | 'memoria'
  | 'config'

export type AppPage = RailPage | 'novo-projeto' | 'onboarding'

export interface RailItem {
  page: RailPage
  readonly label: string
  path: string
  hidden?: boolean
}

export const PAGE_LABELS: Record<AppPage, string> = {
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
  get 'live-canvas'() {
    return i18n.global.t('nav.liveCanvas')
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

export const DEFAULT_PAGE: AppPage = 'conversas'

export const PROJECT_LIST_PAGE: AppPage = 'projetos'

export const BACKLOG_ICON_PATH = 'M3 3h2M3 8h2M3 13h2M7.5 3h6M7.5 8h6M7.5 13h6'

export const RAIL_COLLAPSED_WIDTH = 88
export const RAIL_EXPANDED_WIDTH = 232

// Skills e Memória ficam fora do trilho: as páginas ainda mostram só dados de exemplo.
export const WORKSPACE_ITEMS: readonly RailItem[] = [
  {
    page: 'projetos',
    get label() {
      return PAGE_LABELS.projetos
    },
    path: 'M2 2.5h5v5H2zM9 2.5h5v5H9zM2 9.5h5v4H2zM9 9.5h5v4H9z',
  },
  {
    page: 'agentes',
    get label() {
      return PAGE_LABELS.agentes
    },
    path: 'M6 7.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5zM1.5 14c0-2.6 2-4.2 4.5-4.2s4.5 1.6 4.5 4.2M11 3a2.2 2.2 0 010 4.3M12.3 9.9c1.4.5 2.2 1.9 2.2 4.1',
  },
  {
    page: 'estatisticas',
    hidden: true,
    get label() {
      return PAGE_LABELS.estatisticas
    },
    path: 'M2 13.5h12M4 11V8M7 11V4.5M10 11V6.5M13 11V3',
  },
  {
    page: 'mapa',
    hidden: true,
    get label() {
      return PAGE_LABELS.mapa
    },
    path: PROJECT_ICONS.diagram.path,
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
  },
  {
    page: 'conversas',
    get label() {
      return PAGE_LABELS.conversas
    },
    path: 'M1.5 3h8.5v6H5l-3.5 2.5zM12 6h2.5v6.5L12 11H7.5V9',
  },
  {
    page: 'live-canvas',
    hidden: true,
    get label() {
      return PAGE_LABELS['live-canvas']
    },
    path: 'M2 2.5h5v4H2zM9 2.5h5v4H9zM2 9.5h5v4H2zM9 9.5h5v4H9z',
  },
  {
    page: 'canvas',
    get label() {
      return PAGE_LABELS.canvas
    },
    path: 'M2 2.5h5v4H2zM9.5 9.5a2.5 2.5 0 105 0 2.5 2.5 0 00-5 0zM2 13.5l3-4 3 4zM7 4.5h3.5v3',
  },
  {
    page: 'diff',
    hidden: true,
    get label() {
      return PAGE_LABELS.diff
    },
    path: 'M4 2v8M4 12.5a1.5 1.5 0 100-.1M12 3.5a1.5 1.5 0 100-.1M12 5v2c0 2-2 3-5.5 3.5',
  },
  {
    page: 'memoria',
    hidden: true,
    get label() {
      return PAGE_LABELS.memoria
    },
    path: 'M8 2a3 3 0 0 0-3 3v.5A2.5 2.5 0 0 0 3 8a2.5 2.5 0 0 0 1.5 2.3V11a3 3 0 0 0 3.5 2.95V2zm0 0a3 3 0 0 1 3 3v.5A2.5 2.5 0 0 1 13 8a2.5 2.5 0 0 1-1.5 2.3V11a3 3 0 0 1-3.5 2.95V2z',
  },
]

export const VISIBLE_PROJECT_TOOLS: readonly RailItem[] = PROJECT_TOOLS.filter((item) => !item.hidden)

const PROJECT_PAGES: ReadonlySet<AppPage> = new Set(PROJECT_TOOLS.map((item) => item.page))

export function isProjectPage(page: AppPage): boolean {
  return PROJECT_PAGES.has(page)
}
