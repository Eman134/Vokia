import { computed, ref, useId, watch, type Ref } from 'vue'
import { planArtifactId, type ArtifactGroup } from '../../artifacts/artifactApi'
import { artifactToken, fileToken, groupToken } from '../draftTokens'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useBacklog } from '../../backlog/useBacklog'
import type { BacklogItem } from '../../backlog/backlogTypes'
import { fetchProjectFiles, type ProjectFileEntry } from '../../projects/projectsApi'
import { useProjects } from '../../projects/useProjects'
import { normalizeName, useRoster } from '../useRoster'
import type { AgentProfile } from '../teamApi'
import type { Agent } from '../events'
import {
  findTaskTrigger,
  findTrigger,
  insertMention,
  insertTaskMention,
  MENTION_TRIGGER,
  replaceTrigger,
  type TriggerMatch,
} from '../composerMentions'
import { COMMAND_TRIGGER, findCommandTrigger, SLASH_COMMANDS, type MenuCommand } from '../slashCommands'

const MAX_TASK_MENTION_RESULTS = 8
const MAX_GROUPED_AGENTS = 6
const MAX_GROUPED_TASKS = 5
const MAX_GROUPED_ARTIFACTS = 5
const MAX_GROUPED_GROUPS = 4
const MAX_GROUPED_FILES = 6

export type MentionMenuItem =
  | { kind: 'agent'; id: string; agent: AgentProfile }
  | { kind: 'task'; id: string; task: BacklogItem }
  | { kind: 'artifact'; id: string; artifact: { id: string; title: string; kind: string } }
  | { kind: 'artifactGroup'; id: string; group: ArtifactGroup }
  | { kind: 'file'; id: string; file: ProjectFileEntry }

interface ComposerMenusInput {
  draft: Ref<string>
  caret: Ref<number>
  confirmed: Ref<Set<Agent>>
  locked: Readonly<Ref<boolean>>
  placeCaret: (position: number) => Promise<void>
  // Comandos de uma thread direta com o provedor; sem eles valem os do Vokia.
  providerCommands?: Readonly<Ref<readonly MenuCommand[] | null>>
}

