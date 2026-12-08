<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import NowPanel from './NowPanel.vue'
import { useFeed } from '../team/useFeed'
import DecisionPanel from '../decisions/DecisionPanel.vue'
import { useDecisions } from '../decisions/useDecisions'
import { usePanelTab, type PanelTab } from './usePanelTab'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
interface TabEntry {
  id: PanelTab
  label: string
  count: number
}

const TOGGLE_KEY_CODE = 'KeyJ'

const { t } = useI18n()
const decisions = useDecisions()
const feed = useFeed()
const panelTab = usePanelTab()
const tabs = computed<TabEntry[]>(() => [
  { id: 'decisoes', label: t('decisions.panelTitle'), count: decisions.pendingCount },
  { id: 'agora', label: t('panel.nowTab'), count: feed.activeAgents.length },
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
    :aria-label="t('decisions.panelTitle')"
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
        :aria-label="t('common.close')"
        :title="t('panel.closeTitle')"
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
