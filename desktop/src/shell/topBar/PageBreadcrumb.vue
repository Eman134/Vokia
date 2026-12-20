<script setup lang="ts">
import { ChevronDown } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import { isProjectPage, projectToolsFor, VISIBLE_WORKSPACE_ITEMS } from '../railNav'
import { useNavigation } from '../useNavigation'
import { CHEVRON_CLASSES, CHEVRON_SIZE, MENU_PANEL_CLASSES } from './topBarClasses'
import TopBarMenuItem from './TopBarMenuItem.vue'
import { useTopBarPopover } from './useTopBarPopover'

defineProps<{ label: string }>()

const TRIGGER_CLASSES =
  'group inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 font-semibold tracking-tight text-ink transition-colors hover:bg-hover'
const PAGE_ICON_SIZE = 14

const { t } = useI18n()
const navigation = useNavigation()
const menu = useTopBarPopover()
const workspaceTree = useWorkspaceTree()
const siblingPages = computed(() => (isProjectPage(navigation.page) ? projectToolsFor(workspaceTree.hasGit) : VISIBLE_WORKSPACE_ITEMS))
</script>

<template>
  <div :ref="menu.root" class="relative min-w-0" @keydown.esc="menu.onEscape">
    <button
      :ref="menu.trigger"
      type="button"
      data-testid="breadcrumb-page-trigger"
      :aria-expanded="menu.open.value"
      :aria-label="t('app.topBar.switchPage')"
      :class="[TRIGGER_CLASSES, menu.open.value && 'bg-surface-2', INK_FOCUS_CLASSES]"
      @click="menu.toggle"
    >
      <span class="truncate text-[clamp(0.8125rem,1.1vw,0.9375rem)]">{{ label }}</span>
      <UiIcon :icon="ChevronDown" :size="CHEVRON_SIZE" :class="CHEVRON_CLASSES" />
    </button>
    <div v-if="menu.open.value" role="menu" :class="[MENU_PANEL_CLASSES, 'left-0 w-52']">
      <TopBarMenuItem
        v-for="item in siblingPages"
        :key="item.page"
        :active="item.page === navigation.page"
        @select="menu.closeAfter(() => navigation.goTo(item.page))"
      >
        <UiIcon :icon="item.icon" :size="PAGE_ICON_SIZE" class="shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ item.label }}</span>
      </TopBarMenuItem>
    </div>
  </div>
</template>
