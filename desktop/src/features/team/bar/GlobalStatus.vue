<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { useAnchoredPopover } from '../../../ui/useAnchoredPopover'
import { useDismiss } from '../../../ui/useDismiss'
import { projectColorOf } from '../../projects/projectColors'
import ProjectIcon from '../../projects/ProjectIcon.vue'
import { useAppPreferences } from '../../settings/useAppPreferences'
import { useActiveTurns } from '../useActiveTurns'
import GlobalWorkRow from '../../workHub/now/GlobalWorkRow.vue'
import { groupWorkByProject } from '../../workHub/now/groupWorkByProject'
import { useGlobalWork, type GlobalWorkItem } from '../../workHub/now/useGlobalWork'

const emit = defineEmits<{ toggle: [open: boolean] }>()

const { t } = useI18n()
const work = useGlobalWork()
const activeTurns = useActiveTurns()
const prefs = useAppPreferences()
// Com os avatares agrupados na barra, um segundo "+N" ao lado confundiria: os próprios avatares abrem a lista.
const grouped = computed(() => prefs.actionBarShowFlame && activeTurns.agents.length >= 2)
const countsRunning = computed(() => work.runningElsewhere > 0 && !grouped.value)
const showsTrigger = computed(() => work.needsYou.length > 0 || countsRunning.value)
const headingId = useId()
const groups = computed(() => groupWorkByProject(work.needsYou, work.running))
const openState = ref(false)
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const opener = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const visible = computed(() => work.needsYou.length > 0 || work.runningElsewhere > 0)
const anchored = useAnchoredPopover({
  anchor: () => trigger.value ?? opener.value,
  panel,
  active: () => openState.value,
  placement: () => 'up',
  align: () => (trigger.value ? 'center' : 'left'),
  gap: 12,
  estimatedWidth: 416,
})

function close(): void {
  openState.value = false
  const target = trigger.value ?? opener.value
  target?.focus()
}

useDismiss({
  active: () => openState.value,
  roots: () => [root.value, panel.value, opener.value],
  onOutside: () => (openState.value = false),
  onEscape: close,
})

watch(openState, (isOpen) => emit('toggle', isOpen))
watch(visible, (isVisible) => {
  if (!isVisible) openState.value = false
})

function toggleFrom(element: HTMLElement): void {
  opener.value = element
  if (visible.value) openState.value = !openState.value
}

defineExpose({ toggleFrom })

function open(item: GlobalWorkItem): void {
  openState.value = false
  work.open(item)
}
</script>

<template>
  <span v-if="visible" ref="root" :class="showsTrigger ? 'inline-flex shrink-0' : 'contents'">
    <button
      v-if="showsTrigger"
      ref="trigger"
      type="button"
      data-testid="global-status"
      :class="`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full px-2 text-tiny font-medium transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`"
      aria-haspopup="dialog"
      :aria-expanded="openState"
      :title="t('sidebar.now.title')"
      @click="openState = !openState"
    >
      <span v-if="countsRunning" class="text-muted" :aria-label="t('sidebar.now.runningElsewhere', { count: work.runningElsewhere })">+{{ work.runningElsewhere }}</span>
      <span v-if="work.needsYou.length > 0" class="font-semibold whitespace-nowrap text-accent">{{ t('sidebar.now.waiting', { count: work.needsYou.length }) }}</span>
    </button>
    <Teleport to="body">
      <div
        v-if="openState"
        ref="panel"
        role="dialog"
        :aria-label="t('sidebar.now.title')"
        data-testid="global-status-list"
        class="fixed z-50 max-h-96 w-[min(26rem,calc(100vw-2rem))] overflow-y-auto rounded-md border border-line bg-surface p-1.5 shadow-paper"
        :style="anchored.style.value"
      >
        <p class="px-2 pt-1 pb-1.5 text-tiny font-medium text-muted">{{ t('sidebar.now.title') }}</p>
        <section
          v-for="group in groups"
          :key="group.key"
          :aria-labelledby="`${headingId}-${group.key}`"
          data-testid="global-work-group"
          class="not-first-of-type:mt-1.5 not-first-of-type:border-t not-first-of-type:border-line not-first-of-type:pt-1.5"
        >
          <h3 :id="`${headingId}-${group.key}`" class="flex min-w-0 items-center gap-1.5 px-2 py-1 text-caption font-semibold text-ink">
            <ProjectIcon v-if="group.project" :icon="group.project.symbol" :color="projectColorOf(group.project)" class="size-3.5 shrink-0" />
            <span class="truncate">{{ group.project?.name ?? t('workHub.noProject') }}</span>
          </h3>
          <GlobalWorkRow v-for="item in group.needsYou" :key="item.key" :item="item" urgent @open="open(item)" />
          <GlobalWorkRow v-for="item in group.running" :key="item.key" :item="item" @open="open(item)" />
        </section>
      </div>
    </Teleport>
  </span>
</template>
