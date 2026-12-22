<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ChevronDown, FolderPlus, Layers, MoreHorizontal, Search } from 'lucide-vue-next'
import { useAttention } from '../../features/decisions/useAttention'
import { projectColorOf } from '../../features/projects/projectColors'
import ProjectIcon from '../../features/projects/ProjectIcon.vue'
import type { Project } from '../../features/projects/projectsApi'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import { useSidebarThreads } from '../../features/workHub/sidebar/useSidebarThreads'
import UiIcon from '../../ui/UiIcon.vue'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { PAGE_LABELS } from '../railNav'
import { useNavigation } from '../useNavigation'
import ProjectActionsMenu from './ProjectActionsMenu.vue'
import { ICON_BUTTON_CLASSES, POPOVER_CLASSES, POPOVER_DIVIDER_CLASSES, POPOVER_ROW_CLASSES, ROW_CLASSES } from './sidebarClasses'

const { t } = useI18n()
const navigation = useNavigation()
const scope = useSidebarScope()
const threads = useSidebarThreads()
const attention = useAttention()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const panel = ref<HTMLElement>()
const searchField = ref<HTMLInputElement>()
const menu = usePopoverMenu(root, trigger)
const query = ref('')
const actionsFor = ref<{ project: Project; anchor: DOMRect; opener: HTMLElement } | null>(null)

const label = computed(() => scope.project?.name ?? t('app.topBar.allProjects'))
const matches = computed(() => {
  const text = query.value.trim().toLowerCase()
  return text ? threads.orderedProjects.filter((project) => project.name.toLowerCase().includes(text)) : threads.orderedProjects
})

function summary(running: number, waiting: number): string {
  const parts = [t('sidebar.runningCount', { count: running })]
  if (waiting > 0) parts.push(t('sidebar.needsYouCount', { count: waiting }))
  return parts.join(' · ')
}

async function toggle(): Promise<void> {
  menu.toggle()
  actionsFor.value = null
  if (!menu.open.value) return
  query.value = ''
  await nextTick()
  searchField.value?.focus()
}

function closeAnd(action: () => unknown): void {
  menu.close()
  actionsFor.value = null
  void action()
}

function openActions(project: Project, event: MouseEvent): void {
  const opener = event.currentTarget as HTMLElement
  actionsFor.value = { project, anchor: opener.getBoundingClientRect(), opener }
}

function closeActions(): void {
  actionsFor.value?.opener.focus()
  actionsFor.value = null
}

function onKeydown(event: KeyboardEvent): void {
  // No campo de busca, Home e End movem o cursor do texto.
  const editing = event.target === searchField.value && (event.key === 'Home' || event.key === 'End')
  if (event.key === 'Escape') menu.onEscape(event)
  else if (!editing && moveFocusInContainer(panel.value ?? null, '[role="menuitem"]', event.key)) event.preventDefault()
}
</script>

<template>
  <div ref="root" class="min-w-0 flex-1" @keydown="onKeydown">
    <button
      ref="trigger"
      type="button"
      data-testid="rail-project-switcher"
      :class="[ROW_CLASSES, 'font-semibold text-ink hover:bg-hover', menu.open.value && 'bg-hover']"
      aria-haspopup="menu"
      :aria-expanded="menu.open.value"
      :aria-label="`${t('app.topBar.switchProject')}: ${label}`"
      :title="scope.project?.path || label"
      @click="toggle"
    >
      <ProjectIcon v-if="scope.project" :icon="scope.project.symbol" :color="projectColorOf(scope.project)" class="size-3.75 shrink-0" />
      <UiIcon v-else :icon="Layers" :size="15" class="shrink-0 text-muted" />
      <span class="min-w-0 truncate">{{ label }}</span>
      <UiIcon :icon="ChevronDown" :size="12" class="shrink-0 text-muted" />
    </button>
    <div v-if="menu.open.value" ref="panel" role="menu" data-testid="rail-project-switcher-menu" :class="[POPOVER_CLASSES, 'inset-x-2 top-10']">
      <label class="mb-1 flex items-center gap-2 border-b border-line px-2 pt-0.5 pb-1.5">
        <UiIcon :icon="Search" :size="13" class="shrink-0 text-muted" />
        <input
          ref="searchField"
          v-model="query"
          type="text"
          :placeholder="t('sidebar.searchProjects')"
          :aria-label="t('sidebar.searchProjects')"
          class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
        />
      </label>
      <button type="button" role="menuitem" data-testid="sidebar-all-projects" :class="POPOVER_ROW_CLASSES" :aria-current="scope.allProjects ? 'true' : undefined" @click="closeAnd(scope.showAllProjects)">
        <UiIcon :icon="Layers" :size="15" class="shrink-0 text-muted" />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate">{{ t('app.topBar.allProjects') }}</span>
          <span class="truncate text-tiny text-muted">{{ summary(threads.runningCount(), attention.waiting.length) }}</span>
        </span>
        <Check v-if="scope.allProjects" class="size-3.5 shrink-0 text-accent" />
      </button>
      <div :class="POPOVER_DIVIDER_CLASSES" />
      <div class="flex max-h-72 flex-col overflow-y-auto">
        <div v-for="project in matches" :key="project.id" class="group/project relative">
          <button
            type="button"
            role="menuitem"
            data-testid="sidebar-project-option"
            :class="[POPOVER_ROW_CLASSES, 'pr-8']"
            :aria-current="scope.project?.id === project.id ? 'true' : undefined"
            @click="closeAnd(() => scope.showProject(project.id))"
          >
            <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" class="size-3.75 shrink-0" />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate">{{ project.name }}</span>
              <span class="truncate text-tiny text-muted">{{ summary(threads.runningCount(project.id), attention.countOf(project.id)) }}</span>
            </span>
            <Check v-if="scope.project?.id === project.id" class="size-3.5 shrink-0 text-accent" />
          </button>
          <button
            type="button"
            data-testid="rail-project-switcher-more"
            :class="[
              ICON_BUTTON_CLASSES,
              'absolute! top-1/2 right-1 size-5.5! -translate-y-1/2',
              actionsFor?.project.id === project.id ? 'opacity-100' : 'opacity-0 group-hover/project:opacity-100 focus-visible:opacity-100',
            ]"
            :title="t('sidebar.projectActions', { name: project.name })"
            :aria-label="t('sidebar.projectActions', { name: project.name })"
            aria-haspopup="menu"
            :aria-expanded="actionsFor?.project.id === project.id"
            @click.stop="openActions(project, $event)"
          >
            <MoreHorizontal class="size-3.5" />
          </button>
        </div>
        <p v-if="matches.length === 0" class="px-2 py-3 text-center text-tiny text-muted">{{ t('sidebar.noProjectFound') }}</p>
      </div>
      <div :class="POPOVER_DIVIDER_CLASSES" />
      <button type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="closeAnd(() => navigation.goTo('novo-projeto'))">
        <UiIcon :icon="FolderPlus" :size="15" class="shrink-0 text-muted" />
        {{ PAGE_LABELS['novo-projeto'] }}
      </button>
      <ProjectActionsMenu
        v-if="actionsFor"
        :key="actionsFor.project.id"
        :project="actionsFor.project"
        :anchor="actionsFor.anchor"
        @close="closeActions"
        @done="closeAnd(() => {})"
      />
    </div>
  </div>
</template>
