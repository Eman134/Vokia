import { t } from '../../../i18n'
import { PAGE_LABELS, type AppPage, type RailPage } from '../../../shell/railNav'
import type { useProjects } from '../../projects/useProjects'
import { SETTINGS_SECTIONS } from '../../settings/configuracoesSample'
import { PAGE_ACTIONS } from '../../team/pageActions'
import type { PaletteItem } from './paletteTypes'

type RankedItem = PaletteItem & { priority: number }
type Projects = ReturnType<typeof useProjects>

export interface ActionCatalogContext {
  page: AppPage
  projects: Projects
  railExpanded: boolean
}

// Prioridade menor aparece antes; a página atual e o que ela oferece sobem para o topo.
const PRIORITY = { first: 0, providers: 1, pin: 3, pageBase: 5, toggleRail: 8, currentPage: 15, settingsBase: 20 } as const
const PAGE_ENTRIES = ['conversas', 'backlog', 'canvas', 'projetos', 'agentes', 'mapa', 'estatisticas', 'memoria', 'config'] as const
const NON_RAIL_PAGES: readonly AppPage[] = ['novo-projeto', 'onboarding']
const PAGE_ACTIONS_COVERED_ELSEWHERE = new Set(['novo-projeto', 'novo-pedido'])

function action(key: string, title: string, subtitle: string, keywords: string, target: PaletteItem['target'], priority: number, badge = t('search.badges.action')): RankedItem {
  return { key, group: 'actions', badge, title, subtitle, keywords, target, priority }
}

function quickActions({ page, projects, railExpanded }: ActionCatalogContext): RankedItem[] {
  const hasProject = projects.selected !== null
  return [
    action('action:quick-run', t('quickRun.title'), t('quickRun.subtitle'), 'quick run fast path rapido worktree ctrl shift k', { kind: 'action', actionId: 'quick-run' }, hasProject ? PRIORITY.first : 3),
    action(
      'action:new-request',
      t('backlog.newRequest'),
      hasProject ? t('search.actions.newRequestSubWithProject') : t('search.actions.newRequestSubNoProject'),
      'novo pedido criar card task feature backlog',
      { kind: 'action', actionId: 'new-request' },
      page === 'backlog' || page === 'conversas' ? PRIORITY.first : 2,
    ),
    action('action:new-project', t('nav.novoProjeto'), t('search.actions.newProjectSub'), 'novo projeto pasta repositorio github criar', { kind: 'page', page: 'novo-projeto' }, page === 'projetos' ? PRIORITY.first : 4),
    action(
      'action:providers',
      t('search.actions.providersTitle'),
      t('search.actions.providersSub'),
      'provedores providers llm claude codex gemini opencode modelos cli',
      { kind: 'providers' },
      PRIORITY.providers,
      t('search.badges.settings'),
    ),
    action(
      'action:toggle-rail',
      railExpanded ? t('nav.collapseMenu') : t('nav.expandMenu'),
      t('search.actions.toggleRailSub'),
      'menu lateral trilho sidebar recolher expandir',
      { kind: 'action', actionId: 'toggle-rail' },
      PRIORITY.toggleRail,
    ),
  ]
}

function pageItems(current: AppPage): RankedItem[] {
  return PAGE_ENTRIES.map((page, index) => {
    const subtitle = t(`search.actions.pages.${page}`)
    const priority = page === current ? PRIORITY.currentPage : PRIORITY.pageBase + index
    return action(`page:${page}`, PAGE_LABELS[page], subtitle, `${PAGE_LABELS[page]} ${page} ${subtitle}`, { kind: 'page', page }, priority, t('search.badges.screen'))
  })
}

function settingsItems(): RankedItem[] {
  return SETTINGS_SECTIONS.map((section, index) => {
    const itemLabels = [...section.items.map((item) => ('label' in item ? item.label : '')), ...(section.keywords ?? [])]
      .filter(Boolean)
      .join(' ')
    return action(
      `settings:${section.title}`,
      t('search.actions.settingsTitle', { section: section.title }),
      section.description,
      `configuracoes settings ${section.title} ${section.description} ${itemLabels}`,
      { kind: 'settings', section: section.title },
      PRIORITY.settingsBase + index,
      t('search.badges.settings'),
    )
  })
}

function contextPageActions(page: AppPage): RankedItem[] {
  if (NON_RAIL_PAGES.includes(page)) return []
  const railPage = page as RailPage
  const label = PAGE_LABELS[railPage]
  return PAGE_ACTIONS[railPage]
    .filter((pageAction) => !PAGE_ACTIONS_COVERED_ELSEWHERE.has(pageAction.id))
    .map((pageAction, index) =>
      action(
        `action:page:${railPage}:${pageAction.id}`,
        pageAction.label,
        t('search.actions.pageActionSub', { page: label, index: index + 1 }),
        `${pageAction.label} ${label} ${railPage} acao pagina`,
        { kind: 'action', actionId: `page:${pageAction.id}:${pageAction.size ?? ''}` },
        index,
        label,
      ),
    )
}

// Fixar só faz sentido com mais de um projeto e o atual numa pasta real.
function pinAction(projects: Projects): RankedItem[] {
  const selected = projects.selected
  if (projects.projects.length <= 1 || !selected || selected.path.trim() === '') return []
  const title = selected.pinned ? t('nav.unpinProject', { name: selected.name }) : t('nav.pinProject', { name: selected.name })
  return [
    action('action:toggle-pin-project', title, t('search.actions.pinSub'), `fixar desafixar pin projeto ${selected.name}`, { kind: 'action', actionId: 'toggle-pin-project' }, PRIORITY.pin, t('search.badges.project')),
  ]
}

export function buildActionCatalog(context: ActionCatalogContext): PaletteItem[] {
  return [...contextPageActions(context.page), ...quickActions(context), ...pinAction(context.projects), ...pageItems(context.page), ...settingsItems()]
    .sort((a, b) => a.priority - b.priority)
    .map(({ priority: _priority, ...item }) => item)
}
