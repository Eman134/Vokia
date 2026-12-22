<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ChevronRight, Layers, ListFilter } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { STATUS_LOOKS, THREAD_STATUSES } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { ICON_BUTTON_CLASSES, ICON_BUTTON_ON_CLASSES, POPOVER_CLASSES, POPOVER_COMPACT_ROW_CLASSES, POPOVER_DIVIDER_CLASSES } from './sidebarClasses'

const FLYOUT_BRIDGE_CLASSES = "before:absolute before:inset-y-0 before:-left-3 before:w-3 before:content-['']"

const { t } = useI18n()
const scope = useSidebarScope()
const threads = useSidebarThreads()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)
const flyoutPinned = ref(false)
const label = computed(() => {
  const count = scope.statuses.length
  return count > 0 ? t('sidebar.filter.labelActive', { count }) : t('sidebar.filter.label')
})

function toggle(): void {
  flyoutPinned.value = false
  menu.toggle()
}

function pickProject(projectId: number): void {
  menu.close()
  void scope.showProject(projectId)
}

function pickAll(): void {
  menu.close()
  scope.showAllProjects()
}
</script>

<template>
  <div ref="root" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      data-testid="sidebar-filter"
      :class="[ICON_BUTTON_CLASSES, (menu.open.value || scope.statuses.length > 0) && ICON_BUTTON_ON_CLASSES]"
      :aria-label="label"
      :title="label"
      aria-haspopup="true"
      :aria-expanded="menu.open.value"
      @click="toggle"
    >
      <UiIcon :icon="ListFilter" :size="14" />
    </button>
    <div v-if="menu.open.value" role="group" :aria-label="t('sidebar.filter.label')" data-testid="sidebar-filter-menu" :class="[POPOVER_CLASSES, 'top-full right-0 mt-1 w-46']">
      <button
        v-for="status in THREAD_STATUSES"
        :key="status"
        type="button"
        :data-testid="`sidebar-filter-${status}`"
        :class="POPOVER_COMPACT_ROW_CLASSES"
        :aria-pressed="scope.statuses.includes(status)"
        @click="scope.toggleStatus(status)"
      >
        <UiIcon :path="STATUS_LOOKS[status].path" :size="14" :class="['shrink-0', STATUS_LOOKS[status].colorClass]" />
        <span class="min-w-0 flex-1 truncate">{{ t(STATUS_LOOKS[status].labelKey) }}</span>
        <span class="shrink-0 tabular-nums text-muted">{{ threads.statusCounts[status] }}</span>
        <span class="grid w-3.5 shrink-0 place-items-center text-accent"><Check v-if="scope.statuses.includes(status)" class="size-3.5" /></span>
      </button>
      <div :class="POPOVER_DIVIDER_CLASSES" />
      <div class="group/fly relative flex items-center rounded-sm hover:bg-hover">
        <button type="button" :class="POPOVER_COMPACT_ROW_CLASSES" :aria-current="scope.allProjects ? 'true' : undefined" @click="pickAll">
          <UiIcon :icon="Layers" :size="14" class="shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate">{{ t('app.topBar.allProjects') }}</span>
          <Check v-if="scope.allProjects" class="size-3.5 shrink-0 text-accent" />
        </button>
        <button
          type="button"
          data-testid="sidebar-filter-projects"
          :class="[ICON_BUTTON_CLASSES, 'w-5.5!']"
          :aria-label="t('sidebar.filter.chooseProject')"
          aria-haspopup="true"
          :aria-expanded="flyoutPinned"
          @click="flyoutPinned = !flyoutPinned"
        >
          <UiIcon :icon="ChevronRight" :size="12" />
        </button>
        <div
          role="group"
          :aria-label="t('nav.projects')"
          :class="[
            POPOVER_CLASSES,
            FLYOUT_BRIDGE_CLASSES,
            '-bottom-1.5 left-[calc(100%+8px)] w-43 max-sm:right-0 max-sm:bottom-full max-sm:left-auto',
            !flyoutPinned && 'hidden group-focus-within/fly:flex group-hover/fly:flex',
          ]"
        >
          <button
            v-for="project in threads.orderedProjects"
            :key="project.id"
            type="button"
            :class="POPOVER_COMPACT_ROW_CLASSES"
            :aria-current="scope.project?.id === project.id ? 'true' : undefined"
            @click="pickProject(project.id)"
          >
            <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" class="size-3.5 shrink-0" />
            <span class="min-w-0 flex-1 truncate">{{ project.name }}</span>
            <Check v-if="scope.project?.id === project.id" class="size-3.5 shrink-0 text-accent" />
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
