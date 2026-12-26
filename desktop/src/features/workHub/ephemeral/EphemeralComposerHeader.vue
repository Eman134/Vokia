<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Clock, Eraser, Hash, MessageSquare, Pencil, Search, X } from 'lucide-vue-next'
import type { EphemeralRoom } from './ephemeralApi'

const props = defineProps<{
  room: EphemeralRoom
  searchOpen: boolean
  searchQuery: string
}>()

const emit = defineEmits<{
  'update:searchOpen': [open: boolean]
  'update:searchQuery': [query: string]
  rename: [title: string]
  clear: []
}>()

const { t } = useI18n()
const editingTitle = ref(false)
const titleDraft = ref('')
const titleInput = ref<HTMLInputElement>()
const searchInput = ref<HTMLInputElement>()

function startRenameTitle(): void {
  titleDraft.value = props.room.title
  editingTitle.value = true
  void nextTick(() => {
    titleInput.value?.focus()
    titleInput.value?.select()
  })
}

function commitRenameTitle(): void {
  if (!editingTitle.value) return
  editingTitle.value = false
  const next = titleDraft.value.trim()
  if (next && next !== props.room.title) {
    emit('rename', next)
  }
}

function cancelRenameTitle(): void {
  editingTitle.value = false
}

function toggleSearch(): void {
  const next = !props.searchOpen
  emit('update:searchOpen', next)
  if (next) void nextTick(() => searchInput.value?.focus())
}

function closeSearch(): void {
  emit('update:searchOpen', false)
  emit('update:searchQuery', '')
}

function focusSearch(): void {
  emit('update:searchOpen', true)
  void nextTick(() => searchInput.value?.focus())
}

defineExpose({ focusSearch })
</script>

<template>
  <div class="flex items-center justify-between gap-2 border-b border-line px-4 py-2">
    <div class="group/title flex min-w-0 items-center gap-2">
      <Hash v-if="room.kind === 'channel'" class="size-3.5 shrink-0 text-muted" />
      <Clock v-else-if="room.isTemporary" class="size-3.5 shrink-0 text-muted" />
      <MessageSquare v-else class="size-3.5 shrink-0 text-accent" />
      <input
        v-if="editingTitle"
        ref="titleInput"
        v-model="titleDraft"
        type="text"
        maxlength="80"
        class="h-6 min-w-0 flex-1 rounded-sm border border-accent bg-surface px-1.5 text-caption font-semibold text-ink outline-none"
        @keydown.enter.prevent="commitRenameTitle()"
        @keydown.esc.prevent="cancelRenameTitle()"
        @blur="commitRenameTitle()"
      />
      <template v-else>
        <h2
          class="cursor-pointer truncate text-caption font-semibold text-ink hover:underline"
          :title="t('common.rename')"
          @click="startRenameTitle"
        >
          {{ room.title }}
        </h2>
        <button
          type="button"
          class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover/title:opacity-100 focus-visible:opacity-100"
          :title="t('common.rename')"
          :aria-label="t('common.rename')"
          @click="startRenameTitle"
        >
          <Pencil class="size-3" />
        </button>
      </template>
    </div>
    <div class="flex items-center gap-1.5">
      <button
        type="button"
        :title="t('workHub.searchPlaceholder')"
        :aria-label="t('workHub.searchPlaceholder')"
        class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="toggleSearch"
      >
        <Search class="size-3.5" />
      </button>
      <button
        type="button"
        :title="t('workHub.clearContext')"
        :aria-label="t('workHub.clearContext')"
        class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="emit('clear')"
      >
        <Eraser class="size-3.5" />
        <span>/clear</span>
      </button>
    </div>
  </div>

  <div
    v-if="searchOpen"
    class="flex items-center gap-2 border-b border-line bg-surface px-4 py-1.5"
  >
    <Search class="size-3.5 shrink-0 text-muted" />
    <input
      ref="searchInput"
      :value="searchQuery"
      type="text"
      :placeholder="t('workHub.searchPlaceholder')"
      class="min-w-0 flex-1 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
      @input="emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
      @keydown.esc.prevent="closeSearch"
    />
    <button
      type="button"
      :aria-label="t('common.close')"
      class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
      @click="closeSearch"
    >
      <X class="size-3.5" />
    </button>
  </div>
</template>
