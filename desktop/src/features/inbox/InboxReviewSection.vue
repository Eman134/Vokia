<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Check, CheckCircle2 } from 'lucide-vue-next'
import type { BacklogItem } from '../backlog/backlogTypes'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

export interface ReviewEntry {
  projectId: number
  projectName: string
  item: BacklogItem
}

defineProps<{ entries: ReviewEntry[] }>()
defineEmits<{ open: [entry: ReviewEntry]; ok: [entry: ReviewEntry] }>()

const { t } = useI18n()
</script>

<template>
  <section class="flex flex-col gap-2" data-testid="inbox-review-cards">
    <div class="flex items-center gap-2 text-caption font-semibold text-ink">
      <UiIcon :icon="CheckCircle2" :size="15" class="text-ok" />
      <span>{{ t('inboxPage.readyForReview', { count: entries.length }) }}</span>
    </div>
    <div class="flex flex-col gap-2">
      <div
        v-for="entry in entries"
        :key="`${entry.projectId}:${entry.item.id}`"
        class="flex items-center justify-between gap-3 rounded-md border border-line bg-surface pr-2 transition-colors hover:bg-hover"
      >
        <button
          type="button"
          :class="`flex min-w-0 flex-1 cursor-pointer items-center justify-between gap-3 rounded-md px-3.5 py-2.5 text-left ${INK_FOCUS_CLASSES}`"
          @click="$emit('open', entry)"
        >
          <div class="flex min-w-0 items-center gap-2">
            <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny font-semibold text-muted">
              {{ entry.projectName }}
            </span>
            <span class="truncate text-body font-medium text-ink">{{ entry.item.title }}</span>
          </div>
          <span class="shrink-0 text-small font-medium text-accent">{{ t('inboxPage.openCard') }}</span>
        </button>
        <UiButton variant="quiet" size="sm" data-testid="inbox-review-ok" @press="$emit('ok', entry)">
          <UiIcon :icon="Check" :size="14" />
          {{ t('inboxPage.markOk') }}
        </UiButton>
      </div>
    </div>
  </section>
</template>
