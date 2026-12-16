<script setup lang="ts">
import { Sparkles, X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { useGraphScan } from '../../memory/useGraphScan'
import { useProjects } from '../../projects/useProjects'
import { agentName } from '../agents'
import { useFeed } from '../useFeed'
import { BANNER_CLASSES } from './conversationClasses'
import { threadRecapOf } from './threadRecap'
import type { ActiveThread } from './useActiveThread'

const props = defineProps<{ active: ActiveThread }>()

const { t } = useI18n()
const feed = useFeed()
const graphScan = useGraphScan()
const projects = useProjects()
const navigation = useNavigation()
const recapDismissedFor = ref<string | null>(null)

const scanning = computed(() => graphScan.scanningProjectId !== null && graphScan.scanningProjectId === projects.selected?.id)
const scanDone = computed(() => graphScan.lastResult && graphScan.lastResult.projectId === projects.selected?.id ? graphScan.lastResult : null)

const recap = computed(() => {
  const thread = props.active.thread.value
  if (feed.screen.kind !== 'thread' || !thread || recapDismissedFor.value === thread.itemId) return null
  return threadRecapOf(feed.timeline, agentName)
})
</script>

<template>
  <div v-if="scanning" :class="BANNER_CLASSES" role="status" data-testid="graph-scan-banner">
    <span class="size-2 shrink-0 motion-safe:animate-pulse rounded-full bg-accent" aria-hidden="true" />
    <span class="min-w-0 flex-1 truncate">
      {{ t('team.graphScan.scanningPrefix') }}<strong>{{ graphScan.scanningProjectName }}</strong>{{ t('team.graphScan.scanningSuffix') }}
    </span>
  </div>
  <div v-else-if="scanDone" :class="[BANNER_CLASSES, 'justify-between']" role="status" data-testid="graph-scan-done">
    <span class="min-w-0 flex-1 truncate">{{ scanDone.text }}</span>
    <div class="flex shrink-0 items-center gap-1.5">
      <UiButton variant="quiet" size="sm" @press="navigation.goTo('memoria')">{{ t('team.graphScan.viewMemory') }}</UiButton>
      <UiButton variant="quiet" size="sm" @press="graphScan.clearFeedback()">{{ t('common.close') }}</UiButton>
    </div>
  </div>
  <div v-if="recap && active.thread.value" class="z-20 flex shrink-0 items-center gap-2 border-b border-line bg-surface px-4 py-1.5 text-small" data-testid="thread-auto-recap">
    <UiIcon :icon="Sparkles" :size="13" class="shrink-0 text-accent" />
    <span class="shrink-0 font-medium text-ink">{{ t('team.recapLabel') }} · {{ recap.from }}:</span>
    <span class="min-w-0 flex-1 truncate text-muted">{{ recap.text }}</span>
    <button
      type="button"
      class="grid size-5 shrink-0 cursor-pointer place-items-center rounded-sm text-faint hover:bg-hover hover:text-ink"
      :aria-label="t('common.close')"
      @click="recapDismissedFor = active.thread.value.itemId"
    >
      <UiIcon :icon="X" :size="12" />
    </button>
  </div>
</template>
