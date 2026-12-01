<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from './agents'
import UiHandDivider from '../../ui/UiHandDivider.vue'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import QueuedEntry from './QueuedEntry.vue'
import { useFeed } from './useFeed'
import { useQueueItems } from './useQueueItems'

const PANEL_CLASSES =
  `relative flex min-h-0 min-w-0 flex-none max-h-72 flex-col gap-3 overflow-y-auto p-4 transition-[flex] duration-300 ease-in-out motion-reduce:transition-none lg:max-h-none lg:flex-[1_1_240px] lg:pl-6 ${HIDDEN_SCROLLBAR_CLASSES}`

const { t } = useI18n()
const feed = useFeed()
const items = useQueueItems()

const title = computed(() => {
  if (feed.screen.kind === 'agent') return t('team.queue.agentTitle', { name: agentName(feed.screen.agent) })
  if (feed.screen.kind === 'copy') return t('team.queue.agentTitle', { name: `${agentName(feed.screen.baseAgent)} ${feed.screen.number}` })
  return t('team.queue.teamTitle')
})
</script>

<template>
  <section :aria-label="title" :class="PANEL_CLASSES">
    <UiHandDivider class="absolute inset-y-0 left-0 h-full max-lg:hidden" />
    <h2 class="text-lead text-ink">{{ title }}</h2>
    <ol class="flex flex-col gap-3">
      <li v-for="request in items" :key="request.id">
        <QueuedEntry :request="request" />
      </li>
    </ol>
  </section>
</template>
