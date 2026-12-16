import { useNavigation } from '../../../shell/useNavigation'
import { useGraphScan } from '../../memory/useGraphScan'
import { useGuidedTour } from '../../onboarding/useGuidedTour'
import { useProjects } from '../../projects/useProjects'
import { useUpdater } from '../../updater/useUpdater'
import type { SettingsAction, SettingsActionId } from '../configuracoesSample'

export const ONBOARDING_PAGE = 'onboarding'
const STATISTICS_PAGE = 'estatisticas'
export const CHECK_UPDATES_ACTION: SettingsActionId = 'verificar-atualizacoes'

// Ações dos botões de configuração: o que cada uma faz e quando fica indisponível.
export function useSettingActions() {
  const navigation = useNavigation()
  const updater = useUpdater()
  const projects = useProjects()
  const graphScan = useGraphScan()

  const handlers: Record<SettingsActionId, () => void> = {
    'rever-onboarding': () => {
      useGuidedTour().resetTour()
      navigation.goTo(ONBOARDING_PAGE)
    },
    'abrir-estatisticas': () => navigation.goTo(STATISTICS_PAGE),
    'verificar-atualizacoes': () => void updater.check({ silent: false, presentation: 'modal' }),
    'reindexar-grafo': () => {
      if (projects.selected) void graphScan.startScan(projects.selected)
    },
  }

  function disabled(action: SettingsAction): boolean {
    if (!action.id) return true
    if (action.id === CHECK_UPDATES_ACTION) return updater.checking
    if (action.id === 'reindexar-grafo') return !projects.selected || graphScan.scanningProjectId !== null
    return false
  }

  function run(action: SettingsAction): void {
    if (action.id) handlers[action.id]()
  }

  return { disabled, run }
}
