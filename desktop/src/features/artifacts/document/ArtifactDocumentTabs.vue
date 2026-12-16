<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { ArtifactTab } from '../artifactApi'

const props = defineProps<{
  tabs: ArtifactTab[]
  activeTabId: string
  disabled?: boolean
}>()

const emit = defineEmits<{
  select: [id: string]
  add: [title: string]
  rename: [id: string, title: string]
  remove: [id: string]
}>()

const { t } = useI18n()
const editingId = ref<string | null>(null)
const draftTitle = ref('')

function startRename(tab: ArtifactTab): void {
  if (props.disabled) return
  editingId.value = tab.id
  draftTitle.value = tab.title
}

function commitRename(id: string): void {
  const next = draftTitle.value.trim()
  editingId.value = null
  if (next) emit('rename', id, next)
}

function addTab(): void {
  if (props.disabled) return
  emit('add', t('artifacts.document.tabs.defaultNewTitle', { n: props.tabs.length + 1 }))
}
</script>

<template>
  <div
    class="flex items-center gap-1 overflow-x-auto border-b border-line pb-0"
    role="tablist"
    :aria-label="t('artifacts.document.tabs.ariaLabel')"
    data-testid="artifact-tabs-bar"
  >
    <div
      v-for="tab in tabs"
      :key="tab.id"
      class="group/tab flex shrink-0 items-center"
    >
      <input
        v-if="editingId === tab.id"
        v-model="draftTitle"
        type="text"
        class="my-1 h-7 w-36 rounded-sm border border-accent bg-surface px-2 text-small text-ink outline-none"
        @blur="commitRename(tab.id)"
        @keydown.enter.prevent="commitRename(tab.id)"
        @keydown.esc.prevent="editingId = null"
      />
      <button
        v-else
        type="button"
        role="tab"
        :aria-selected="activeTabId === tab.id"
        :data-tab-id="tab.id"
        :class="[
          'inline-flex h-9 cursor-pointer items-center gap-1.5 border-b-2 px-3 text-small transition-colors',
          INK_FOCUS_CLASSES,
          activeTabId === tab.id
            ? 'border-accent font-semibold text-ink'
            : 'border-transparent text-muted hover:bg-hover hover:text-ink',
        ]"
        @click="emit('select', tab.id)"
        @dblclick="startRename(tab)"
      >
        <span class="max-w-44 truncate">{{ tab.title }}</span>
        <span
          v-if="tabs.length > 1 && !disabled"
          role="button"
          tabindex="0"
          :aria-label="t('artifacts.document.tabs.closeAria', { title: tab.title })"
          class="ml-0.5 rounded-sm px-1 text-tiny text-muted opacity-0 transition-opacity hover:bg-hover hover:text-danger group-hover/tab:opacity-100"
          @click.stop="emit('remove', tab.id)"
          @keydown.enter.stop.prevent="emit('remove', tab.id)"
        >
          ×
        </span>
      </button>
    </div>

    <button
      type="button"
      :disabled="disabled"
      data-testid="artifact-add-tab"
      :class="`ml-1 inline-flex h-7 shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-dashed border-line px-2 text-meta text-muted transition-colors hover:border-graphite hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`"
      @click="addTab"
    >
      + {{ t('artifacts.document.tabs.add') }}
    </button>
  </div>
</template>
