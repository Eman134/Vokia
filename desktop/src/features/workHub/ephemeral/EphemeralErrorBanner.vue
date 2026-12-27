<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'

defineProps<{ message: string }>()
const emit = defineEmits<{ dismiss: [] }>()

const { t } = useI18n()
</script>

<template>
  <div
    role="alert"
    class="flex items-start gap-2 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-caption text-danger"
    data-testid="ephemeral-turn-error"
  >
    <p class="min-w-0 flex-1 whitespace-pre-wrap break-words">{{ message }}</p>
    <button
      type="button"
      class="grid size-5 shrink-0 cursor-pointer place-items-center rounded-sm hover:bg-danger/15"
      :aria-label="t('common.close')"
      :title="t('common.close')"
      data-testid="ephemeral-dismiss-error"
      @click="emit('dismiss')"
    >
      <UiIcon :icon="X" :size="12" />
    </button>
  </div>
</template>
