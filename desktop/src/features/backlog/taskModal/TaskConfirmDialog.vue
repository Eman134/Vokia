<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import type { TaskConfirmMeta } from './useTaskConfirm'

defineProps<{ meta: TaskConfirmMeta }>()
const emit = defineEmits<{ cancel: []; accept: [cascade: boolean] }>()

const { t } = useI18n()
const cancelButton = ref<{ $el: HTMLElement } | null>(null)

onMounted(async () => {
  await nextTick()
  cancelButton.value?.$el.focus()
})
</script>

<template>
  <UiModal :open="true" :title="meta.title" size="sm" z-index="confirm" @close="emit('cancel')">
    <p class="text-pretty text-caption text-muted">{{ meta.message }}</p>
    <template #footer>
      <UiButton ref="cancelButton" variant="quiet" size="sm" @press="emit('cancel')">{{ t('common.cancel') }}</UiButton>
      <UiButton :variant="meta.variant" size="sm" @press="emit('accept', false)">{{ meta.confirmLabel }}</UiButton>
      <UiButton v-if="meta.cascadeLabel" :variant="meta.variant" size="sm" @press="emit('accept', true)">{{ meta.cascadeLabel }}</UiButton>
    </template>
  </UiModal>
</template>
