<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import Conversation from '../team/Conversation.vue'
import { useFeed } from '../team/useFeed'
import EphemeralConversation from './ephemeral/EphemeralConversation.vue'
import PromoteEphemeralDialog from './ephemeral/PromoteEphemeralDialog.vue'
import {
  listGlobalActiveThreads,
  type EphemeralRoom,
  type GlobalActiveThread,
  type PromoteEphemeralResult,
} from './ephemeral/ephemeralApi'
import { useEphemeral } from './ephemeral/useEphemeral'
import GlobalWorkSidebar from './GlobalWorkSidebar.vue'

const projects = useProjects()
const backlog = useBacklog()
const navigation = useNavigation()
const feed = useFeed()
const ephemeral = useEphemeral()

const threads = ref<GlobalActiveThread[]>([])
const selectedThread = ref<GlobalActiveThread | null>(null)
const selectedEphemeralId = ref<string | null>(null)
const projectFilterId = ref<number | null>(null)
const promoteTarget = ref<EphemeralRoom | null>(null)
const switchingProject = ref(false)

const selectedThreadKey = computed(() =>
  selectedThread.value ? `${selectedThread.value.projectId}:${selectedThread.value.itemId}` : null,
)
const selectedEphemeralRoom = computed(
  () => ephemeral.rooms.find((r) => r.id === selectedEphemeralId.value) ?? null,
)

async function showRealThread(thread: GlobalActiveThread): Promise<void> {
  selectedEphemeralId.value = null
  selectedThread.value = thread
  if (projects.selected?.id !== thread.projectId) {
    switchingProject.value = true
    try {
      await projects.select(thread.projectId)
    } finally {
      switchingProject.value = false
    }
  }
  feed.showScreen({ kind: 'thread', itemId: thread.itemId })
}

async function loadAll(): Promise<void> {
  const [loadedThreads] = await Promise.all([
    listGlobalActiveThreads(),
    ephemeral.loadRooms(),
  ])
  threads.value = loadedThreads
  if (!selectedThread.value && !selectedEphemeralId.value) {
    if (ephemeral.rooms.length > 0) {
      selectedEphemeralId.value = ephemeral.rooms[0].id
    } else if (loadedThreads.length > 0) {
      await showRealThread(loadedThreads[0])
    } else {
      await createInstant('chat')
    }
  }
}

onMounted(() => {
  void loadAll()
})

function onSelectThread(thread: GlobalActiveThread): void {
  void showRealThread(thread)
}

function onSelectEphemeral(room: EphemeralRoom): void {
  selectedThread.value = null
  selectedEphemeralId.value = room.id
}

async function createInstant(kind: 'chat' | 'channel'): Promise<void> {
  const room = await ephemeral.create({
    kind,
    title: kind === 'channel' ? 'Novo canal' : 'Nova thread',
    projectId: null,
    members: [],
    isTemporary: false,
    providerId: 'claude',
    model: null,
  })
  selectedThread.value = null
  selectedEphemeralId.value = room.id
}

async function onDiscardRoom(room: EphemeralRoom): Promise<void> {
  await ephemeral.discard(room.id)
  if (selectedEphemeralId.value === room.id) {
    selectedEphemeralId.value = null
  }
}

async function onViewThreadCard(thread: GlobalActiveThread): Promise<void> {
  if (projects.selected?.id !== thread.projectId) {
    await projects.select(thread.projectId)
  }
  backlog.open(thread.itemId)
}

function onThreadRenamed(thread: GlobalActiveThread, title: string): void {
  const target = threads.value.find(
    (item) => item.projectId === thread.projectId && item.itemId === thread.itemId,
  )
  if (target) target.title = title
  if (
    selectedThread.value?.projectId === thread.projectId &&
    selectedThread.value?.itemId === thread.itemId
  ) {
    selectedThread.value = { ...selectedThread.value, title }
  }
}

async function onThreadStopped(): Promise<void> {
  threads.value = await listGlobalActiveThreads()
}

async function onThreadDeleted(thread: GlobalActiveThread): Promise<void> {
  threads.value = threads.value.filter(
    (item) => !(item.projectId === thread.projectId && item.itemId === thread.itemId),
  )
  if (
    selectedThread.value?.projectId === thread.projectId &&
    selectedThread.value?.itemId === thread.itemId
  ) {
    selectedThread.value = null
  }
  threads.value = await listGlobalActiveThreads()
}

async function onPromoted(result: PromoteEphemeralResult): Promise<void> {
  selectedEphemeralId.value = null
  promoteTarget.value = null
  await loadAll()
  const proj = projects.projects.find((p) => p.id === result.projectId)
  if (!proj) return
  await projects.select(proj.id)
  if (result.channelId) {
    await navigation.enterProject(proj)
    navigation.goTo('conversas')
    feed.showScreen({ kind: 'channel', channel: result.channelId })
  } else if (result.itemId) {
    const promoted = threads.value.find(
      (t) => t.projectId === result.projectId && t.itemId === result.itemId,
    )
    if (promoted) {
      await showRealThread(promoted)
    } else {
      feed.showScreen({ kind: 'thread', itemId: result.itemId })
    }
  }
}
</script>

<template>
  <section class="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper @2xl/page:flex-row">
    <GlobalWorkSidebar
      :threads="threads"
      :ephemeral-rooms="ephemeral.rooms"
      :selected-thread-key="selectedThreadKey"
      :selected-ephemeral-id="selectedEphemeralId"
      :project-filter-id="projectFilterId"
      @select-thread="onSelectThread"
      @select-ephemeral="onSelectEphemeral"
      @create-thread="createInstant('chat')"
      @create-channel="createInstant('channel')"
      @promote-room="promoteTarget = $event"
      @discard-room="onDiscardRoom"
      @view-thread-card="onViewThreadCard"
      @thread-renamed="onThreadRenamed"
      @thread-stopped="onThreadStopped"
      @thread-deleted="onThreadDeleted"
      @update:project-filter-id="projectFilterId = $event"
    />

    <EphemeralConversation
      v-if="selectedEphemeralRoom"
      :room="selectedEphemeralRoom"
    />

    <div
      v-else-if="selectedThread"
      class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper"
    >
      <Conversation v-if="!switchingProject" />
    </div>

    <PromoteEphemeralDialog
      :open="promoteTarget !== null"
      :room="promoteTarget"
      @close="promoteTarget = null"
      @promoted="onPromoted"
    />
  </section>
</template>
