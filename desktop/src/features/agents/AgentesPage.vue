<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiNotice from '../../ui/UiNotice.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { useRoster } from '../team/useRoster'
import AgentesPanel from './AgentesPanel.vue'
import PapeisPanel from './PapeisPanel.vue'
import { AGENTS_COPY } from './agentesCopy'
import { useRoles } from './useRoles'

type AgentesTab = 'agentes' | 'papeis'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto ${PAGE_INSET_CLASSES}`
const TABS = computed((): readonly { label: string; value: AgentesTab }[] => [
  { label: AGENTS_COPY.tabAgents, value: 'agentes' },
  { label: AGENTS_COPY.tabRoles, value: 'papeis' },
])

const roster = useRoster()
const roles = useRoles()
const tab = ref<AgentesTab>('agentes')
const loadError = ref<string | null>(null)

async function loadAll(): Promise<void> {
  try {
    await Promise.all([roster.load(), roles.load()])
  } catch (error) {
    loadError.value = String(error)
  }
}

onMounted(loadAll)
</script>

<template>
  <section :class="PAGE_CLASSES">
    <UiPageHeader :title="AGENTS_COPY.pageTitle" :subtitle="AGENTS_COPY.pageSubtitle" />
    <div class="flex shrink-0 items-center">
      <UiSegmented v-model="tab" :options="TABS" :label="AGENTS_COPY.pageTitle" wrap />
    </div>
    <UiNotice v-if="loadError !== null" :text="loadError" @close="loadError = null" />
    <AgentesPanel v-if="tab === 'agentes'" />
    <PapeisPanel v-else />
  </section>
</template>
