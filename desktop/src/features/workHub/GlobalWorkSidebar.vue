<script setup lang="ts">
import { computed, ref } from 'vue'
import { Hash, MessageSquare, MessageSquareDashed, Plus, Search } from 'lucide-vue-next'
import type { EphemeralCreateMode } from './ephemeral/NewEphemeralDialog.vue'
import type { EphemeralRoom, GlobalActiveThread } from './ephemeral/ephemeralApi'

const props = defineProps<{
  threads: GlobalActiveThread[]
  ephemeralRooms: EphemeralRoom[]
  selectedThreadKey: string | null
  selectedEphemeralId: string | null
  projectFilterId: number | null
}>()

const emit = defineEmits<{
  selectThread: [thread: GlobalActiveThread]
  selectEphemeral: [room: EphemeralRoom]
  newRoom: [mode: EphemeralCreateMode]
  'update:projectFilterId': [projectId: number | null]
}>()

const search = ref('')

const temporaryRooms = computed(() =>
  props.ephemeralRooms.filter((r) => r.isTemporary),
)
const savedFreeThreads = computed(() =>
  props.ephemeralRooms.filter((r) => !r.isTemporary),
)

const projectOptions = computed(() => {
  const map = new Map<number, { id: number; name: string; color: string | null }>()
  for (const t of props.threads) {
    if (!map.has(t.projectId)) {
      map.set(t.projectId, { id: t.projectId, name: t.projectName, color: t.projectColor })
    }
  }
  return Array.from(map.values())
})

const filteredThreads = computed(() => {
  const q = search.value.trim().toLowerCase()
  return props.threads.filter((t) => {
    if (props.projectFilterId !== null && t.projectId !== props.projectFilterId) return false
    if (!q) return true
    return (
      t.title.toLowerCase().includes(q) ||
      t.projectName.toLowerCase().includes(q) ||
      t.lastMessagePreview.toLowerCase().includes(q)
    )
  })
})

const groups = computed(() => {
  const defs = [
    { id: 'in-progress', label: 'In progress' },
    { id: 'in-review', label: 'In review' },
    { id: 'ready', label: 'Ready' },
    { id: 'recent', label: 'Recent' },
  ] as const
  return defs
    .map((g) => ({
      ...g,
      items: filteredThreads.value.filter((t) => t.statusGroup === g.id),
    }))
    .filter((g) => g.items.length > 0)
})

function threadKey(t: GlobalActiveThread): string {
  return `${t.projectId}:${t.itemId}`
}
</script>

