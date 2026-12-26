<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import NowPanel from './NowPanel.vue'
import { useFeed } from '../team/useFeed'
import DecisionPanel from '../decisions/DecisionPanel.vue'
import { useDecisions } from '../decisions/useDecisions'
import { usePanelTab, type PanelTab } from './usePanelTab'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import { useViewportClamp } from '../../ui/useViewportClamp'
import UiCloseButton from '../../ui/UiCloseButton.vue'
interface TabEntry {
  id: PanelTab
  label: string
  count: number
}

const TOGGLE_KEY_CODE = 'KeyJ'
const PANEL_BASE_CLASSES =
  'pointer-events-auto w-96 rounded-md border border-line bg-surface p-3 shadow-paper'
// No ícone, o painel nasce da borda esquerda do botão e abre para a direita; compacto, entra na coluna acima da barra.
const PLACEMENT_CLASSES = {
  icon: 'fixed z-50 max-w-[calc(100vw-2rem)]',
  center: 'max-w-full',
} as const

const props = withDefaults(
  defineProps<{ placement?: keyof typeof PLACEMENT_CLASSES; anchor?: HTMLElement | null }>(),
  { placement: 'center', anchor: null },
)
// Recuou para a esquerda para caber na janela: passa a cobrir o que abre à esquerda do ícone.
const emit = defineEmits<{ shifted: [shifted: boolean] }>()

const { t } = useI18n()
const decisions = useDecisions()
const feed = useFeed()
const panelTab = usePanelTab()
const panel = ref<HTMLElement>()
const clamp = useViewportClamp(panel)
const usePortal = computed(() => props.placement === 'icon' && props.anchor !== null)
const anchored = useAnchoredPopover({
  anchor: () => props.anchor,
  panel,
  active: () => usePortal.value && decisions.open,
  placement: () => 'up',
  align: () => 'left',
  gap: 8,
  estimatedWidth: 384,
})

watch(
  () => (usePortal.value ? anchored.shifted.value : clamp.shift.value < 0),
  (shifted) => emit('shifted', shifted),
)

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
  <Teleport to="body" :disabled="!usePortal">
    <section
      v-if="decisions.open"
      ref="panel"
      :aria-label="t('decisions.panelTitle')"
      data-testid="decision-panel"
      :class="[PANEL_BASE_CLASSES, PLACEMENT_CLASSES[placement]]"
      :style="usePortal ? anchored.style.value : clamp.style.value"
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
        <UiCloseButton data-testid="decision-panel-close" :title="t('panel.closeTitle')" @press="decisions.setOpen(false)" />
      </div>
      <DecisionPanel v-if="panelTab.tab === 'decisoes'" />
      <NowPanel v-else />
    </section>
  </Teleport>
</template>
