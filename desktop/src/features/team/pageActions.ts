import { t } from '../../i18n'
import type { RailPage } from '../../shell/railNav'

export type ComposeSize = 'feature'

export interface PageAction {
  id: string
  label: string
  size?: ComposeSize
}

export const ACTION_SHORTCUT_MODIFIER = 'Alt'

const PAGE_ACTION_DEFS: Record<RailPage, Array<{ id: string; size?: ComposeSize }>> = {
  inbox: [],
  projetos: [{ id: 'novo-projeto' }],
  mapa: [
    { id: 'pausar-time' },
    { id: 'nova-feature', size: 'feature' },
  ],
  backlog: [
    { id: 'novo-pedido', size: 'feature' },
    { id: 'triar-pendentes' },
  ],
  conversas: [
    { id: 'nova-conversa' },
    { id: 'pausar-todos' },
  ],
  'live-canvas': [
    { id: 'novo-pedido', size: 'feature' },
  ],
  canvas: [
    { id: 'novo-artefato' },
    { id: 'gerar-cards' },
  ],
  memoria: [
    { id: 'revisar-fatos' },
    { id: 'buscar-na-memoria' },
  ],
  agentes: [
    { id: 'novo-agente' },
    { id: 'enhance' },
  ],
  estatisticas: [{ id: 'exportar' }],
  skills: [
    { id: 'nova-skill' },
    { id: 'buscar-skill' },
  ],
  diff: [
    { id: 'pedir-correcao' },
    { id: 'abrir-pr' },
  ],
  config: [{ id: 'verificar-clis' }],
}

export function pageActionsFor(page: RailPage): PageAction[] {
  return PAGE_ACTION_DEFS[page].map((def) => ({
    ...def,
    label: t(`team.pageActions.${def.id}`),
  }))
}

export const PAGE_ACTIONS = new Proxy({} as Record<RailPage, PageAction[]>, {
  get(_target, prop: string) {
    if (typeof prop === 'string' && Object.hasOwn(PAGE_ACTION_DEFS, prop)) {
      return pageActionsFor(prop as RailPage)
    }
    return undefined
  },
})
