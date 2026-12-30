<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Pencil, X } from 'lucide-vue-next'

defineEmits<{
  cancel: []
}>()

const { t } = useI18n()
</script>

<template>
  <div
    class="flex items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-2.5 py-1 text-caption text-ink"
    data-testid="queue-edit-banner"
  >
    <span class="inline-flex min-w-0 items-center gap-1.5 font-medium">
      <Pencil class="size-3 shrink-0 text-accent" aria-hidden="true" />
      <span class="truncate">{{ t('team.queue.editingBanner') }}</span>
    </span>
    <button
      type="button"
      class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
      :title="t('team.queue.cancelEdit')"
      :aria-label="t('team.queue.cancelEdit')"
      data-testid="queue-edit-cancel"
      @click="$emit('cancel')"
    >
      <X class="size-3.5" aria-hidden="true" />
    </button>
  </div>
</template>
