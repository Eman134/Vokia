<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Folder, Pin, Settings, Trash2 } from 'lucide-vue-next'
import type { Project } from '../../features/projects/projectsApi'
import { useProjectActions } from '../../features/projects/useProjectActions'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import UiButton from '../../ui/UiButton.vue'
import { PAGE_LABELS } from '../railNav'
import { POPOVER_DIVIDER_CLASSES, POPOVER_ROW_CLASSES } from './sidebarClasses'

const MENU_WIDTH = 176
const MENU_HEIGHT = 176
const VIEWPORT_PADDING = 8

const props = defineProps<{ project: Project; anchor: DOMRect }>()
const emit = defineEmits<{ close: []; done: [] }>()

const { t } = useI18n()
const actions = useProjectActions()
const menu = ref<HTMLElement>()
const confirming = ref(false)
const cancelButton = ref<{ $el: HTMLElement } | null>(null)
const left = Math.max(VIEWPORT_PADDING, Math.min(props.anchor.left, window.innerWidth - MENU_WIDTH - VIEWPORT_PADDING))
const top = Math.max(VIEWPORT_PADDING, Math.min(props.anchor.bottom + 4, window.innerHeight - MENU_HEIGHT - VIEWPORT_PADDING))

function run(action: () => unknown): void {
  void action()
  emit('done')
}

// Cancelar recebe o foco: Enter sem querer nunca exclui o projeto.
async function askRemoval(): Promise<void> {
  confirming.value = true
  await nextTick()
  cancelButton.value?.$el.focus()
}

function onPointerDown(event: PointerEvent): void {
  if (!(event.target instanceof Node && menu.value?.contains(event.target))) emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  event.stopPropagation()
  if (event.key === 'Escape') {
    emit('close')
  } else if (moveFocusInContainer(menu.value ?? null, '[role="menuitem"]', event.key)) {
    event.preventDefault()
  }
}

onMounted(async () => {
  document.addEventListener('pointerdown', onPointerDown, true)
  await nextTick()
  menu.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
})
onUnmounted(() => document.removeEventListener('pointerdown', onPointerDown, true))
</script>

<template>
  <div
    ref="menu"
    role="menu"
    data-testid="sidebar-project-actions"
    :aria-label="project.name"
    :style="{ left: `${left}px`, top: `${top}px`, width: `${MENU_WIDTH}px` }"
    class="fixed z-70 flex flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
    @keydown="onKeydown"
  >
    <template v-if="confirming">
      <p class="px-2 py-1 text-caption text-muted">{{ t('projects.edit.deleteMessage') }}</p>
      <div class="flex flex-col gap-1">
        <UiButton ref="cancelButton" variant="quiet" size="sm" data-testid="confirm-cancel" @press="emit('close')">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="danger" size="sm" data-testid="confirm-accept" @press="run(() => actions.remove(project))">{{ t('projects.edit.deleteConfirm') }}</UiButton>
      </div>
    </template>
    <template v-else>
      <button v-if="actions.canPin(project)" type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="run(() => actions.togglePin(project))">
        <Pin class="size-3.5 shrink-0 text-muted" />
        {{ project.pinned ? t('projects.unpin') : t('projects.pin') }}
      </button>
      <button v-if="project.path.trim() !== ''" type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="run(() => actions.openFiles(project))">
        <Folder class="size-3.5 shrink-0 text-muted" />
        {{ t('workspaceTree.toggleLabel') }}
      </button>
      <button type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="run(actions.openSettings)">
        <Settings class="size-3.5 shrink-0 text-muted" />
        {{ PAGE_LABELS.config }}
      </button>
      <div :class="POPOVER_DIVIDER_CLASSES" />
      <button type="button" role="menuitem" :class="[POPOVER_ROW_CLASSES, 'text-danger! hover:bg-danger/10!']" @click="askRemoval">
        <Trash2 class="size-3.5 shrink-0" />
        {{ t('common.delete') }}
      </button>
    </template>
  </div>
</template>
