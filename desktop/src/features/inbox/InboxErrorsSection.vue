<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { AlertTriangle, Check } from 'lucide-vue-next'
import type { VokiaMessage } from '../team/events'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'

defineProps<{ errors: VokiaMessage[]; projectNameOf: (projectId: number | null | undefined) => string }>()
defineEmits<{ open: [error: VokiaMessage]; ok: [error: VokiaMessage] }>()

const { t } = useI18n()
</script>

<template>
  <section class="flex flex-col gap-2" data-testid="inbox-blocking-errors">
    <div class="flex items-center gap-2 text-caption font-semibold text-danger">
      <UiIcon :icon="AlertTriangle" :size="15" />
      <span>{{ t('inboxPage.blockingFailures', { count: errors.length }) }}</span>
    </div>
    <div
      v-for="err in errors"
      :key="err.id ?? `${err.time}:${err.text}`"
      class="flex items-center justify-between gap-3 rounded-md border border-danger/30 bg-danger/5 px-3.5 py-2 text-small"
    >
      <div class="flex min-w-0 items-center gap-2">
        <span v-if="err.projectId" class="shrink-0 rounded-sm bg-surface px-1.5 py-0.5 text-tiny font-semibold text-muted">
          {{ projectNameOf(err.projectId) }}
        </span>
        <span class="truncate text-ink">{{ err.text }}</span>
      </div>
      <div class="flex shrink-0 items-center gap-1">
        <UiButton v-if="err.projectId" variant="quiet" size="sm" @press="$emit('open', err)">
          {{ t('inboxPage.openProject') }}
        </UiButton>
        <UiButton v-if="err.projectId" variant="quiet" size="sm" data-testid="inbox-error-ok" @press="$emit('ok', err)">
          <UiIcon :icon="Check" :size="14" />
          {{ t('inboxPage.markOk') }}
        </UiButton>
      </div>
    </div>
  </section>
</template>
