<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import GlobalWorkRow from '../../workHub/now/GlobalWorkRow.vue'
import { useGlobalWork, type GlobalWorkItem } from '../../workHub/now/useGlobalWork'

const emit = defineEmits<{ toggle: [open: boolean] }>()

const { t } = useI18n()
const work = useGlobalWork()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)
const visible = computed(() => work.needsYou.length > 0 || work.runningElsewhere > 0)

watch(menu.open, (isOpen) => emit('toggle', isOpen))
watch(visible, (isVisible) => {
  if (!isVisible) menu.open.value = false
})

function open(item: GlobalWorkItem): void {
  menu.open.value = false
  work.open(item)
}
</script>

<template>
  <!-- Sem `relative`: a lista se ancora na pílula inteira, não no botão. -->
  <span v-if="visible" ref="root" class="inline-flex shrink-0" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      data-testid="global-status"
      :class="`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full px-2 text-tiny font-medium transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`"
      aria-haspopup="dialog"
      :aria-expanded="menu.open.value"
      :title="t('sidebar.now.title')"
      @click="menu.toggle"
    >
      <span v-if="work.runningElsewhere > 0" class="text-muted" :aria-label="t('sidebar.now.runningElsewhere', { count: work.runningElsewhere })">+{{ work.runningElsewhere }}</span>
      <span v-if="work.needsYou.length > 0" class="font-semibold whitespace-nowrap text-accent">{{ t('sidebar.now.waiting', { count: work.needsYou.length }) }}</span>
    </button>
    <div
      v-if="menu.open.value"
      role="dialog"
      :aria-label="t('sidebar.now.title')"
      data-testid="global-status-list"
      class="absolute bottom-full left-1/2 z-50 mb-3 max-h-96 w-[min(26rem,calc(100vw-2rem))] -translate-x-1/2 overflow-y-auto rounded-md border border-line bg-surface p-1.5 shadow-paper"
    >
      <p class="px-2 pt-1 pb-1.5 text-tiny font-medium text-muted">{{ t('sidebar.now.title') }}</p>
      <GlobalWorkRow v-for="item in work.needsYou" :key="item.key" :item="item" urgent @open="open(item)" />
      <GlobalWorkRow v-for="item in work.running" :key="item.key" :item="item" @open="open(item)" />
    </div>
  </span>
</template>
