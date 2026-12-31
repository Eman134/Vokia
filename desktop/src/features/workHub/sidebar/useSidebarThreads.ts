import { computed } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../../i18n'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { useUnread } from '../../channels/useUnread'
import { belongsToThread } from '../../decisions/decisionThread'
import { useAttention } from '../../decisions/useAttention'
import { useDecisions } from '../../decisions/useDecisions'
import { sortProjects } from '../../projects/projectOrder'
import type { Project } from '../../projects/projectsApi'
import { useProjects } from '../../projects/useProjects'
import { pickPrimaryTurn } from '../../team/activeTurnsModel'
import {
  pickHighestPrecedenceVisualState,
  resolveAgentVisualState,
  resolveTurnStatusText,
  type AgentVisualState,
} from '../../team/agentVisualState'
import { useActiveTurns } from '../../team/useActiveTurns'
import { useFeed } from '../../team/useFeed'
import { useRoster } from '../../team/useRoster'
import { usePtyTerminals } from '../../terminal/usePtyTerminals'
import type { EphemeralRoom, GlobalActiveThread } from '../ephemeral/ephemeralApi'
import { useEphemeral } from '../ephemeral/useEphemeral'
import { useWorkHub } from '../useWorkHub'
import { THREAD_STATUSES, type SidebarStatus } from './threadStatuses'
import { useSidebarScope } from './useSidebarScope'

const PINNED_LIMIT = 8
const RECENT_LIMIT = 5
const ALL_PROJECTS_LIMIT = 4
const PROJECT_LIMIT = 8
export const PINNED_SECTION = 'pinned'
export const RECENT_SECTION = 'recent'
export const NO_PROJECT_SECTION = 'no-project'
export const DONE_SECTION = 'done'

interface EntryBase {
  key: string
  projectId: number | null
  project: Project | null
  title: string
  status: SidebarStatus
  lastActivityAt: number
  needsYou: boolean
  unread: boolean
  current: boolean
  pinned: boolean
}
export type SidebarEntry = EntryBase & ({ kind: 'thread'; thread: GlobalActiveThread } | { kind: 'room'; room: EphemeralRoom })

export interface SidebarChannelEntry extends Omit<EntryBase, 'status'> {
  kind: 'channel'
  projectId: number
  project: Project
  target: number | typeof GENERAL_CHANNEL_NAME
}
export type RecentEntry = SidebarEntry | SidebarChannelEntry

export interface SidebarEntryStatus {
  visual: AgentVisualState
  text: string
}

export interface SidebarSection<Entry = SidebarEntry> {
  id: string
  project: Project | null
  total: number
  visible: Entry[]
  hiddenCount: number
  collapsible: boolean
  open: boolean
}

function byRecency(a: RecentEntry, b: RecentEntry): number {
  return b.lastActivityAt - a.lastActivityAt
}

