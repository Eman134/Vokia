<script setup lang="ts">
import { ArrowLeftRight, Check, Folder, FolderKanban, FolderPlus, Inbox, MoreHorizontal, Pin, Plus, Search, Settings, Terminal, Trash2 } from 'lucide-vue-next'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import {
  PAGE_LABELS,
  PROJECT_LIST_PAGE,
  projectToolsFor,
  RAIL_COLLAPSED_WIDTH,
  RAIL_EXPANDED_WIDTH,
  VISIBLE_WORKSPACE_ITEMS,
  isProjectPage,
  type AppPage,
} from './railNav'
import { useNavigation } from './useNavigation'
import { useRail } from './useRail'
import UiIcon from '../ui/UiIcon.vue'
import UiHandLine from '../ui/UiHandLine.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../ui/handDrawn'
import { moveFocusInContainer } from '../ui/keyboardNav'
import UsageAvatar from '../features/usage/UsageAvatar.vue'
import VokiaLogo from '../features/brand/VokiaLogo.vue'
import ProjectIcon from '../features/projects/ProjectIcon.vue'
import { projectColorOf } from '../features/projects/projectColors'
import type { Project } from '../features/projects/projectsApi'
import { useProjects } from '../features/projects/useProjects'
import { useGlobalSearch } from '../features/search/useGlobalSearch'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useWorkspaceTree } from '../features/workspaceTree/useWorkspaceTree'
import { useFeed } from '../features/team/useFeed'
import { useDecisions } from '../features/decisions/useDecisions'
import { useLogs } from '../features/team/useLogs'
import { PROJECTS_SECTION_TITLE } from '../features/settings/configuracoesSample'
import { useConsole } from '../features/console/useConsole'

const NEW_PROJECT_PAGE: AppPage = 'novo-projeto'
const consoleStore = useConsole()
const projectMenuState = ref<{ project: Project; x: number; y: number } | null>(null)
const projectMenuRef = ref<HTMLElement | null>(null)

function openProjectMenu(project: Project, trigger: EventTarget | null): void {
  const rect = trigger instanceof HTMLElement ? trigger.getBoundingClientRect() : null
  const menuWidth = 176
  const menuHeight = 148
  const rawX = rect ? rect.left : 16
  const rawY = rect ? rect.bottom + 4 : 16
  projectMenuState.value = {
    project,
    x: Math.max(8, Math.min(rawX, window.innerWidth - menuWidth - 8)),
    y: Math.max(8, Math.min(rawY, window.innerHeight - menuHeight - 8)),
  }
}

function closeProjectMenu(): void {
  projectMenuState.value = null
}

function openProjectSettingsFromMenu(): void {
  closeProjectMenu()
  closeSwitcher()
  navigation.openSettingsSection(PROJECTS_SECTION_TITLE)
}

async function openProjectFilesFromMenu(project: Project): Promise<void> {
  closeProjectMenu()
  closeSwitcher()
  if (projectsStore.selected?.id !== project.id) {
    await projectsStore.select(project.id)
  }
  if (!workspaceTree.visible) {
    workspaceTree.toggleOpen()
  }
}

async function removeProjectFromMenu(project: Project): Promise<void> {
  closeProjectMenu()
  try {
    await projectsStore.remove(project.id)
    consoleStore.forgetProject(project.id)
    if (project.selected) await feed.restoreHistory()
  } catch (error) {
    console.warn('[rail] falha ao excluir projeto:', error)
  }
}

function onProjectMenuOutsidePointer(event: PointerEvent): void {
  if (!projectMenuState.value) return
  if (event.target instanceof Node && projectMenuRef.value?.contains(event.target)) return
  closeProjectMenu()
}

function onProjectMenuKeydown(event: KeyboardEvent): void {
  if (projectMenuState.value && event.key === 'Escape') {
    event.stopPropagation()
    closeProjectMenu()
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', onProjectMenuOutsidePointer)
  window.addEventListener('keydown', onProjectMenuKeydown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onProjectMenuOutsidePointer)
  window.removeEventListener('keydown', onProjectMenuKeydown)
})

