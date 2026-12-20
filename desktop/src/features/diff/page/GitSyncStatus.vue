<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiProgress from '../../../ui/UiProgress.vue'
import type { DiffPageState } from './useDiffPage'

const props = defineProps<{ page: DiffPageState }>()
const { t } = useI18n()
const { git } = props.page

const progress = computed(() => git.syncProgress.value)
const title = computed(() =>
  git.syncAction.value ? t(`diffPage.sync.running.${git.syncAction.value}`, { remote: git.summary.value?.remote ?? '' }) : '',
)
const detail = computed(() => {
  const current = progress.value
  const stage = t(`diffPage.sync.stage.${current?.stage ?? 'connecting'}`)
  return current?.percent == null ? stage : `${stage} ${current.percent}%`
})
</script>

<template>
  <div v-if="git.syncing.value" role="status" aria-live="polite" data-testid="diff-sync-status" class="flex min-w-40 flex-col gap-1 px-1">
    <span class="flex items-baseline gap-1.5 text-tiny">
      <b class="font-medium text-ink">{{ title }}</b>
      <span class="text-muted tabular-nums">{{ detail }}</span>
    </span>
    <UiProgress v-if="progress?.percent != null" :value="progress.percent" />
    <span v-else class="block h-1.5 w-full animate-pulse rounded-full bg-accent/40" aria-hidden="true" />
  </div>
  <span v-else-if="git.syncNotice.value" class="px-1 text-tiny font-medium text-ok" data-testid="diff-sync-notice">
    ✓ {{ t(`diffPage.sync.done.${git.syncNotice.value}`) }}
  </span>
</template>
