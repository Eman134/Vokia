import { useNavigation } from '../../../shell/useNavigation'
import { useRail } from '../../../shell/useRail'
import { useBacklog } from '../../backlog/useBacklog'
import { useProjects } from '../../projects/useProjects'
import { useProviders } from '../../providers/useProviders'
import { useQuickRun } from '../../quickRun/useQuickRun'
import { useFeed } from '../../team/useFeed'
import type { PaletteItemTarget } from './paletteTypes'

const PAGE_ACTION_PREFIX = 'page:'
const FEATURE_SIZE = 'feature'
const NEW_PROJECT_ACTION = 'novo-projeto'

type ActionTarget = Extract<PaletteItemTarget, { kind: 'action' }>

// Abre o destino de um item da paleta: ações, páginas e itens que precisam do projeto certo antes.
export function usePaletteTargets() {
  const navigation = useNavigation()
  const rail = useRail()
  const projects = useProjects()
  const backlog = useBacklog()
  const providers = useProviders()
  const feed = useFeed()

  async function ensureProjectSelected(projectId: number): Promise<void> {
    if (projects.selected?.id !== projectId) await projects.select(projectId)
  }

  function runPageAction(actionId: string): void {
    const [, pageActionId, size] = actionId.split(':')
    if (size === FEATURE_SIZE) backlog.startRequest()
    else if (pageActionId === NEW_PROJECT_ACTION) navigation.goTo('novo-projeto')
  }

  const ACTIONS: Record<string, () => void> = {
    'new-request': () => backlog.startRequest(),
    'quick-run': () => useQuickRun().open(),
    'toggle-rail': () => rail.toggle(),
    'toggle-pin-project': () => {
      if (projects.selected) void projects.pin(projects.selected.pinned ? null : projects.selected.id)
    },
  }

  function runAction(target: ActionTarget): void {
    if (target.actionId.startsWith(PAGE_ACTION_PREFIX)) runPageAction(target.actionId)
    else ACTIONS[target.actionId]?.()
  }

  async function open(target: PaletteItemTarget): Promise<void> {
    switch (target.kind) {
      case 'action':
        return runAction(target)
      case 'page':
        return navigation.goTo(target.page)
      case 'settings':
        return navigation.openSettingsSection(target.section)
      case 'providers':
        navigation.goTo('config')
        return providers.openSetup(target.providerId)
      case 'project': {
        const found = projects.projects.find((project) => project.id === target.projectId)
        if (found) await navigation.enterProject(found)
        return
      }
      case 'agent':
        if (projects.selected === null) return navigation.goTo('agentes')
        feed.showScreen({ kind: 'agent', agent: target.agentId })
        return navigation.goTo('conversas')
      case 'memory':
        return navigation.goTo('memoria')
      default:
        await ensureProjectSelected(target.projectId)
        return openInProject(target)
    }
  }

  function openInProject(target: Extract<PaletteItemTarget, { kind: 'card' | 'plan' | 'artifact' | 'message' }>): void {
    if (target.kind === 'card') navigation.openCard(target.itemId)
    else if (target.kind === 'plan') navigation.openPlanArtifact(target.itemId)
    else if (target.kind === 'artifact') navigation.openArtifactDocument(target.artifactId)
    else navigation.openMessage({ time: target.timestamp, from: target.fromAgent, text: target.text, channelId: target.channelId, itemId: target.itemId })
  }

  return { open }
}
