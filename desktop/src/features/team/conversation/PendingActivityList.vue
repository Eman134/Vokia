<script setup lang="ts">
import AgentThinking from '../../console/AgentThinking.vue'
import AgentPortrait from '../AgentPortrait.vue'
import { PORTRAIT_SIZES } from '../portraitArt'
import type { PendingActivity } from './usePendingActivity'

const STATUS_DOT_CLASSES = 'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'

defineProps<{ activity: PendingActivity; itemId: string | undefined; hideStop: boolean }>()
</script>

<template>
  <div role="status" :aria-label="activity.statusLabel.value" class="mt-3 flex w-full min-w-0 flex-col gap-3">
    <div v-for="run in activity.liveRuns.value" :key="run.entry.agent.id" class="flex min-w-0 items-start gap-2" data-testid="activity-live-block">
      <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
        <AgentPortrait :who="run.entry.agent.id" :size="PORTRAIT_SIZES.chat" live animated />
        <span :class="STATUS_DOT_CLASSES" />
      </span>
      <AgentThinking :agent="run.entry.agent" :state="run.entry.state" :since="run.entry.since" :activity="run.activity" :item-id="itemId" :hide-stop="hideStop" />
    </div>
    <div v-for="group in activity.quietGroups.value" :key="group.state" class="flex items-start gap-2.5">
      <div class="flex shrink-0 items-center gap-1.5" aria-hidden="true">
        <span v-for="entry in group.entries" :key="entry.agent.id" class="relative flex shrink-0">
          <AgentPortrait :who="entry.agent.id" :size="PORTRAIT_SIZES.chat" live animated />
          <span :class="STATUS_DOT_CLASSES" />
        </span>
      </div>
      <div class="flex min-w-0 flex-1 flex-col gap-2">
        <AgentThinking v-for="entry in group.entries" :key="entry.agent.id" :agent="entry.agent" :state="entry.state" :since="entry.since" :item-id="itemId" :hide-stop="hideStop" />
      </div>
    </div>
  </div>
</template>
