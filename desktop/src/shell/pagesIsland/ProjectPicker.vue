<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, FolderKanban, GitBranch } from 'lucide-vue-next'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { PAGE_LABELS } from '../railNav'
import { POPOVER_CLASSES, POPOVER_DIVIDER_CLASSES, POPOVER_HEADING_CLASSES, POPOVER_ROW_CLASSES } from '../sidebar/sidebarClasses'
import { useProjectPages } from './useProjectPages'

// O menu do projeto é o mesmo na ilha e na SubActionsBar; só mudam o gatilho (slot) e de que lado ele abre.
defineProps<{ triggerClass: string; panelClass: string }>()

const { t } = useI18n()
const pages = useProjectPages()
const threads = useSidebarThreads()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

const label = computed(() => pages.project?.name ?? t('pages.chooseProject'))
const heading = computed(() =>
  pages.pendingPage ? t('pages.openIn', { page: PAGE_LABELS[pages.pendingPage] }) : t('app.topBar.switchProject'),
)
const showBranches = computed(() => pages.pendingPage === null && pages.git.branch !== null)

watch(
  () => pages.pendingPage,
  (pending) => {
    if (pending !== null) menu.open.value = true
  },
)
watch(menu.open, async (isOpen) => {
  if (!isOpen) {
    pages.pendingPage = null
    return
  }
  void pages.git.loadBranches()
  await nextTick()
  panel.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
})

async function pickProject(projectId: number): Promise<void> {
  await pages.pickProject(projectId)
  menu.close()
}

async function pickBranch(name: string): Promise<void> {
  if (await pages.git.switchBranch(name)) menu.close()
}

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
      data-testid="project-pages-picker"
      :class="triggerClass"
      :aria-label="label"
      :title="label"
      aria-haspopup="menu"
      :aria-expanded="menu.open.value"
      @click="menu.toggle"
    >
      <ProjectIcon v-if="pages.project" :icon="pages.project.symbol" :color="projectColorOf(pages.project)" class="size-3.75 shrink-0" />
      <UiIcon v-else :icon="FolderKanban" :size="15" class="shrink-0" />
      <slot :label="label" />
    </button>
    <div v-if="menu.open.value" ref="panel" role="menu" :aria-label="heading" data-testid="project-pages-picker-menu" :class="[POPOVER_CLASSES, 'max-h-[70vh] w-58 overflow-y-auto', panelClass]">
      <p :class="POPOVER_HEADING_CLASSES">{{ heading }}</p>
      <button v-for="project in threads.orderedProjects" :key="project.id" type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" :aria-current="pages.project?.id === project.id ? 'true' : undefined" @click="pickProject(project.id)">
        <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" class="size-3.75 shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ project.name }}</span>
        <Check v-if="pages.project?.id === project.id" class="size-3.5 shrink-0 text-accent" />
      </button>
      <template v-if="showBranches">
        <div :class="POPOVER_DIVIDER_CLASSES" />
        <p :class="POPOVER_HEADING_CLASSES">{{ t('pages.switchBranch') }}</p>
        <button
          v-for="name in pages.git.branches"
          :key="name"
          type="button"
          role="menuitem"
          data-testid="project-pages-branch"
          :class="[POPOVER_ROW_CLASSES, 'disabled:cursor-not-allowed disabled:opacity-50']"
          :disabled="pages.git.switching"
          :aria-current="pages.git.branch === name ? 'true' : undefined"
          @click="pickBranch(name)"
        >
          <UiIcon :icon="GitBranch" :size="14" class="shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate" :title="name">{{ name }}</span>
          <Check v-if="pages.git.branch === name" class="size-3.5 shrink-0 text-accent" />
        </button>
      </template>
      <p v-if="pages.git.error" role="alert" class="wrap-break-word px-2 py-1.5 text-tiny text-danger">{{ pages.git.error }}</p>
    </div>
  </div>
</template>
