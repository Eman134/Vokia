<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Settings, Terminal } from 'lucide-vue-next'
import { usePtyTerminals } from '../../features/terminal/usePtyTerminals'
import UsageSummary from '../../features/usage/UsageSummary.vue'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { PAGE_LABELS } from '../railNav'
import { useNavigation } from '../useNavigation'
import { ICON_BUTTON_CLASSES, ICON_BUTTON_ON_CLASSES } from './sidebarClasses'

const ICON_SIZE = 15

const { t } = useI18n()
const navigation = useNavigation()
const terminals = usePtyTerminals()
const workspaceTree = useWorkspaceTree()

const terminalsOpen = computed(() => terminals.workspaceOpen)
const settingsOpen = computed(() => navigation.page === 'config' && !terminalsOpen.value && !workspaceTree.isEditorPageActive)
const terminalsLabel = computed(() =>
  terminals.totalCount > 0 ? `${t('nav.terminals')}: ${t('terminal.workspace.activeCount', { count: terminals.totalCount })}` : t('nav.terminals'),
)

function toggleTerminals(): void {
  if (workspaceTree.isEditorPageActive) workspaceTree.setEditorLayout('collapsed')
  terminals.toggleWorkspace()
}
</script>

<template>
  <footer class="relative flex shrink-0 items-center gap-1 pt-1.5 pr-2 pb-2.5 pl-2">
    <UiTooltip :text="terminalsLabel">
      <button
        type="button"
        data-testid="rail-terminals-button"
        data-terminal-launcher
        :class="[ICON_BUTTON_CLASSES, 'flex! w-auto! min-w-6.5 items-center justify-center gap-1 px-1.5 text-tiny', terminalsOpen && ICON_BUTTON_ON_CLASSES]"
        :aria-label="terminalsLabel"
        :aria-pressed="terminalsOpen"
        @click="toggleTerminals"
      >
        <UiIcon :icon="Terminal" :size="ICON_SIZE" />
        <span v-if="terminals.totalCount > 0" class="tabular-nums">{{ terminals.totalCount }}</span>
      </button>
    </UiTooltip>
    <UiTooltip :text="PAGE_LABELS.config">
      <button
        type="button"
        data-testid="sidebar-settings"
        :class="[ICON_BUTTON_CLASSES, settingsOpen && ICON_BUTTON_ON_CLASSES]"
        :aria-label="PAGE_LABELS.config"
        :aria-current="settingsOpen ? 'page' : undefined"
        @click="navigation.goTo('config')"
      >
        <UiIcon :icon="Settings" :size="ICON_SIZE" />
      </button>
    </UiTooltip>
    <span class="flex-1" />
    <UsageSummary />
  </footer>
</template>
