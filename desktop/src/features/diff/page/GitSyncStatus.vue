<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiProgress from '../../../ui/UiProgress.vue'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import type { DiffPageState } from './useDiffPage'

const GLYPH_SIZE = 13

const props = defineProps<{ page: DiffPageState }>()
const { t } = useI18n()
const { git } = props.page

const progress = computed(() => git.syncProgress.value)
const title = computed(() =>
  git.syncAction.value ? t(`diffPage.sync.running.${git.syncAction.value}`, { remote: git.summary.value?.remote ?? '' }) : '',
)
const stage = computed(() => t(`diffPage.sync.stage.${progress.value?.stage ?? 'connecting'}`))
</script>

<template>
  <div v-if="git.syncing.value" role="status" aria-live="polite" data-testid="diff-sync-status" class="flex min-w-40 flex-col gap-1 px-1">
    <span class="flex items-center gap-1.5 text-tiny">
      <UiStateGlyph state="sync" tone="accent" :size="GLYPH_SIZE" />
      <b class="font-medium text-ink">{{ title }}</b>
      <span class="text-muted">{{ stage }}</span>
      <!-- Fora do leitor de tela: a região viva repetiria o aviso a cada ponto percentual. -->
      <span v-if="progress?.percent != null" class="text-muted tabular-nums" aria-hidden="true">{{ progress.percent }}%</span>
    </span>
    <UiProgress v-if="progress?.percent != null" :value="progress.percent" />
  </div>
  <span v-else-if="git.syncNotice.value" class="inline-flex items-center gap-1 px-1 text-tiny font-medium text-ok" data-testid="diff-sync-notice">
    <UiStateGlyph state="done" tone="ok" :size="GLYPH_SIZE" still />
    {{ t(`diffPage.sync.done.${git.syncNotice.value}`) }}
  </span>
</template>
