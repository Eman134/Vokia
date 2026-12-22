<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { SquarePen } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { STATUS_LOOKS } from '../../features/workHub/sidebar/threadStatuses'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { POPOVER_CLASSES, POPOVER_DIVIDER_CLASSES, POPOVER_HEADING_CLASSES, POPOVER_ROW_CLASSES } from './sidebarClasses'

const emit = defineEmits<{ error: [message: string] }>()

const { t } = useI18n()
const scope = useSidebarScope()
const threads = useSidebarThreads()
const workHub = useWorkHub()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

const projects = computed(() => {
  const current = scope.project
  return current ? [current, ...threads.orderedProjects.filter((project) => project.id !== current.id)] : threads.orderedProjects
})

async function create(projectId: number | null): Promise<void> {
  menu.close()
  try {
    await workHub.createThread(projectId)
  } catch (error) {
    emit('error', String(error))
  }
}
</script>

<template>
  <div ref="root" class="relative" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      data-testid="work-hub-new-thread"
      :class="['mb-1 flex h-6.5 w-full cursor-pointer items-center gap-2 rounded-md px-2 text-caption font-medium text-ink transition-colors hover:bg-hover', menu.open.value && 'bg-hover', INK_FOCUS_CLASSES]"
      aria-haspopup="menu"
      :aria-expanded="menu.open.value"
      @click="menu.toggle"
    >
      <UiIcon :icon="SquarePen" :size="14" class="text-muted" />
      {{ t('workHub.newThread') }}
    </button>
    <div v-if="menu.open.value" role="menu" data-testid="sidebar-new-thread-menu" :class="[POPOVER_CLASSES, 'inset-x-0 top-full max-h-80 overflow-y-auto']">
      <p :class="POPOVER_HEADING_CLASSES">{{ t('sidebar.newThreadIn') }}</p>
      <button v-for="project in projects" :key="project.id" type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="create(project.id)">
        <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" class="size-3.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ project.name }}</span>
        <span v-if="scope.project?.id === project.id" class="shrink-0 text-tiny text-muted">{{ t('sidebar.currentProject') }}</span>
      </button>
      <div v-if="projects.length > 0" :class="POPOVER_DIVIDER_CLASSES" />
      <button type="button" role="menuitem" data-testid="sidebar-new-thread-no-project" :class="POPOVER_ROW_CLASSES" @click="create(null)">
        <UiIcon :path="STATUS_LOOKS.chat.path" :size="14" class="shrink-0 text-muted" />
        <span class="flex min-w-0 flex-col">
          <span>{{ t('workHub.noProject') }}</span>
          <span class="text-tiny text-muted">{{ t('sidebar.justConversation') }}</span>
        </span>
      </button>
    </div>
  </div>
</template>
