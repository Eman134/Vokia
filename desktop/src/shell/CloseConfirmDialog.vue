<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { nextTick, onMounted, onUnmounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { trapFocus } from '../features/backlog/dialogFocus'
import UiButton from '../ui/UiButton.vue'
import UiCloseButton from '../ui/UiCloseButton.vue'

const CLOSE_REQUESTED_EVENT = 'app:close-requested'
const OVERLAY_CLASSES = 'fixed inset-0 z-70 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative w-108 max-w-full rounded-md border border-line bg-surface shadow-paper'
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col gap-4 overflow-y-auto p-5'
const TITLE_CLASSES = 'text-balance text-control font-bold text-ink'
const MESSAGE_CLASSES = 'text-pretty text-caption text-muted'
const ACTIONS_CLASSES = 'flex flex-wrap justify-end gap-2'

const { t } = useI18n()
const open = ref(false)
const busy = ref(false)
const dialog = ref<HTMLElement>()
const minimizeButton = ref<{ $el: HTMLElement } | null>(null)
const titleId = useId()
let origin: HTMLElement | null = null
let unlisten: UnlistenFn | null = null
let disposed = false

async function show(): Promise<void> {
  if (open.value) return
  origin = document.activeElement instanceof HTMLElement ? document.activeElement : null
  open.value = true
  await nextTick()
  minimizeButton.value?.$el.focus()
}

function cancel(): void {
  if (busy.value) return
  open.value = false
  origin?.focus()
  origin = null
}

async function minimize(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    open.value = false
    origin = null
    await invoke('hide_main_window')
  } finally {
    busy.value = false
  }
}

async function closeAll(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    await invoke('quit_app')
  } finally {
    busy.value = false
  }
}

function onOverlayClick(event: MouseEvent): void {
  if (event.target === event.currentTarget) cancel()
}

onMounted(async () => {
  try {
    const stop = await listen(CLOSE_REQUESTED_EVENT, () => {
      void show()
    })
    if (disposed) {
      stop()
      return
    }
    unlisten = stop
  } catch {
    // Sem runtime Tauri (ex.: prévia no navegador), não há evento de janela nativa.
  }
})

onUnmounted(() => {
  disposed = true
  unlisten?.()
  unlisten = null
})
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      :class="OVERLAY_CLASSES"
      @click.stop="onOverlayClick"
      @pointerdown.stop
      @mousedown.stop
    >
      <div :class="FRAME_CLASSES">
        <UiCloseButton class="absolute right-3 top-3 z-10" :disabled="busy" @press="cancel" />
        <section
          ref="dialog"
          role="dialog"
          aria-modal="true"
          :aria-labelledby="titleId"
          tabindex="-1"
          :class="DIALOG_CLASSES"
          @keydown.esc.stop="cancel"
          @keydown.tab="trapFocus($event, dialog)"
        >
          <h3 :id="titleId" :class="TITLE_CLASSES">{{ t('app.closeDialog.title') }}</h3>
          <p :class="MESSAGE_CLASSES">{{ t('app.closeDialog.message') }}</p>
          <div :class="ACTIONS_CLASSES">
            <UiButton variant="quiet" size="lg" :disabled="busy" data-testid="close-dialog-cancel" @press="cancel">
              {{ t('common.cancel') }}
            </UiButton>
            <UiButton
              ref="minimizeButton"
              variant="primary"
              size="lg"
              :disabled="busy"
              data-testid="close-dialog-minimize"
              @press="minimize"
            >
              {{ t('app.closeDialog.minimize') }}
            </UiButton>
            <UiButton
              variant="danger"
              size="lg"
              :disabled="busy"
              data-testid="close-dialog-quit"
              @press="closeAll"
            >
              {{ t('app.closeDialog.closeAll') }}
            </UiButton>
          </div>
        </section>
      </div>
    </div>
  </Teleport>
</template>
