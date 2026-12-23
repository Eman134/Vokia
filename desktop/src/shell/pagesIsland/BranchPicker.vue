<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, GitBranch } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { POPOVER_CLASSES, POPOVER_HEADING_CLASSES } from '../sidebar/sidebarClasses'
import BranchOptions from './BranchOptions.vue'
import { IDLE_CLASSES, WIDE_ROW_CLASSES } from './pagesClasses'
import { useProjectPages } from './useProjectPages'

defineProps<{ panelClass: string }>()

const { t } = useI18n()
const pages = useProjectPages()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

watch(menu.open, async (isOpen) => {
  if (!isOpen) return
  await pages.git.loadBranches()
  await nextTick()
  panel.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
})

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') menu.onEscape(event)
  else if (menu.open.value && moveFocusInContainer(panel.value, '[role="menuitem"]', event.key)) event.preventDefault()
}
</script>

<template>
  <div ref="root" class="relative flex min-w-0" @keydown="onKeydown">
    <button
      ref="trigger"
      type="button"
      data-testid="project-pages-branch-picker"
      :class="[WIDE_ROW_CLASSES, IDLE_CLASSES]"
      :title="pages.git.branch ?? undefined"
      :aria-label="t('pages.switchBranch')"
      aria-haspopup="menu"
      :aria-expanded="menu.open.value"
      @click="menu.toggle"
    >
      <UiIcon :icon="GitBranch" :size="15" class="shrink-0" />
      <span class="min-w-0 flex-1 truncate">{{ pages.git.branch }}</span>
      <UiIcon :icon="ChevronDown" :size="12" class="shrink-0" />
    </button>
    <div v-if="menu.open.value" ref="panel" role="menu" :aria-label="t('pages.switchBranch')" :class="[POPOVER_CLASSES, 'max-h-[60vh] w-58 overflow-y-auto', panelClass]">
      <p :class="POPOVER_HEADING_CLASSES">{{ t('pages.switchBranch') }}</p>
      <BranchOptions @switched="menu.close()" />
    </div>
  </div>
</template>
