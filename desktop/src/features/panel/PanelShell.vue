<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import NowPanel from './NowPanel.vue'
import { NOW_TAB_LABEL } from './nowCopy'
import { useFeed } from '../team/useFeed'
import DecisionPanel from '../decisions/DecisionPanel.vue'
import { PANEL_TITLE } from '../decisions/decisionCopy'
import { useDecisions } from '../decisions/useDecisions'
import { usePanelTab, type PanelTab } from './usePanelTab'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
interface TabEntry {
  id: PanelTab
  label: string
  count: number
}

const TOGGLE_KEY_CODE = 'KeyJ'

const decisions = useDecisions()
const feed = useFeed()
const panelTab = usePanelTab()
const tabs = computed<TabEntry[]>(() => [
  { id: 'decisoes', label: PANEL_TITLE, count: decisions.pendingCount },
  { id: 'agora', label: NOW_TAB_LABEL, count: feed.activeAgents.length },
])

function onKeydown(event: KeyboardEvent): void {
  if ((event.ctrlKey || event.metaKey) && event.code === TOGGLE_KEY_CODE) {
    event.preventDefault()
    panelTab.toggle()
  } else if (event.key === 'Escape' && decisions.open && !event.defaultPrevented) {
    decisions.setOpen(false)
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <section
    v-if="decisions.open"
    :aria-label="PANEL_TITLE"
    data-testid="decision-panel"
    class="pointer-events-auto absolute bottom-full mb-3 w-96 max-w-full rounded-md border border-line bg-surface p-3 shadow-paper"
  >
    <div class="mb-2 flex items-center justify-between gap-2">
      <div role="tablist" class="flex gap-3">
        <button
          v-for="entry in tabs"
          :key="entry.id"
          type="button"
          role="tab"
          :aria-selected="panelTab.tab === entry.id"
          class="cursor-pointer text-label font-semibold"
          :class="[INK_FOCUS_CLASSES, panelTab.tab === entry.id ? 'text-ink' : 'text-muted hover:text-ink']"
          @click="panelTab.tab = entry.id"
        >
          {{ entry.label }} <span data-testid="panel-tab-count">{{ entry.count }}</span>
        </button>
      </div>
      <button
        type="button"
        class="grid size-6 shrink-0 cursor-pointer place-items-center rounded-full text-muted transition-colors hover:bg-surface-2 hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        aria-label="Fechar"
        title="Fechar (Esc)"
        data-testid="decision-panel-close"
        @click="decisions.setOpen(false)"
      >
        ×
      </button>
    </div>
    <DecisionPanel v-if="panelTab.tab === 'decisoes'" />
    <NowPanel v-else />
  </section>
</template>
