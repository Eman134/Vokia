import { computed, watch } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import type { ArtifactSummary } from '../artifacts/artifactApi'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useProjects } from '../projects/useProjects'
import { useSidePanel } from '../sidePanel/useSidePanel'
import { useFeed } from '../team/useFeed'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { useWorkHub } from './useWorkHub'

const PROTOTYPE_KIND = 'prototipo'
const SPLIT_HALF_PCT = 50

interface ActiveThreadScope {
  key: string
  kind: 'room' | 'card'
  projectId: number | null
  roomId?: string
  itemId?: string
}

export function findPrototypeForThread(
  documents: readonly ArtifactSummary[],
  thread: Pick<ActiveThreadScope, 'kind' | 'roomId' | 'itemId'>,
): ArtifactSummary | null {
  const matches = documents.filter((doc) => {
    if (doc.kind !== PROTOTYPE_KIND || doc.archivedAt) return false
    if (thread.kind === 'room') return Boolean(thread.roomId) && doc.originRoomId === thread.roomId
    return Boolean(thread.itemId) && doc.itemId === thread.itemId
  })
  if (matches.length === 0) return null
  return matches.reduce((latest, candidate) => (candidate.updatedAt > latest.updatedAt ? candidate : latest))
}

export function useThreadPrototypePanel(): void {
  const navigation = useNavigation()
  const workHub = useWorkHub()
  const feed = useFeed()
  const projects = useProjects()
  const artifacts = useArtifacts()
  const sidePanel = useSidePanel()
  const tree = useWorkspaceTree()

  // Guarda os protótipos já abertos automaticamente na thread atual para não reabrir após fechamento manual.
  let currentThreadKey: string | null = null
  const openedInThread = new Set<string>()

  const activeThread = computed<ActiveThreadScope | null>(() => {
    if (navigation.conversationOpen && feed.screen.kind === 'thread') {
      const projectId = projects.selected?.id ?? null
      return {
        key: `card:${projectId ?? 'none'}:${feed.screen.itemId}`,
        kind: 'card',
        projectId,
        itemId: feed.screen.itemId,
      }
    }
    if (!navigation.conversationOpen && workHub.selectedRoom) {
      const room = workHub.selectedRoom
      return {
        key: `room:${room.id}`,
        kind: 'room',
        projectId: room.projectId ?? projects.selected?.id ?? null,
        roomId: room.id,
      }
    }
    return null
  })

  function ensureSplitHalf(): void {
    if (tree.editorLayout !== 'split') tree.setEditorLayout('split')
    if (Math.round(tree.editorWidthPct) !== SPLIT_HALF_PCT) tree.setEditorWidthPct(SPLIT_HALF_PCT)
    if (!tree.visible && tree.available) sidePanel.openFiles()
  }

  watch(
    () => [activeThread.value?.key ?? null, activeThread.value?.projectId ?? null, projects.selected?.id ?? null] as const,
    ([threadKey, threadProjectId, selectedProjectId]) => {
      if (threadKey !== currentThreadKey) {
        currentThreadKey = threadKey
        openedInThread.clear()
      }
      if (
        threadKey !== null &&
        threadProjectId !== null &&
        threadProjectId === selectedProjectId &&
        artifacts.loadedProjectId !== threadProjectId &&
        !artifacts.loading
      ) {
        void artifacts.load(threadProjectId)
      }
    },
    { immediate: true },
  )

  const threadPrototype = computed<ArtifactSummary | null>(() => {
    const thread = activeThread.value
    if (!thread) return null
    if (thread.projectId !== null && artifacts.loadedProjectId !== thread.projectId) return null
    return findPrototypeForThread(artifacts.documents, thread)
  })

  watch(
    () => [activeThread.value?.key ?? null, threadPrototype.value?.id ?? null] as const,
    ([threadKey, prototypeId]) => {
      const thread = activeThread.value
      if (!threadKey || !prototypeId || !thread) return
      if (openedInThread.has(prototypeId)) return
      openedInThread.add(prototypeId)
      void sidePanel.openArtifact(prototypeId, thread.projectId)
      ensureSplitHalf()
    },
    { immediate: true },
  )
}
