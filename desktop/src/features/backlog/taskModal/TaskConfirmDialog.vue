<script setup lang="ts">
import { onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { trapFocus } from '../dialogFocus'
import type { TaskConfirmMeta } from './useTaskConfirm'

const OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative w-100 max-w-full rounded-md border border-line bg-surface p-5 shadow-paper'

defineProps<{ meta: TaskConfirmMeta }>()
const emit = defineEmits<{ cancel: []; accept: [cascade: boolean] }>()

const { t } = useI18n()
const titleId = useId()
const dialog = ref<HTMLElement>()
const cancelButton = ref<{ $el: HTMLElement } | null>(null)

onMounted(() => cancelButton.value?.$el.focus())
</script>

<template>
  <Teleport to="body">
    <div
      :class="OVERLAY_CLASSES"
      @click.stop="$event.target === $event.currentTarget && emit('cancel')"
      @pointerdown.stop
      @mousedown.stop
    >
      <div :class="FRAME_CLASSES">
        <UiCloseButton class="absolute right-3 top-3 z-10" @press="emit('cancel')" />
        <section
          ref="dialog"
          role="dialog"
          aria-modal="true"
          :aria-labelledby="titleId"
          tabindex="-1"
          class="flex flex-col gap-4"
          @keydown.esc.stop="emit('cancel')"
          @keydown.tab="trapFocus($event, dialog)"
        >
          <h3 :id="titleId" class="text-balance text-control font-bold text-ink">{{ meta.title }}</h3>
          <p class="text-pretty text-caption text-muted">{{ meta.message }}</p>
          <div class="flex flex-wrap justify-end gap-2">
            <UiButton ref="cancelButton" variant="quiet" size="lg" @press="emit('cancel')">{{ t('common.cancel') }}</UiButton>
            <UiButton :variant="meta.variant" size="lg" @press="emit('accept', false)">{{ meta.confirmLabel }}</UiButton>
            <UiButton v-if="meta.cascadeLabel" :variant="meta.variant" size="lg" @press="emit('accept', true)">{{ meta.cascadeLabel }}</UiButton>
          </div>
        </section>
      </div>
    </div>
  </Teleport>
</template>
