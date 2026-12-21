<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ArrowUpRight, MessageSquareDashed, MessagesSquare } from 'lucide-vue-next'
import { useNavigation } from '../../shell/useNavigation'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import EphemeralConversation from './ephemeral/EphemeralConversation.vue'
import NewEphemeralDialog from './ephemeral/NewEphemeralDialog.vue'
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
const navigation = useNavigation()
const feed = useFeed()
const ephemeral = useEphemeral()

const threads = ref<GlobalActiveThread[]>([])
const selectedThread = ref<GlobalActiveThread | null>(null)
const selectedEphemeralId = ref<string | null>(null)
const projectFilterId = ref<number | null>(null)
const newDialogOpen = ref(false)
const newDialogKind = ref<'chat' | 'channel'>('chat')
const promoteTarget = ref<EphemeralRoom | null>(null)

const selectedThreadKey = computed(() =>
  selectedThread.value ? `${selectedThread.value.projectId}:${selectedThread.value.itemId}` : null,
)
const selectedEphemeralRoom = computed(
  () => ephemeral.rooms.find((r) => r.id === selectedEphemeralId.value) ?? null,
)

async function loadAll(): Promise<void> {
  const [loadedThreads] = await Promise.all([
    listGlobalActiveThreads(),
    ephemeral.loadRooms(),
  ])
  threads.value = loadedThreads
  if (!selectedThread.value && !selectedEphemeralId.value && loadedThreads.length > 0) {
    selectedThread.value = loadedThreads[0]
  }
}

onMounted(() => {
  void loadAll()
})

function onSelectThread(thread: GlobalActiveThread): void {
  selectedEphemeralId.value = null
  selectedThread.value = thread
}

function onSelectEphemeral(room: EphemeralRoom): void {
  selectedThread.value = null
  selectedEphemeralId.value = room.id
}

function openNewEphemeral(kind: 'chat' | 'channel'): void {
  newDialogKind.value = kind
  newDialogOpen.value = true
}

function onEphemeralCreated(room: EphemeralRoom): void {
  selectedThread.value = null
  selectedEphemeralId.value = room.id
}

async function openThreadInProject(thread: GlobalActiveThread): Promise<void> {
  const proj = projects.projects.find((p) => p.id === thread.projectId)
  if (!proj) return
  await projects.select(proj.id)
  await navigation.enterProject(proj)
  navigation.goTo('conversas')
  feed.showScreen({ kind: 'thread', itemId: thread.itemId })
}

async function onPromoted(result: PromoteEphemeralResult): Promise<void> {
  selectedEphemeralId.value = null
  promoteTarget.value = null
  await loadAll()
  const proj = projects.projects.find((p) => p.id === result.projectId)
  if (!proj) return
  await projects.select(proj.id)
  await navigation.enterProject(proj)
  navigation.goTo('conversas')
  if (result.channelId) {
    feed.showScreen({ kind: 'channel', channel: result.channelId })
  } else if (result.itemId) {
    feed.showScreen({ kind: 'thread', itemId: result.itemId })
  }
}
</script>

<template>
  <section :class="`flex h-full min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden ${PAGE_INSET_CLASSES}`">
    <UiPageHeader
      title="Work"
      subtitle="Threads ativas de todos os projetos e conversas temporárias isoladas."
    />

    <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden @2xl/page:flex-row">
      <GlobalWorkSidebar
        :threads="threads"
        :ephemeral-rooms="ephemeral.rooms"
        :selected-thread-key="selectedThreadKey"
        :selected-ephemeral-id="selectedEphemeralId"
        :project-filter-id="projectFilterId"
        @select-thread="onSelectThread"
        @select-ephemeral="onSelectEphemeral"
        @new-ephemeral="openNewEphemeral"
        @update:project-filter-id="projectFilterId = $event"
      />

      <EphemeralConversation
        v-if="selectedEphemeralRoom"
        :room="selectedEphemeralRoom"
        @promote="promoteTarget = $event"
        @discarded="selectedEphemeralId = null"
      />

      <section
        v-else-if="selectedThread"
        class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5"
      >
        <div class="flex flex-wrap items-start justify-between gap-3 border-b border-line pb-3">
          <div class="flex flex-col gap-1">
            <div class="flex items-center gap-2 text-tiny text-muted">
              <span class="rounded bg-surface-2 px-1.5 py-0.5 font-medium text-ink">
                {{ selectedThread.projectName }}
              </span>
              <span>{{ selectedThread.publicId || selectedThread.itemId }}</span>
              <span>·</span>
              <span>{{ selectedThread.column }}</span>
            </div>
            <h2 class="text-title font-semibold text-ink">{{ selectedThread.title }}</h2>
          </div>

          <UiButton variant="primary" size="sm" @press="openThreadInProject(selectedThread)">
            <ArrowUpRight class="size-3.5" />
            <span>Abrir no projeto</span>
          </UiButton>
        </div>

        <div class="flex flex-col gap-2 rounded-md border border-line bg-surface-2/60 p-4">
          <div class="flex items-center justify-between text-tiny text-muted">
            <span>Responsável / último agente: <strong class="text-ink">{{ selectedThread.activeAgent }}</strong></span>
            <span>{{ selectedThread.messageCount }} mensagem(ns)</span>
          </div>
          <p v-if="selectedThread.lastMessagePreview" class="whitespace-pre-wrap text-body text-ink">
            {{ selectedThread.lastMessagePreview }}
          </p>
          <p v-else class="text-caption text-muted">
            Sem mensagens recentes nesta thread.
          </p>
        </div>
      </section>

      <section
        v-else
        class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 rounded-md border border-line bg-surface p-6 text-center"
      >
        <MessagesSquare class="size-9 text-faint" />
        <p class="text-body font-medium text-ink">Selecione uma thread ou inicie uma conversa temporária</p>
        <div class="flex items-center gap-2">
          <UiButton variant="quiet" size="sm" @press="openNewEphemeral('chat')">
            <MessageSquareDashed class="size-3.5" />
            <span>Novo chat temporário</span>
          </UiButton>
          <UiButton variant="primary" size="sm" @press="openNewEphemeral('channel')">
            <span>Novo canal temporário</span>
          </UiButton>
        </div>
      </section>
    </div>

    <NewEphemeralDialog
      :open="newDialogOpen"
      :kind="newDialogKind"
      @close="newDialogOpen = false"
      @created="onEphemeralCreated"
    />

    <PromoteEphemeralDialog
      :open="promoteTarget !== null"
      :room="promoteTarget"
      @close="promoteTarget = null"
      @promoted="onPromoted"
    />
  </section>
</template>