export function useComposerMenus({ draft, caret, confirmed, locked, placeCaret, providerCommands }: ComposerMenusInput) {
  const roster = useRoster()
  const backlog = useBacklog()
  const artifacts = useArtifacts()
  const projects = useProjects()
  const listboxId = useId()
  const menuDismissed = ref(false)
  const highlightedIndex = ref(0)
  const projectFileMatches = ref<ProjectFileEntry[]>([])
  let filesSeq = 0

  const mentionMatch = computed<TriggerMatch | null>(() => findTrigger(draft.value, caret.value, MENTION_TRIGGER))
  const taskMatch = computed<TriggerMatch | null>(() => findTaskTrigger(draft.value, caret.value))
  const commandMatch = computed<TriggerMatch | null>(() => findCommandTrigger(draft.value, caret.value))
  const menuKind = computed<'command' | 'mention' | 'task' | null>(() =>
    commandMatch.value ? 'command' : mentionMatch.value ? 'mention' : taskMatch.value ? 'task' : null,
  )
  const activeMatch = computed(() => commandMatch.value ?? mentionMatch.value ?? taskMatch.value)
  const mentionQuery = computed<string | null>(() => mentionMatch.value?.query ?? null)
  const mentionMatches = computed<AgentProfile[]>(() => {
    const query = mentionQuery.value
    if (query === null) {
      return []
    }
    const prefix = normalizeName(query)
    return roster.agents.filter((agent) => normalizeName(agent.name).startsWith(prefix))
  })

  watch(
    [mentionQuery, () => projects.selected?.id],
    async ([query, projectId]) => {
      const seq = (filesSeq += 1)
      if (query === null || projectId === undefined) {
        projectFileMatches.value = []
        return
      }
      try {
        const files = await fetchProjectFiles(projectId, query, MAX_GROUPED_FILES)
        if (seq === filesSeq) projectFileMatches.value = files
      } catch {
        if (seq === filesSeq) projectFileMatches.value = []
      }
    },
    { immediate: true },
  )

  function filterTasks(rawQuery: string, limit: number): BacklogItem[] {
    const query = rawQuery.trim().toLowerCase()
    const items = backlog.items.filter((item) => !item.error)
    if (query === '') {
      return items.slice(0, limit)
    }
    const scored = items
      .map((item) => {
        const pub = item.publicId?.toLowerCase() ?? ''
        const id = item.id.toLowerCase()
        const title = item.title.toLowerCase()
        if (pub === query || id === query) return { item, rank: 0 }
        if (pub.startsWith(query) || id.startsWith(query)) return { item, rank: 1 }
        if (pub.includes(query) || id.includes(query)) return { item, rank: 2 }
        if (title.includes(query)) return { item, rank: 3 }
        return null
      })
      .filter((entry): entry is { item: BacklogItem; rank: number } => entry !== null)
    scored.sort((a, b) => a.rank - b.rank)
    return scored.slice(0, limit).map((entry) => entry.item)
  }

  const taskMatches = computed<BacklogItem[]>(() => {
    const match = taskMatch.value
    if (match === null) {
      return []
    }
    return filterTasks(match.query, MAX_TASK_MENTION_RESULTS)
  })

  const mentionItems = computed<MentionMenuItem[]>(() => {
    const query = mentionQuery.value
    if (query === null) {
      return []
    }
    const q = query.trim().toLowerCase()
    const items: MentionMenuItem[] = []

    for (const agent of mentionMatches.value.slice(0, MAX_GROUPED_AGENTS)) {
      items.push({ kind: 'agent', id: `agent-${agent.id}`, agent })
    }

    const artifactCandidates = [
      ...artifacts.documents.map((doc) => ({ id: doc.id, title: doc.title, kind: doc.kind })),
      ...backlog.items
        .filter((item) => planArtifactId(item.id) in artifacts.planUpdatedAt)
        .map((item) => ({ id: planArtifactId(item.id), title: item.title, kind: 'plano' })),
    ]
    const matchedArtifacts = artifactCandidates
      .filter((art) => q === '' || art.title.toLowerCase().includes(q) || art.id.toLowerCase().includes(q))
      .slice(0, MAX_GROUPED_ARTIFACTS)
    for (const artifact of matchedArtifacts) {
      items.push({ kind: 'artifact', id: `artifact-${artifact.id}`, artifact })
    }

    const matchedGroups = artifacts.groups
      .filter((group) => q === '' || group.name.toLowerCase().includes(q) || group.id.toLowerCase().includes(q))
      .slice(0, MAX_GROUPED_GROUPS)
    for (const group of matchedGroups) {
      items.push({ kind: 'artifactGroup', id: `group-${group.id}`, group })
    }

    for (const task of filterTasks(query, MAX_GROUPED_TASKS)) {
      items.push({ kind: 'task', id: `task-${task.id}`, task })
    }

    for (const file of projectFileMatches.value.slice(0, MAX_GROUPED_FILES)) {
      items.push({ kind: 'file', id: `file-${file.path}`, file })
    }

    return items
  })
  const commandMatches = computed<MenuCommand[]>(() => {
    const match = commandMatch.value
    if (match === null) {
      return []
    }
    const prefix = match.query.toLowerCase()
    const native = providerCommands?.value
    if (!native) return SLASH_COMMANDS.filter((command) => command.id.startsWith(prefix))
    const named = native.map((command) => ({ command, at: command.id.toLowerCase().indexOf(prefix) }))
    return [
      ...named.filter(({ at }) => at === 0),
      ...named.filter(({ at }) => at > 0),
    ].map(({ command }) => command)
  })
  const menuCount = computed(() => {
    if (menuKind.value === 'command') return commandMatches.value.length
    if (menuKind.value === 'task') return taskMatches.value.length
    return mentionItems.value.length
  })
  const highlighted = computed<MentionMenuItem | MenuCommand | BacklogItem | undefined>(() => {
    if (menuKind.value === 'command') return commandMatches.value.at(highlightedIndex.value)
    if (menuKind.value === 'task') return taskMatches.value.at(highlightedIndex.value)
    return mentionItems.value.at(highlightedIndex.value)
  })
  const menuOpen = computed(() => activeMatch.value !== null && !menuDismissed.value && !locked.value)
  const activeOptionId = computed(() =>
    menuOpen.value && highlighted.value ? `${listboxId}-${highlighted.value.id}` : undefined,
  )

  watch([menuKind, () => activeMatch.value?.query], () => {
    menuDismissed.value = false
    highlightedIndex.value = 0
  })

  function applyMention(next: { text: string; caret: number }, agent: AgentProfile): void {
    draft.value = next.text
    caret.value = next.caret
    confirmed.value = new Set(confirmed.value).add(agent.id)
    void placeCaret(next.caret)
  }

  function chooseMentionAgent(agent: AgentProfile): void {
    const trigger = mentionMatch.value
    if (trigger === null) {
      return
    }
    applyMention(insertMention(draft.value, trigger, caret.value, agent.name), agent)
  }

  function chooseMentionTask(task: BacklogItem): void {
    const trigger = taskMatch.value
    if (trigger === null) {
      return
    }
    const next = insertTaskMention(draft.value, trigger, caret.value, task.publicId ?? task.id)
    draft.value = next.text
    caret.value = next.caret
    void placeCaret(next.caret)
  }

  function chooseCommand(command: MenuCommand): void {
    const trigger = commandMatch.value
    if (trigger === null || !command.enabled) {
      return
    }
    const suffix = command.id === 'btw' ? ' @' : ' '
    const next = replaceTrigger(draft.value, trigger, caret.value, `${COMMAND_TRIGGER}${command.id}${suffix}`)
    draft.value = next.text
    caret.value = next.caret
    void placeCaret(next.caret)
  }

  function chooseMentionItem(item: MentionMenuItem): void {
    const trigger = mentionMatch.value
    if (trigger === null) {
      return
    }
    if (item.kind === 'agent') {
      applyMention(insertMention(draft.value, trigger, caret.value, item.agent.name), item.agent)
      return
    }
    let token = ''
    if (item.kind === 'task') {
      token = `#${item.task.publicId ?? item.task.id} `
    } else if (item.kind === 'artifact') {
      token = `${artifactToken(item.artifact.id)} `
    } else if (item.kind === 'artifactGroup') {
      token = `${groupToken(item.group.id)} `
    } else {
      token = `${fileToken(item.file.path)} `
    }
    const next = replaceTrigger(draft.value, trigger, caret.value, token)
    draft.value = next.text
    caret.value = next.caret
    void placeCaret(next.caret)
  }

  function chooseHighlighted(item: MentionMenuItem | MenuCommand | BacklogItem): void {
    if ('kind' in item) {
      chooseMentionItem(item)
    } else if ('title' in item) {
      chooseMentionTask(item)
    } else {
      chooseCommand(item)
    }
  }

  function insertAtCaret(agent: AgentProfile): void {
    const before = draft.value.slice(0, caret.value)
    const separator = before === '' || /\s$/.test(before) ? '' : ' '
    const start = before.length + separator.length
    const text = before + separator + draft.value.slice(caret.value)
    applyMention(insertMention(text, { start, query: '' }, start, agent.name), agent)
  }

  function dismissMenu(): void {
    menuDismissed.value = true
  }

  function moveHighlight(step: number): void {
    const count = menuCount.value
    if (count === 0) {
      return
    }
    highlightedIndex.value = (highlightedIndex.value + step + count) % count
  }

  function handleMenuKey(event: KeyboardEvent): void {
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault()
        moveHighlight(1)
        break
      case 'ArrowUp':
        event.preventDefault()
        moveHighlight(-1)
        break
      case 'Tab':
        if (menuCount.value === 0) {
          break
        }
        event.preventDefault()
        moveHighlight(event.shiftKey ? -1 : 1)
        break
      case 'Enter': {
        const item = highlighted.value
        // A lista do provedor pode falhar ou demorar: o comando digitado por inteiro segue para ele assim mesmo.
        if (item === undefined && providerCommands?.value && menuKind.value === 'command') break
        // Enter com a lista aberta nunca envia, mesmo sem resultado.
        event.preventDefault()
        if (item !== undefined) {
          chooseHighlighted(item)
        }
        break
      }
      case 'Escape':
        event.preventDefault()
        dismissMenu()
        break
    }
  }

  function onKeydown(event: KeyboardEvent): void {
    if (menuOpen.value) {
      handleMenuKey(event)
    }
  }

  return {
    menuKind,
    activeMatch,
    mentionMatches,
    mentionItems,
    taskMatches,
    commandMatches,
    menuCount,
    highlightedIndex,
    menuOpen,
    activeOptionId,
    listboxId,
    chooseMentionAgent,
    chooseMentionItem,
    chooseMentionTask,
    chooseCommand,
    insertAtCaret,
    dismissMenu,
    onKeydown,
  }
}
