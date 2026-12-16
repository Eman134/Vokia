<script setup lang="ts">
import { ChevronDown } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { projectColorOf } from '../../features/projects/projectColors'
import type { Project } from '../../features/projects/projectsApi'
import { useProjects } from '../../features/projects/useProjects'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import { isProjectPage, PROJECT_LIST_PAGE } from '../railNav'
import { useNavigation } from '../useNavigation'
import { CHEVRON_SIZE, MENU_DIVIDER_CLASSES, MENU_PANEL_CLASSES } from './topBarClasses'
import TopBarMenuItem from './TopBarMenuItem.vue'
import { useTopBarPopover } from './useTopBarPopover'

const props = defineProps<{ project: Project; terminalsActive: boolean }>()

const TRIGGER_CLASSES =
  'group inline-flex max-w-[200px] sm:max-w-[260px] cursor-pointer items-center gap-1.5 rounded-sm px-1.5 py-0.5 text-ink transition-colors hover:bg-hover'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const menu = useTopBarPopover()

async function selectProject(projectId: number): Promise<void> {
  menu.open.value = false
  if (projects.selected?.id !== projectId) await projects.select(projectId)
  if (!isProjectPage(navigation.page) || props.terminalsActive) navigation.goTo(navigation.rememberedPage(projectId))
}
</script>

<template>
  <div :ref="menu.root" class="relative min-w-0" @keydown.esc="menu.onEscape">
    <button
      :ref="menu.trigger"
      type="button"
      data-testid="breadcrumb-project-trigger"
      :aria-expanded="menu.open.value"
      :aria-label="t('app.topBar.switchProject')"
      :title="project.path || project.name"
      :class="[TRIGGER_CLASSES, menu.open.value && 'bg-surface-2', INK_FOCUS_CLASSES]"
      @click="menu.toggle"
    >
      <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" class="size-3.5 shrink-0" />
      <span class="truncate text-caption leading-none font-medium text-ink">{{ project.name }}</span>
      <UiIcon :icon="ChevronDown" :size="CHEVRON_SIZE" class="shrink-0 text-faint opacity-60 transition-opacity group-hover:opacity-100" />
    </button>
    <div v-if="menu.open.value" role="menu" :class="[MENU_PANEL_CLASSES, 'left-0 w-60']">
      <TopBarMenuItem v-for="item in projects.projects" :key="item.id" :active="item.id === project.id" @select="selectProject(item.id)">
        <ProjectIcon :icon="item.symbol" :color="projectColorOf(item)" class="size-3.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ item.name }}</span>
      </TopBarMenuItem>
      <div :class="MENU_DIVIDER_CLASSES" aria-hidden="true" />
      <button
        type="button"
        role="menuitem"
        :class="`flex w-full cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        @click="menu.closeAfter(() => navigation.goTo(PROJECT_LIST_PAGE))"
      >
        <span>{{ t('app.topBar.allProjects') }}</span>
      </button>
    </div>
  </div>
</template>
