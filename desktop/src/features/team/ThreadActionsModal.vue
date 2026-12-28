<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  Check,
  FileText,
  Pencil,
  Pin,
  PinOff,
  RotateCcw,
  Square,
  Trash2,
} from 'lucide-vue-next'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useThreadActions } from './useThreadActions'
import { useDismiss } from '../../ui/useDismiss'
import { useRestoreFocus } from '../../ui/useRestoreFocus'

defineOptions({ name: 'ThreadActionsModal' })

export interface AnchorPosition {
  x: number
  y: number
}

type ModalMode = 'menu' | 'rename' | 'delete'

const MENU_WIDTH = 208
const VIEWPORT_PADDING = 8
const ESTIMATED_HEIGHT: Record<ModalMode, number> = {
  menu: 184,
  rename: 132,
  delete: 164,
}

const ITEM_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption font-medium transition-colors duration-150 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`
const DEFAULT_ITEM_CLASSES = 'text-ink hover:bg-hover [&_svg]:text-muted hover:[&_svg]:text-ink'
const WARN_ITEM_CLASSES = 'text-warn hover:bg-warn/10'
const DANGER_ITEM_CLASSES = 'text-danger hover:bg-danger/10'
const INPUT_CLASSES =
  'w-full rounded-md border border-line bg-surface-2 px-2.5 py-1.5 text-caption text-ink outline-none focus:border-accent'

const props = withDefaults(
  defineProps<{
    open: boolean
    anchor?: AnchorPosition | null
    projectId: number | null
    itemId: string
    title: string
    publicId?: string
    hasCard?: boolean
    isActive?: boolean
    subthreadIds?: string[]
    canConclude?: boolean
    concluded?: boolean
    canPin?: boolean
    pinned?: boolean
  }>(),
  {
    anchor: null,
    hasCard: true,
    isActive: false,
    subthreadIds: () => [],
  },
)

const emit = defineEmits<{
  close: []
  viewCard: []
  stopped: []
  renamed: [title: string]
  deleted: []
  concludedChanged: []
  togglePin: []
}>()

const { t } = useI18n()
useRestoreFocus(() => props.open)
const threadActions = useThreadActions()

const mode = ref<ModalMode>('menu')
const draftTitle = ref('')
const busy = ref(false)
const errorMessage = ref<string | null>(null)
const panelRef = ref<HTMLElement | null>(null)
const renameInputRef = ref<HTMLInputElement | null>(null)
const measuredHeight = ref<number | null>(null)

const panelStyle = computed(() => {
  const rawX = props.anchor?.x ?? VIEWPORT_PADDING
  const rawY = props.anchor?.y ?? VIEWPORT_PADDING
  const height = measuredHeight.value ?? ESTIMATED_HEIGHT[mode.value]
  const width = mode.value === 'menu' ? MENU_WIDTH : 240
  const maxX = Math.max(VIEWPORT_PADDING, window.innerWidth - width - VIEWPORT_PADDING)
  const maxY = Math.max(VIEWPORT_PADDING, window.innerHeight - height - VIEWPORT_PADDING)
  const left = Math.max(VIEWPORT_PADDING, Math.min(rawX, maxX))
  const top = Math.max(VIEWPORT_PADDING, Math.min(rawY, maxY))
  return {
    left: `${left}px`,
    top: `${top}px`,
    width: `${width}px`,
  }
})

async function syncMeasuredHeight(): Promise<void> {
  await nextTick()
  if (panelRef.value) {
    measuredHeight.value = panelRef.value.getBoundingClientRect().height
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) {
      measuredHeight.value = null
      return
    }
    mode.value = 'menu'
    draftTitle.value = props.title
    busy.value = false
    errorMessage.value = null
    void syncMeasuredHeight()
  },
)

watch(mode, () => {
  if (props.open) void syncMeasuredHeight()
})

function closeModal(): void {
  if (busy.value) return
  emit('close')
}

function handleViewCard(): void {
  emit('viewCard')
  emit('close')
}

async function handleStop(): Promise<void> {
  if (props.projectId === null || busy.value) return
  busy.value = true
  errorMessage.value = null
  try {
    await threadActions.stopThreadAgents({
      projectId: props.projectId,
      itemId: props.itemId,
      subthreadIds: props.subthreadIds,
    })
    emit('stopped')
    emit('close')
  } catch (error) {
    errorMessage.value = t('team.threads.actionError', {
      error: error instanceof Error ? error.message : String(error),
    })
  } finally {
    busy.value = false
  }
}

async function handleConclude(): Promise<void> {
  if (props.projectId === null || busy.value) return
  busy.value = true
  errorMessage.value = null
  try {
    await threadActions.setThreadConcluded({ projectId: props.projectId, itemId: props.itemId }, !props.concluded)
    emit('concludedChanged')
    emit('close')
  } catch (error) {
    errorMessage.value = t('team.threads.actionError', {
      error: error instanceof Error ? error.message : String(error),
    })
  } finally {
    busy.value = false
  }
}

async function openRename(): Promise<void> {
  errorMessage.value = null
  draftTitle.value = props.title
  mode.value = 'rename'
  await nextTick()
  renameInputRef.value?.focus()
  renameInputRef.value?.select()
}

async function submitRename(): Promise<void> {
  if (props.projectId === null || busy.value) return
  const trimmed = draftTitle.value.trim()
  if (!trimmed) return
  if (trimmed === props.title.trim()) {
    mode.value = 'menu'
    return
  }
  busy.value = true
  errorMessage.value = null
  try {
    const changed = await threadActions.renameThread(
      {
        projectId: props.projectId,
        itemId: props.itemId,
        title: props.title,
      },
      trimmed,
    )
    if (changed) emit('renamed', trimmed)
    emit('close')
  } catch (error) {
    errorMessage.value = t('team.threads.actionError', {
      error: error instanceof Error ? error.message : String(error),
    })
  } finally {
    busy.value = false
  }
}

function openDelete(): void {
  errorMessage.value = null
  mode.value = 'delete'
}

async function confirmDelete(): Promise<void> {
  if (props.projectId === null || busy.value) return
  busy.value = true
  errorMessage.value = null
  try {
    await threadActions.deleteThread({
      projectId: props.projectId,
      itemId: props.itemId,
      title: props.title,
      subthreadIds: props.subthreadIds,
    })
    emit('deleted')
    emit('close')
  } catch (error) {
    errorMessage.value = t('team.threads.actionError', {
      error: error instanceof Error ? error.message : String(error),
    })
  } finally {
    busy.value = false
  }
}

useDismiss({
  active: () => props.open,
  roots: () => [panelRef.value],
  onOutside: () => {
    if (!busy.value) closeModal()
  },
  onEscape: () => {
    if (mode.value !== 'menu' && !busy.value) mode.value = 'menu'
    else closeModal()
  },
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      ref="panelRef"
      role="dialog"
      :aria-label="t('team.threads.modalTitle')"
      :style="panelStyle"
      class="fixed z-50 flex flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper origin-top-left"
    >
      <UiNotice v-if="errorMessage" class="m-1" :text="errorMessage" @close="errorMessage = null" />

      <div v-if="mode === 'menu'" class="flex flex-col gap-0.5">
        <button
          v-if="hasCard"
          type="button"
          data-testid="thread-modal-view-card"
          :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]"
          @click="handleViewCard"
        >
          <FileText class="size-3.5 shrink-0" />
          <span>{{ t('team.threads.viewCard') }}</span>
        </button>

        <button
          v-if="isActive"
          type="button"
          data-testid="thread-modal-stop"
          :disabled="busy"
          :class="[ITEM_CLASSES, WARN_ITEM_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-50']"
          @click="void handleStop()"
        >
          <Square class="size-3.5 shrink-0" />
          <span>{{ t('team.threads.stopAgents') }}</span>
        </button>

        <button
          v-if="canPin"
          type="button"
          data-testid="thread-modal-pin"
          :disabled="busy"
          :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-50']"
          @click="emit('togglePin'); emit('close')"
        >
          <component :is="pinned ? PinOff : Pin" class="size-3.5 shrink-0" />
          <span>{{ pinned ? t('team.threads.unpin') : t('team.threads.pin') }}</span>
        </button>

        <button
          v-if="canConclude"
          type="button"
          data-testid="thread-modal-conclude"
          :disabled="busy"
          :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-50']"
          @click="void handleConclude()"
        >
          <component :is="concluded ? RotateCcw : Check" class="size-3.5 shrink-0" />
          <span>{{ concluded ? t('team.threads.reopen') : t('team.threads.conclude') }}</span>
        </button>

        <button
          type="button"
          data-testid="thread-modal-rename"
          :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]"
          @click="void openRename()"
        >
          <Pencil class="size-3.5 shrink-0" />
          <span>{{ t('team.threads.rename') }}</span>
        </button>

        <hr class="mx-1 my-0.5 border-t border-line" />

        <button
          type="button"
          data-testid="thread-modal-delete"
          :class="[ITEM_CLASSES, DANGER_ITEM_CLASSES]"
          @click="openDelete"
        >
          <Trash2 class="size-3.5 shrink-0" />
          <span>{{ t('team.threads.delete') }}</span>
        </button>
      </div>

      <form v-else-if="mode === 'rename'" class="flex flex-col gap-2 p-1.5" @submit.prevent="void submitRename()">
        <label class="flex flex-col gap-1">
          <span class="text-tiny font-medium text-muted">{{ t('team.threads.renameLabel') }}</span>
          <input
            ref="renameInputRef"
            v-model="draftTitle"
            type="text"
            :placeholder="t('team.threads.renamePlaceholder')"
            :disabled="busy"
            data-testid="thread-modal-rename-input"
            :class="INPUT_CLASSES"
          />
        </label>
        <div class="flex justify-end gap-1.5">
          <UiButton variant="quiet" size="sm" :disabled="busy" @press="mode = 'menu'">
            {{ t('common.cancel') }}
          </UiButton>
          <UiButton
            variant="primary"
            size="sm"
            type="submit"
            :disabled="busy || !draftTitle.trim()"
            data-testid="thread-modal-rename-save"
          >
            {{ t('team.threads.renameSave') }}
          </UiButton>
        </div>
      </form>

      <div v-else class="flex flex-col gap-2 p-1.5">
        <p class="text-caption font-medium text-ink">
          {{ t('team.threads.deleteConfirmTitle') }}
        </p>
        <p
          v-if="isActive"
          class="rounded-md border border-warn/40 bg-warn/10 px-2 py-1.5 text-tiny text-ink"
        >
          {{ t('team.threads.deleteActiveWarning') }}
        </p>
        <div class="flex justify-end gap-1.5">
          <UiButton variant="quiet" size="sm" :disabled="busy" @press="mode = 'menu'">
            {{ t('common.cancel') }}
          </UiButton>
          <UiButton
            variant="danger"
            size="sm"
            :disabled="busy"
            data-testid="thread-modal-delete-confirm"
            @press="void confirmDelete()"
          >
            {{ busy && isActive ? t('team.threads.deleteStoppingAgents') : t('team.threads.deleteConfirmButton') }}
          </UiButton>
        </div>
      </div>
    </div>
  </Teleport>
</template>