const ITEM = `group relative flex h-7 cursor-pointer items-center rounded-md whitespace-nowrap text-left transition-colors ${INK_FOCUS_CLASSES}`
const ITEM_EXPANDED_PAD = 'pr-2'
// Caixa fixa do ícone: mantém x e y do ícone iguais nos dois modos do trilho.
const ICON_BOX = 'grid size-7 flex-none place-items-center'
const PROJECT_BADGE = 'size-4 flex-none'
const ITEM_ON = 'bg-surface-2/85 text-ink font-semibold'
const ITEM_OFF = 'text-muted hover:bg-hover/70 hover:text-ink'
const RAIL_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0.5 left-7 right-2 text-ink-pen/80`
const GROUP = 'flex flex-col gap-px'
const SECTION_DIVIDER = 'my-0.5 h-px w-full shrink-0 bg-line'
const HEADER_ICON_BTN = `grid size-6 place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink cursor-pointer transition-colors ${INK_FOCUS_CLASSES}`
const ICON_SIZE = 14
const SEARCH_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘K' : 'Ctrl+K'
const TERMINAL_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘`' : 'Ctrl+`'
const LABEL = 'overflow-hidden text-ellipsis text-caption'
const PROJECT_LABEL = 'overflow-hidden text-ellipsis text-caption font-semibold text-ink'
const RAIL_MOTION = 'duration-260 ease-[cubic-bezier(0.22,1,0.36,1)]'
const SUBLIST = `grid transition-[grid-template-rows,opacity] ${RAIL_MOTION}`
const SUBLIST_OPEN = 'grid-rows-[1fr] opacity-100'
const SUBLIST_CLOSED = 'grid-rows-[0fr] opacity-0'

const { t } = useI18n()
const navigation = useNavigation()
// Novo projeto mantém Projetos ativo.
const railPage = computed<AppPage>(() => {
  if (navigation.page === 'novo-projeto') return PROJECT_LIST_PAGE
  return navigation.page
})
const rail = useRail()
const { expanded } = storeToRefs(rail)
const projectsStore = useProjects()
const globalSearch = useGlobalSearch()
const ptyTerminals = usePtyTerminals()
const workspaceTree = useWorkspaceTree()
const feed = useFeed()
const decisions = useDecisions()
const logs = useLogs()
const compactWorkspaceItems = computed(() =>
  VISIBLE_WORKSPACE_ITEMS.filter((item) => item.page !== 'inbox' && item.page !== 'projetos'),
)
const inboxBadgeCount = computed(() => decisions.cards.length + logs.unreadCount)
const openProject = ref<string | null>(projectsStore.selected?.name ?? null)
watch(
  () => projectsStore.selected?.name ?? null,
  (name) => {
    openProject.value = name
  },
)
const itemSize = computed(() => [ITEM, expanded.value && ITEM_EXPANDED_PAD])
const hasSingleProject = computed(() => projectsStore.projects.length === 1)
const visibleRailProjects = computed(() => {
  return [...projectsStore.projects].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    const activityDiff = (b.lastActivityAt ?? 0) - (a.lastActivityAt ?? 0)
    return activityDiff !== 0 ? activityDiff : b.id - a.id
  })
})
const pinBusyId = ref<number | null>(null)
const switcherOpen = ref(false)
const switcherQuery = ref('')
const switcherTriggerRef = ref<HTMLElement | null>(null)
const switcherMenuRef = ref<HTMLElement | null>(null)
const switcherSearchRef = ref<HTMLInputElement | null>(null)
const switcherStyle = ref<{ top: string; left: string }>({ top: '0px', left: '0px' })
const filteredSwitcherProjects = computed(() => {
  const q = switcherQuery.value.trim().toLowerCase()
  if (!q) return visibleRailProjects.value
  return visibleRailProjects.value.filter((p) => p.name.toLowerCase().includes(q))
})

async function toggleProjectSwitcher(event?: MouseEvent): Promise<void> {
  if (switcherOpen.value) {
    switcherOpen.value = false
    return
  }
  switcherQuery.value = ''
  switcherOpen.value = true
  await nextTick()
  const triggerEl = (event?.currentTarget as HTMLElement | null) ?? switcherTriggerRef.value
  const rect = triggerEl?.getBoundingClientRect()
  if (rect) {
    const left = Math.min(rect.left, Math.max(8, window.innerWidth - 272))
    const top = Math.min(rect.bottom + 6, Math.max(8, window.innerHeight - 340))
    switcherStyle.value = { top: `${top}px`, left: `${left}px` }
  }
  switcherSearchRef.value?.focus()
}

function closeSwitcher(restoreFocus = false): void {
  if (!switcherOpen.value) return
  switcherOpen.value = false
  if (restoreFocus) switcherTriggerRef.value?.focus()
}

function onSwitcherPointerDown(event: PointerEvent): void {
  if (!switcherOpen.value) return
  const target = event.target as Node | null
  if (target && (switcherMenuRef.value?.contains(target) || switcherTriggerRef.value?.contains(target))) return
  closeSwitcher()
}

function onSwitcherKeydown(event: KeyboardEvent): void {
  if (switcherOpen.value && event.key === 'Escape') {
    event.preventDefault()
    closeSwitcher(true)
  }
}

function onSwitcherMenuKeydown(event: KeyboardEvent): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    if (moveFocusInContainer(switcherMenuRef.value, '[role="menuitem"]', event.key)) {
      event.preventDefault()
    }
  }
}

function onNavKeydown(event: KeyboardEvent): void {
  if (
    event.key === 'ArrowDown' ||
    event.key === 'ArrowUp' ||
    event.key === 'Home' ||
    event.key === 'End'
  ) {
    const navEl = event.currentTarget as HTMLElement | null
    if (moveFocusInContainer(navEl, 'button', event.key, event.target as HTMLElement, { wrap: false })) {
      event.preventDefault()
    }
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', onSwitcherPointerDown)
  document.addEventListener('keydown', onSwitcherKeydown)
})

onUnmounted(() => {
  document.removeEventListener('pointerdown', onSwitcherPointerDown)
  document.removeEventListener('keydown', onSwitcherKeydown)
})

async function pickProjectFromSwitcher(project: Project): Promise<void> {
  closeSwitcher()
  await enterProject(project)
}

function canPinProject(project: Project): boolean {
  return projectsStore.projects.length > 1 && project.path.trim() !== ''
}

async function togglePinProject(project: Project): Promise<void> {
  if (pinBusyId.value !== null) return
  pinBusyId.value = project.id
  try {
    await projectsStore.pin(project.pinned ? null : project.id)
  } catch (cause) {
    feed.feed.push({ type: 'error', message: cause instanceof Error ? cause.message : String(cause) })
  } finally {
    pinBusyId.value = null
  }
}

function toggleTerminals(): void {
  if (workspaceTree.isEditorPageActive) {
    workspaceTree.setEditorLayout('collapsed')
  }
  ptyTerminals.toggleWorkspace()
}

const terminalsTabActive = computed(() => ptyTerminals.workspaceOpen && !ptyTerminals.docked)

function isActive(page: AppPage) {
  if (terminalsTabActive.value || workspaceTree.isEditorPageActive) return false
  return page === railPage.value
}

function isOpen(projectName: string) {
  return hasSingleProject.value || openProject.value === projectName
}

function isActiveSubpage(projectName: string, page: AppPage) {
  return isOpen(projectName) && isActive(page)
}

function groupId(projectName: string) {
  return `rail-projeto-${projectName}`
}

async function enterProject(project: Project) {
  try {
    await navigation.enterProject(project)
  } catch (cause) {
    feed.feed.push({ type: 'error', message: cause instanceof Error ? cause.message : String(cause) })
  }
}

async function openProjectSubpage(project: Project, page: AppPage) {
  try {
    if (projectsStore.selected?.id !== project.id) {
      await projectsStore.select(project.id)
    }
    openProject.value = project.name
    navigation.goTo(page)
  } catch (cause) {
    feed.feed.push({ type: 'error', message: cause instanceof Error ? cause.message : String(cause) })
  }
}

function toggleProject(project: Project) {
  if (projectsStore.selected?.id === project.id && !isProjectPage(navigation.page)) {
    openProject.value = project.name
    navigation.goTo(navigation.rememberedPage(project.id))
  } else if (isOpen(project.name) && !hasSingleProject.value) {
    openProject.value = null
  } else if (projectsStore.selected?.id === project.id) {
    openProject.value = project.name
  } else {
    void enterProject(project)
  }
}
</script>

<template>
  <div
    :class="`relative flex h-full shrink-0 flex-col items-start border-r border-line bg-paper font-sans transition-[width] ${RAIL_MOTION}`"
    :style="{ width: `${expanded ? RAIL_EXPANDED_WIDTH : RAIL_COLLAPSED_WIDTH}px` }"
  >
    <div data-tauri-drag-region class="flex h-9 min-h-9 w-full shrink-0 items-center gap-1.5 border-b border-line px-2">
      <button
        type="button"
        :class="`${ICON_BOX} rounded-md text-ink [--logo-cut:var(--color-paper)] ${INK_FOCUS_CLASSES}`"
        :aria-label="t('nav.homeAria')"
        title="Vokia"
        @click="navigation.goTo(PROJECT_LIST_PAGE)"
      >
        <VokiaLogo variant="cheio" :size="16" />
      </button>
      <span v-if="expanded" data-tauri-drag-region class="text-label font-semibold tracking-tight text-ink">Vokia</span>
    </div>

    <div class="flex min-h-0 w-full flex-1 flex-col items-start gap-1 overflow-hidden px-2 pt-2 pb-1.5">
    <div v-if="expanded" class="flex w-full shrink-0 items-center gap-0.5">
      <button
        type="button"
        data-testid="rail-global-search"
        :class="[ITEM, ITEM_OFF, 'min-w-0 flex-1 pr-2']"
        :aria-label="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
        :title="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
        @click="globalSearch.openDialog()"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :icon="Search" :size="ICON_SIZE" />
        </span>
        <span :class="LABEL">{{ t('nav.search') }}</span>
      </button>
      <button
        type="button"
        :class="[HEADER_ICON_BTN, 'relative size-7', isActive('inbox') ? 'bg-surface-2 text-ink' : '']"
        :aria-label="PAGE_LABELS.inbox"
        :title="PAGE_LABELS.inbox"
        :aria-current="isActive('inbox') ? 'page' : undefined"
        @click="navigation.goTo('inbox')"
      >
        <UiIcon :icon="Inbox" :size="ICON_SIZE" />
        <span
          v-if="inboxBadgeCount > 0"
          class="absolute top-0.5 right-0.5 size-1.5 rounded-full bg-accent"
          aria-hidden="true"
        />
      </button>
      <button
        type="button"
        :class="[HEADER_ICON_BTN, 'size-7', isActive('projetos') || switcherOpen ? 'bg-surface-2 text-ink' : '']"
        :aria-label="PAGE_LABELS.projetos"
        :title="PAGE_LABELS.projetos"
        aria-haspopup="menu"
        :aria-expanded="switcherOpen"
        @click="toggleProjectSwitcher($event)"
      >
        <UiIcon :icon="FolderKanban" :size="ICON_SIZE" />
      </button>
    </div>

    <button
      v-else
      type="button"
      data-testid="rail-global-search"
      :class="[itemSize, ITEM_OFF, 'shrink-0']"
      :aria-label="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      :title="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      @click="globalSearch.openDialog()"
    >
      <span :class="ICON_BOX">
        <UiIcon class="flex-none" :icon="Search" :size="ICON_SIZE" />
      </span>
    </button>

    <nav
      :aria-label="t('nav.workspace')"
      :class="[GROUP, 'shrink-0', expanded && 'w-full']"
      @keydown="onNavKeydown"
    >
      <button
        v-for="item in (expanded ? compactWorkspaceItems : VISIBLE_WORKSPACE_ITEMS)"
        :key="item.page"
        type="button"
        :class="[itemSize, isActive(item.page) ? ITEM_ON : ITEM_OFF]"
        :aria-current="isActive(item.page) ? 'page' : undefined"
        :aria-label="item.label"
        :title="item.label"
        @click="navigation.goTo(item.page)"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :icon="item.icon" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ item.label }}</span>
        <UiHandLine v-if="expanded" :class="[RAIL_MARK_CLASSES, handReveal(isActive(item.page))]" />
        <span
          v-if="item.page === 'inbox' && inboxBadgeCount > 0 && !expanded"
          class="absolute top-1 right-1 grid min-w-3.5 place-items-center rounded-full bg-accent px-0.5 font-mono text-[9px] font-semibold text-accent-ink tabular-nums"
        >
          {{ inboxBadgeCount }}
        </span>
      </button>
    </nav>

    <div v-if="projectsStore.projects.length > 0 || projectsStore.loaded" :class="SECTION_DIVIDER" aria-hidden="true" />
    <div v-if="expanded && projectsStore.loaded" class="flex w-full shrink-0 items-center justify-between px-1.5">
      <span class="text-tiny font-semibold tracking-wider text-faint uppercase">{{ t('nav.projects') }}</span>
      <div class="flex items-center gap-0.5">
        <button
          ref="switcherTriggerRef"
          type="button"
          data-testid="rail-project-switcher"
          :class="HEADER_ICON_BTN"
          :aria-label="t('app.topBar.switchProject')"
          :aria-expanded="switcherOpen"
          :title="t('app.topBar.switchProject')"
          @click="toggleProjectSwitcher"
        >
          <UiIcon :icon="ArrowLeftRight" :size="13" />
        </button>
        <button
          type="button"
          :class="HEADER_ICON_BTN"
          :aria-label="PAGE_LABELS[NEW_PROJECT_PAGE]"
          :title="PAGE_LABELS[NEW_PROJECT_PAGE]"
          @click="navigation.goTo(NEW_PROJECT_PAGE)"
        >
          <UiIcon :icon="Plus" :size="14" />
        </button>
      </div>
    </div>
    <nav
      v-if="projectsStore.projects.length > 0"
      :aria-label="t('nav.projects')"
      :class="[GROUP, 'min-h-0 flex-1 overflow-y-auto overflow-x-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden', expanded && 'w-full']"
      @keydown="onNavKeydown"
    >
      <template v-for="(project, index) in visibleRailProjects" :key="project.id">
        <div v-if="index > 0" class="my-0.5 h-px w-full shrink-0 bg-line/60" aria-hidden="true" />
        <div
          class="flex flex-col rounded-md transition-colors"
          :class="isOpen(project.name) ? 'border border-line/70 bg-surface/75 p-0.5' : undefined"
        >
        <div class="group/proj relative flex items-center">
          <button
            type="button"
            :class="[itemSize, ITEM_OFF, isOpen(project.name) && 'bg-surface-2/70', expanded && 'w-full', expanded && canPinProject(project) && 'pr-7']"
            :aria-label="project.name"
            :aria-expanded="isOpen(project.name)"
            :aria-controls="groupId(project.name)"
            :title="project.name"
            @click="toggleProject(project)"
          >
            <span :class="ICON_BOX">
              <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" :class="PROJECT_BADGE" />
            </span>
            <span v-if="expanded" :class="PROJECT_LABEL">{{ project.name }}</span>
          </button>
          <button
            v-if="expanded && canPinProject(project)"
            type="button"
            data-testid="rail-project-pin"
            :disabled="pinBusyId === project.id"
            :class="[
              'absolute right-1 grid size-5.5 place-items-center rounded-sm transition-opacity',
              INK_FOCUS_CLASSES,
              project.pinned
                ? 'text-accent opacity-100 hover:bg-hover'
                : 'text-faint opacity-0 group-hover/proj:opacity-100 focus-visible:opacity-100 hover:bg-hover hover:text-ink',
            ]"
            :aria-label="project.pinned ? t('nav.unpinProject', { name: project.name }) : t('nav.pinProject', { name: project.name })"
            :title="project.pinned ? t('nav.unpinProject', { name: project.name }) : t('nav.pinProject', { name: project.name })"
            :aria-pressed="project.pinned"
            @click.stop="togglePinProject(project)"
          >
            <UiIcon :icon="Pin" :size="12" />
          </button>
        </div>
        <div
          :id="groupId(project.name)"
          :class="[SUBLIST, isOpen(project.name) ? SUBLIST_OPEN : SUBLIST_CLOSED]"
          :inert="!isOpen(project.name)"
        >
          <div class="flex min-h-0 flex-col gap-px overflow-hidden pl-0.5">
            <div class="mx-2 my-0.5 h-px bg-line/60" aria-hidden="true" />
            <button
              v-for="item in projectToolsFor(project.id === projectsStore.selected?.id && workspaceTree.hasGit)"
              :key="item.page"
              type="button"
              :class="[itemSize, isActiveSubpage(project.name, item.page) ? ITEM_ON : ITEM_OFF]"
              :aria-current="isActiveSubpage(project.name, item.page) ? 'page' : undefined"
              :aria-label="item.label"
              :title="item.label"
              @click="openProjectSubpage(project, item.page)"
            >
              <span :class="ICON_BOX">
                <UiIcon class="flex-none" :icon="item.icon" :size="ICON_SIZE" />
              </span>
              <span v-if="expanded" :class="LABEL">{{ item.label }}</span>
              <UiHandLine v-if="expanded" :class="[RAIL_MARK_CLASSES, handReveal(isActiveSubpage(project.name, item.page))]" />
            </button>
          </div>
        </div>
        </div>
      </template>
    </nav>
    <div v-else class="min-h-0 flex-1">
      <nav v-if="projectsStore.loaded" :aria-label="t('nav.projects')" :class="[GROUP, 'shrink-0', expanded && 'w-full']">
        <button
          type="button"
          :class="[itemSize, ITEM_OFF]"
          :aria-label="PAGE_LABELS[NEW_PROJECT_PAGE]"
          :title="PAGE_LABELS[NEW_PROJECT_PAGE]"
          @click="navigation.goTo(NEW_PROJECT_PAGE)"
        >
          <span :class="ICON_BOX">
            <UiIcon class="flex-none" :icon="Plus" :size="ICON_SIZE" />
          </span>
          <span v-if="expanded" :class="LABEL">{{ PAGE_LABELS[NEW_PROJECT_PAGE] }}</span>
        </button>
      </nav>
    </div>
    </div>

    <div class="mt-auto flex shrink-0 flex-col items-start gap-0.5 px-2 pb-2.5 pt-1" :class="expanded && 'w-full'">
      <button
        type="button"
        data-terminal-launcher
        data-testid="rail-terminals-button"
        :class="[
          itemSize,
          expanded && 'w-full',
          ptyTerminals.workspaceOpen ? ITEM_ON : ITEM_OFF,
        ]"
        :aria-current="terminalsTabActive ? 'page' : undefined"
        :aria-pressed="ptyTerminals.workspaceOpen"
        :aria-label="`${t('nav.terminals')} (${TERMINAL_SHORTCUT})`"
        :title="`${t('nav.terminals')} (${TERMINAL_SHORTCUT})`"
        @click="toggleTerminals()"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :icon="Terminal" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ t('nav.terminals') }}</span>
        <span
          v-if="expanded && ptyTerminals.totalCount > 0"
          class="ml-auto rounded-sm bg-mark-green px-1.5 py-0.5 font-mono text-tiny font-semibold text-mark-ink"
        >
          {{ ptyTerminals.totalCount }}
        </span>
        <span v-else-if="expanded" class="ml-auto font-mono text-[10px] text-faint">{{ TERMINAL_SHORTCUT }}</span>
        <span
          v-if="!expanded && ptyTerminals.totalCount > 0"
          class="absolute top-1 right-1 grid min-w-4 place-items-center rounded-full bg-mark-green px-1 font-mono text-tiny font-semibold tabular-nums text-mark-ink"
        >
          {{ ptyTerminals.totalCount }}
        </span>
      </button>
      <button
        type="button"
        :class="[itemSize, expanded && 'w-full', isActive('config') ? ITEM_ON : ITEM_OFF]"
        :aria-current="isActive('config') ? 'page' : undefined"
        :aria-label="PAGE_LABELS.config"
        :title="PAGE_LABELS.config"
        @click="navigation.goTo('config')"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :icon="Settings" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ PAGE_LABELS.config }}</span>
      </button>
      <UsageAvatar :expanded="expanded" />
    </div>

    <div
      v-if="switcherOpen"
      ref="switcherMenuRef"
      role="menu"
      data-testid="rail-project-switcher-menu"
      :style="switcherStyle"
      class="fixed z-60 flex w-64 flex-col overflow-hidden rounded-md border-[1.5px] border-ink/85 bg-surface shadow-paper"
      @keydown="onSwitcherMenuKeydown"
    >
      <div class="flex items-center gap-2 border-b border-line bg-paper/80 px-2.5 py-2">
        <Search class="size-3.5 shrink-0 text-muted" />
        <input
          ref="switcherSearchRef"
          v-model="switcherQuery"
          type="text"
          placeholder="Buscar projetos..."
          class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
        />
      </div>

      <div class="flex flex-col gap-0.5 p-1">
        <button
          type="button"
          role="menuitem"
          :class="`flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption font-medium text-ink transition-colors hover:bg-surface-2 ${INK_FOCUS_CLASSES}`"
          @click="closeSwitcher(); navigation.goTo(NEW_PROJECT_PAGE)"
        >
          <FolderPlus class="size-3.5 shrink-0 text-muted" />
          <span>{{ PAGE_LABELS[NEW_PROJECT_PAGE] }}</span>
        </button>
      </div>

      <div class="mx-2 h-px bg-line" aria-hidden="true" />

      <div class="flex max-h-64 flex-col gap-0.5 overflow-y-auto p-1">
        <div
          v-for="proj in filteredSwitcherProjects"
          :key="proj.id"
          class="group/sw relative flex items-center"
        >
          <button
            type="button"
            role="menuitem"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 pr-7 text-left text-caption transition-colors',
              proj.id === projectsStore.selected?.id ? 'bg-surface-2 font-semibold text-ink' : 'text-ink hover:bg-hover/70',
              INK_FOCUS_CLASSES,
            ]"
            @click="pickProjectFromSwitcher(proj)"
          >
            <span class="relative flex shrink-0">
              <ProjectIcon :icon="proj.symbol" :color="projectColorOf(proj)" class="size-4" />
              <span
                v-if="proj.id === projectsStore.selected?.id"
                class="absolute -right-1 -bottom-1 grid size-3 place-items-center rounded-full bg-accent text-accent-ink"
                aria-hidden="true"
              >
                <Check class="size-2" stroke-width="3" />
              </span>
            </span>
            <span class="min-w-0 flex-1 truncate">{{ proj.name }}</span>
          </button>
          <button
            type="button"
            data-testid="rail-project-switcher-more"
            :title="t('projects.edit')"
            :aria-label="t('projects.edit')"
            :aria-expanded="projectMenuState?.project.id === proj.id"
            :class="[
              'absolute right-1 grid size-5.5 cursor-pointer place-items-center rounded-sm transition-opacity hover:bg-hover text-muted hover:text-ink',
              projectMenuState?.project.id === proj.id || proj.pinned
                ? 'opacity-100'
                : 'opacity-0 group-hover/sw:opacity-100 focus-visible:opacity-100',
            ]"
            @click.stop="openProjectMenu(proj, $event.currentTarget)"
          >
            <MoreHorizontal class="size-3.5" />
          </button>
        </div>
        <p v-if="filteredSwitcherProjects.length === 0" class="px-2 py-3 text-center text-tiny text-faint">
          Nenhum projeto encontrado.
        </p>
      </div>
    </div>

    <Teleport to="body">
      <div
        v-if="projectMenuState"
        ref="projectMenuRef"
        role="menu"
        :style="{ left: `${projectMenuState.x}px`, top: `${projectMenuState.y}px` }"
        class="fixed z-70 flex w-44 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
      >
        <button
          v-if="canPinProject(projectMenuState.project)"
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption font-medium text-ink transition-colors hover:bg-hover"
          @click="void togglePinProject(projectMenuState.project); closeProjectMenu()"
        >
          <Pin class="size-3.5 shrink-0 text-muted" />
          <span>{{ projectMenuState.project.pinned ? t('projects.unpin') : t('projects.pin') }}</span>
        </button>
        <button
          v-if="projectMenuState.project.path.trim() !== ''"
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption font-medium text-ink transition-colors hover:bg-hover"
          @click="void openProjectFilesFromMenu(projectMenuState.project)"
        >
          <Folder class="size-3.5 shrink-0 text-muted" />
          <span>{{ t('workspaceTree.toggleLabel') }}</span>
        </button>
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption font-medium text-ink transition-colors hover:bg-hover"
          @click="openProjectSettingsFromMenu"
        >
          <Settings class="size-3.5 shrink-0 text-muted" />
          <span>{{ PAGE_LABELS.config }}</span>
        </button>
        <hr class="mx-1 my-0.5 border-t border-line" />
        <button
          type="button"
          role="menuitem"
          class="flex w-full cursor-pointer items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-caption font-medium text-danger transition-colors hover:bg-danger/10"
          @click="void removeProjectFromMenu(projectMenuState.project)"
        >
          <Trash2 class="size-3.5 shrink-0" />
          <span>{{ t('common.delete') }}</span>
        </button>
      </div>
    </Teleport>
  </div>
</template>
