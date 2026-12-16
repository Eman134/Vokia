import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoles } from '../../agents/useRoles'
import { isUnassigned, type BacklogItem } from '../../backlog/backlogTypes'
import { useConsole } from '../../console/useConsole'
import { STATE_LABELS } from '../../team/agentStateStyle'
import type { Agent } from '../../team/events'
import { detectStalledCommand, formatStalledDuration } from '../../team/stalledTask'
import { useFeed } from '../../team/useFeed'
import { useRoster } from '../../team/useRoster'
import type { CanvasTaskAgent } from '../CanvasTaskCard.vue'

const STALLED_CLOCK_MS = 5000

// Agentes de cada tarefa no canvas: o responsável e quem trocou mensagens sobre ela, com estado e comando travado.
export function useCanvasAgents() {
  const { t } = useI18n()
  const roster = useRoster()
  const roles = useRoles()
  const feed = useFeed()
  const consoleStore = useConsole()
  const now = ref(Date.now())
  let stalledClock: ReturnType<typeof setInterval> | undefined

  const roleNames = computed(() => new Map(roles.roles.map((role) => [role.id, role.name])))

  function roleLabelOf(agentId: Agent): string {
    const profile = roster.profileOf(agentId)
    if (!profile) return ''
    return profile.title?.trim() || roleNames.value.get(profile.role) || profile.role
  }

  function modelLabelOf(agentId: Agent): string {
    const profile = roster.profileOf(agentId)
    if (!profile) return agentId
    const cli = profile.cli?.trim()
    const model = profile.model?.trim()
    if (cli && model) return `${cli} · ${model}`
    return model || cli || agentId
  }

  function participantsOf(item: BacklogItem): Set<Agent> {
    const ids = new Set<Agent>()
    if (!isUnassigned(item)) ids.add(item.who)
    for (const entry of feed.feed) {
      if (entry.type !== 'message' || entry.itemId !== item.id) continue
      if (entry.from !== 'user') ids.add(entry.from)
      if (entry.to !== 'user') ids.add(entry.to)
    }
    const leader = roster.agents[0]
    if (ids.size === 0 && leader) ids.add(leader.id)
    return ids
  }

  function stalledLabels(id: Agent, itemId: string, working: boolean) {
    const stalled = detectStalledCommand({
      working,
      entries: consoleStore.entriesOf(id),
      activity: feed.liveActivityOf(id, itemId),
      now: now.value,
      since: feed.sinceOf(id),
    })
    if (!stalled) return { stalledLabel: undefined, stalledTooltip: undefined }
    const time = formatStalledDuration(stalled.elapsedMs)
    return {
      stalledLabel: t('liveCanvas.terminal.stalled', { time }),
      stalledTooltip: t('liveCanvas.terminal.stalledTitle', { time, command: stalled.commandLabel }),
    }
  }

  function agentOf(id: Agent, item: BacklogItem): CanvasTaskAgent {
    const waiting = feed.projectPermissions.some((permission) => permission.agent === id)
    const working = feed.activeAgents.some((profile) => profile.id === id)
    const status = waiting ? 'waiting' : working ? 'working' : 'idle'
    const stateLabel = waiting ? t('liveCanvas.badge.needsYou') : working ? STATE_LABELS[feed.stateOf(id)] : t('liveCanvas.badge.idle')
    return {
      id,
      name: roster.nameOf(id),
      role: roleLabelOf(id),
      modelLabel: modelLabelOf(id),
      status,
      stateLabel,
      ...stalledLabels(id, item.id, working),
    }
  }

  function agentsForTask(item: BacklogItem): CanvasTaskAgent[] {
    return [...participantsOf(item)].map((id) => agentOf(id, item))
  }

  onMounted(() => {
    if (roles.roles.length === 0) void roles.load()
    if (roster.agents.length === 0) void roster.load()
    stalledClock = setInterval(() => (now.value = Date.now()), STALLED_CLOCK_MS)
  })
  onUnmounted(() => clearInterval(stalledClock))

  return { agentsForTask }
}