<template>
  <aside class="flex w-full shrink-0 flex-col gap-3 overflow-y-auto rounded-md border border-line bg-surface p-2.5 @2xl/page:w-76">
    <div class="relative">
      <Search class="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
      <input
        v-model="search"
        type="text"
        placeholder="Buscar threads ou projetos..."
        class="w-full rounded-md border border-line bg-surface-2 py-1.5 pr-2.5 pl-8 text-caption text-ink outline-none focus:border-accent"
      />
    </div>

    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between px-1">
        <span class="text-tiny font-semibold uppercase tracking-wide text-muted">Temporary</span>
        <div class="flex items-center gap-1">
          <button
            type="button"
            title="Novo chat rápido temporário"
            class="inline-flex cursor-pointer items-center gap-0.5 rounded px-1.5 py-0.5 text-tiny text-muted hover:bg-hover hover:text-ink"
            @click="emit('newRoom', 'chat')"
          >
            <Plus class="size-3" />
            <span>Chat</span>
          </button>
          <button
            type="button"
            title="Novo canal temporário"
            class="inline-flex cursor-pointer items-center gap-0.5 rounded px-1.5 py-0.5 text-tiny text-muted hover:bg-hover hover:text-ink"
            @click="emit('newRoom', 'channel')"
          >
            <Plus class="size-3" />
            <span>Canal</span>
          </button>
        </div>
      </div>

      <button
        v-for="room in temporaryRooms"
        :key="room.id"
        type="button"
        :class="[
          'flex cursor-pointer items-center gap-2 rounded-md border border-dashed px-2.5 py-1.5 text-left transition-colors',
          selectedEphemeralId === room.id
            ? 'border-accent bg-accent-soft/70 text-ink'
            : 'border-line/80 bg-surface-2/40 text-muted hover:bg-hover hover:text-ink',
        ]"
        @click="emit('selectEphemeral', room)"
      >
        <Hash v-if="room.kind === 'channel'" class="size-3.5 shrink-0" />
        <MessageSquareDashed v-else class="size-3.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate text-caption font-medium text-ink">{{ room.title }}</span>
        <span v-if="room.providerId" class="shrink-0 font-mono text-tiny text-faint">{{ room.providerId }}</span>
      </button>

      <p v-if="temporaryRooms.length === 0" class="px-2 py-1 text-tiny text-faint">
        Nenhum chat temporário ativo.
      </p>
    </div>

    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between px-1">
        <span class="text-tiny font-semibold uppercase tracking-wide text-muted">Threads livres</span>
        <button
          type="button"
          title="Nova thread livre (sem card)"
          class="inline-flex cursor-pointer items-center gap-0.5 rounded px-1.5 py-0.5 text-tiny text-muted hover:bg-hover hover:text-ink"
          @click="emit('newRoom', 'thread')"
        >
          <Plus class="size-3" />
          <span>Nova thread</span>
        </button>
      </div>

      <button
        v-for="room in savedFreeThreads"
        :key="room.id"
        type="button"
        :class="[
          'flex cursor-pointer items-center gap-2 rounded-md border px-2.5 py-1.5 text-left transition-colors',
          selectedEphemeralId === room.id
            ? 'border-accent bg-accent-soft/70 text-ink'
            : 'border-transparent hover:border-line hover:bg-hover/70',
        ]"
        @click="emit('selectEphemeral', room)"
      >
        <MessageSquare class="size-3.5 shrink-0 text-accent" />
        <span class="min-w-0 flex-1 truncate text-caption font-medium text-ink">{{ room.title }}</span>
      </button>

      <p v-if="savedFreeThreads.length === 0" class="px-2 py-1 text-tiny text-faint">
        Nenhuma thread livre salva ainda.
      </p>
    </div>

    <div v-if="projectOptions.length > 1" class="flex flex-wrap gap-1 px-0.5">
      <button
        type="button"
        :class="[
          'cursor-pointer rounded-full px-2 py-0.5 text-tiny transition-colors',
          projectFilterId === null ? 'bg-ink text-bg font-medium' : 'bg-surface-2 text-muted hover:text-ink',
        ]"
        @click="emit('update:projectFilterId', null)"
      >
        Todos
      </button>
      <button
        v-for="proj in projectOptions"
        :key="proj.id"
        type="button"
        :class="[
          'cursor-pointer rounded-full px-2 py-0.5 text-tiny transition-colors',
          projectFilterId === proj.id ? 'bg-ink text-bg font-medium' : 'bg-surface-2 text-muted hover:text-ink',
        ]"
        @click="emit('update:projectFilterId', proj.id)"
      >
        {{ proj.name }}
      </button>
    </div>

    <div class="flex flex-col gap-3">
      <div v-for="group in groups" :key="group.id" class="flex flex-col gap-1">
        <div class="flex items-center justify-between px-1">
          <span class="text-tiny font-semibold uppercase tracking-wide text-muted">{{ group.label }}</span>
          <span class="text-tiny text-faint">{{ group.items.length }}</span>
        </div>

        <button
          v-for="thread in group.items"
          :key="threadKey(thread)"
          type="button"
          :class="[
            'flex cursor-pointer flex-col gap-1 rounded-md border px-2.5 py-2 text-left transition-colors',
            selectedThreadKey === threadKey(thread)
              ? 'border-accent bg-accent-soft/60'
              : 'border-transparent hover:border-line hover:bg-hover/70',
          ]"
          @click="emit('selectThread', thread)"
        >
          <div class="flex items-center justify-between gap-1.5">
            <span class="rounded bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted">
              {{ thread.projectName }}
            </span>
            <span class="truncate text-tiny text-faint">{{ thread.publicId || thread.itemId }}</span>
          </div>
          <span class="line-clamp-1 text-caption font-medium text-ink">{{ thread.title }}</span>
          <span v-if="thread.lastMessagePreview" class="line-clamp-1 text-tiny text-muted">
            {{ thread.lastMessagePreview }}
          </span>
        </button>
      </div>

      <p v-if="groups.length === 0" class="px-2 py-4 text-center text-caption text-muted">
        Nenhuma thread de card ativa encontrada.
      </p>
    </div>
  </aside>
</template>