export const useSidebarThreads = defineStore('sidebarThreads', () => {
  const projects = useProjects()
  const workHub = useWorkHub()
  const ephemeral = useEphemeral()
  const unread = useUnread()
  const attention = useAttention()
  const decisions = useDecisions()
  const activeTurns = useActiveTurns()
  const feed = useFeed()
  const roster = useRoster()
  const scope = useSidebarScope()
  const terminals = usePtyTerminals()

  const orderedProjects = computed(() => sortProjects(projects.projects))
  const projectById = computed(() => new Map(projects.projects.map((project) => [project.id, project])))

  function projectOf(projectId: number | null): Project | null {
    return projectId !== null ? (projectById.value.get(projectId) ?? null) : null
  }

  function fromThread(thread: GlobalActiveThread): SidebarEntry {
    const key = `thread:${thread.projectId}:${thread.itemId}`
    return {
      kind: 'thread',
      thread,
      key,
      projectId: thread.projectId,
      project: projectOf(thread.projectId),
      title: thread.title,
      status: thread.statusGroup,
      lastActivityAt: thread.lastActivityAt,
      needsYou: attention.threadWaits(thread.projectId, thread.itemId),
      unread: unread.isUnread({ projectId: thread.projectId, kind: 'thread', reference: thread.itemId }),
      current: !terminals.workspaceOpen && workHub.isThreadOpen(thread),
      pinned: workHub.isPinned(key),
    }
  }

  function fromRoom(room: EphemeralRoom): SidebarEntry {
    const key = `room:${room.id}`
    return {
      kind: 'room',
      room,
      key,
      projectId: room.projectId,
      project: projectOf(room.projectId),
      title: room.title,
      status: room.isConcluded ? 'done' : 'chat',
      lastActivityAt: room.lastActivityAt,
      needsYou: attention.roomWaits(room.id),
      unread: unread.isUnread({ projectId: room.projectId, kind: 'room', reference: room.id }),
      current: !terminals.workspaceOpen && workHub.selectedRoom?.id === room.id,
      pinned: workHub.isPinned(key),
    }
  }

  const entries = computed<SidebarEntry[]>(() => [...ephemeral.rooms.map(fromRoom), ...workHub.threads.map(fromThread)])
  const filtering = computed(() => scope.statuses.length > 0)

  // Só em todos os projetos: num projeto, os canais ficam na aba deles. Canal não tem status, então o filtro os esconde.
  const channelEntries = computed<SidebarChannelEntry[]>(() => {
    if (!scope.allProjects || filtering.value) return []
    return workHub.recentChannels.flatMap(({ projectId, channelId, name, lastMessageAt }) => {
      const project = projectOf(projectId)
      if (project === null) return []
      const target: SidebarChannelEntry['target'] = channelId === GENERAL_CHANNEL_ID ? GENERAL_CHANNEL_NAME : channelId
      return {
        kind: 'channel' as const,
        key: `channel:${projectId}:${channelId}`,
        projectId,
        project,
        target,
        title: name ?? GENERAL_CHANNEL_NAME,
        lastActivityAt: lastMessageAt,
        needsYou: attention.channelWaits(projectId, channelId),
        unread: unread.isUnread({ projectId, kind: 'channel', reference: String(channelId) }),
        current: !terminals.workspaceOpen && workHub.isChannelOpen(target, projectId),
        pinned: false,
      }
    })
  })

  // Só conta o que a lista mostra: as recentes de todos os projetos e a seção do projeto escolhido.
  const hasUnread = computed(
    () =>
      channelEntries.value.some((entry) => entry.unread) ||
      entries.value.some((entry) => entry.unread && (scope.project === null || entry.projectId === scope.project.id || entry.status !== 'done')),
  )

  function matchesFilter(entry: SidebarEntry): boolean {
    return !filtering.value || scope.statuses.includes(entry.status)
  }

  const statusCounts = computed<Record<SidebarStatus, number>>(() => {
    const counts = Object.fromEntries(THREAD_STATUSES.map((status) => [status, 0])) as Record<SidebarStatus, number>
    for (const entry of entries.value) {
      if (scope.project === null || entry.projectId === scope.project.id) counts[entry.status] += 1
    }
    return counts
  })

  // O item aberto entra mesmo além do limite: a lista nunca esconde onde o usuário está.
  function limited<Entry extends RecentEntry>(list: Entry[], sectionId: string, limit: number, keepCurrent: boolean): Entry[] {
    if (scope.expandedSections[sectionId]) return list
    const shown = list.slice(0, limit)
    const current = keepCurrent ? list.find((entry) => entry.current) : undefined
    return current && !shown.includes(current) ? [...shown, current] : shown
  }

  const pinned = computed<SidebarSection<SidebarEntry>>(() => {
    const list = entries.value.filter((entry) => entry.pinned && matchesFilter(entry)).sort(byRecency)
    const visible = limited(list, PINNED_SECTION, PINNED_LIMIT, true)
    return {
      id: PINNED_SECTION,
      project: null,
      total: list.length,
      visible,
      hiddenCount: list.length - visible.length,
      collapsible: true,
      open: scope.openSections[PINNED_SECTION] ?? true,
    }
  })

  const recent = computed<SidebarSection<RecentEntry>>(() => {
    const threads = entries.value.filter((entry) => !entry.pinned && entry.status !== 'done' && matchesFilter(entry))
    const list: RecentEntry[] = [...threads, ...channelEntries.value].sort(byRecency)
    const visible = limited(list, RECENT_SECTION, RECENT_LIMIT, false)
    return {
      id: RECENT_SECTION,
      project: null,
      total: list.length,
      visible,
      hiddenCount: list.length - visible.length,
      collapsible: true,
      open: scope.openSections[RECENT_SECTION] ?? true,
    }
  })

  function sectionOf(project: Project | null, single: boolean): SidebarSection {
    const id = project === null ? NO_PROJECT_SECTION : `project:${project.id}`
    const list = entries.value
      .filter((entry) => entry.projectId === (project?.id ?? null) && !entry.pinned && entry.status !== 'done' && matchesFilter(entry))
      .sort(byRecency)
    const visible = limited(list, id, single ? PROJECT_LIMIT : ALL_PROJECTS_LIMIT, true)
    const busy = list.some((entry) => entry.needsYou || entry.current || entry.status === 'in-progress')
    return {
      id,
      project,
      total: list.length,
      visible,
      hiddenCount: list.length - visible.length,
      collapsible: !single,
      open: single || (scope.openSections[id] ?? (filtering.value || project === null || busy)),
    }
  }

  const sections = computed<SidebarSection[]>(() =>
    scope.project !== null
      ? [sectionOf(scope.project, true)]
      : [...orderedProjects.value, null].map((project) => sectionOf(project, false)).filter((section) => section.total > 0),
  )

  // Concluídas saem das outras listas e ficam só aqui, recolhidas até o usuário abrir ou filtrar por elas.
  const done = computed<SidebarSection>(() => {
    const list = entries.value
      .filter((entry) => !entry.pinned && entry.status === 'done' && matchesFilter(entry) && (scope.project === null || entry.projectId === scope.project.id))
      .sort(byRecency)
    const visible = limited(list, DONE_SECTION, PROJECT_LIMIT, true)
    return {
      id: DONE_SECTION,
      project: null,
      total: list.length,
      visible,
      hiddenCount: list.length - visible.length,
      collapsible: true,
      open: scope.openSections[DONE_SECTION] ?? filtering.value,
    }
  })

  function runningCount(projectId?: number): number {
    return workHub.threads.filter((thread) => thread.statusGroup === 'in-progress' && (projectId === undefined || thread.projectId === projectId)).length
  }

  function statusOf(entry: SidebarEntry): SidebarEntryStatus | null {
    if (entry.kind === 'room') {
      const roomTurns = activeTurns.turns.filter(
        (turn) => turn.kind === 'ephemeral' && turn.roomId === entry.room.id && turn.visualState,
      )
      const primary = pickPrimaryTurn(roomTurns)
      if (primary?.visualState) {
        return { visual: primary.visualState, text: primary.stepLabel ?? resolveTurnStatusText(primary.visualState, t) }
      }
      if (ephemeral.isSending(entry.room.id)) {
        const visual = resolveAgentVisualState({ state: 'sending' })
        return { visual, text: resolveTurnStatusText(visual, t) }
      }
      if (entry.needsYou) {
        const perm = feed.permissions.find((permission) => permission.roomId === entry.room.id)
        const visual = perm
          ? resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: roster.nameOf(perm.agent) })
          : resolveAgentVisualState({
              state: 'waiting',
              needsDecision: true,
              decisionKind: decisions.pending.find((decision) => decision.roomId === entry.room.id)?.kind,
            })
        return { visual, text: resolveTurnStatusText(visual, t) }
      }
      return null
    }

    const { projectId, itemId } = entry.thread
    const threadTurns = activeTurns.turns.filter(
      (turn) =>
        turn.kind === 'project' &&
        turn.projectId === projectId &&
        turn.itemId !== null &&
        belongsToThread(turn.itemId, itemId) &&
        turn.visualState,
    )
    const primary = pickPrimaryTurn(threadTurns)
    const primaryStatus = primary?.visualState
      ? { visual: primary.visualState, text: primary.stepLabel ?? resolveTurnStatusText(primary.visualState, t) }
      : null
    let needsYouStatus: { visual: AgentVisualState; text: string } | null = null
    if (entry.needsYou) {
      const perm = feed.permissions.find(
        (permission) =>
          !permission.roomId &&
          (permission.projectId === null || permission.projectId === projectId) &&
          permission.itemId !== undefined &&
          belongsToThread(permission.itemId, itemId),
      )
      const dec = perm
        ? undefined
        : decisions.pending.find(
            (decision) =>
              !decision.roomId &&
              (decision.projectId === null || decision.projectId === projectId) &&
              decision.itemId !== null &&
              belongsToThread(decision.itemId, itemId),
          )
      const visual = perm
        ? resolveAgentVisualState({ state: 'waiting', needsPermission: true, agentName: roster.nameOf(perm.agent) })
        : resolveAgentVisualState({ state: 'waiting', needsDecision: true, decisionKind: dec?.kind })
      needsYouStatus = { visual, text: resolveTurnStatusText(visual, t) }
    }
    if (primaryStatus && needsYouStatus) {
      const winner = pickHighestPrecedenceVisualState([primaryStatus.visual, needsYouStatus.visual])
      return winner === needsYouStatus.visual ? needsYouStatus : primaryStatus
    }
    return primaryStatus ?? needsYouStatus
  }

  function visualStateOf(entry: SidebarEntry): AgentVisualState | null {
    return statusOf(entry)?.visual ?? null
  }

  // Turno de agente em andamento agora, não a coluna do card. Fica fora de `entries` para não refazer as listas a cada trecho da resposta.
  function isWorking(entry: SidebarEntry): boolean {
    if (entry.kind === 'room') return ephemeral.isSending(entry.room.id)
    const { projectId, itemId } = entry.thread
    return feed.running.some(
      (run) =>
        run.projectId === projectId &&
        run.itemId !== undefined &&
        belongsToThread(run.itemId, itemId) &&
        // Parado à espera do usuário: quem sinaliza é o "precisa de você".
        !(run.state === 'waiting' && entry.needsYou),
    )
  }

  function open(entry: RecentEntry): void {
    if (entry.kind === 'channel') void workHub.openChannel(entry.target, entry.projectId)
    else if (entry.kind === 'thread') void workHub.openThread(entry.thread)
    else void workHub.openRoom(entry.room.id, entry.room.projectId)
  }

  return { entries, hasUnread, orderedProjects, statusCounts, pinned, recent, sections, done, runningCount, isWorking, statusOf, visualStateOf, open }
})
