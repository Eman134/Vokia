<script setup lang="ts">
import { ArrowLeftRight, Check, Pin, Plus, Search, Settings, Terminal } from 'lucide-vue-next'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import {
  PAGE_LABELS,
  PROJECT_LIST_PAGE,
  VISIBLE_PROJECT_TOOLS,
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
import { focusElement, moveFocusInContainer } from '../ui/keyboardNav'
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

const NEW_PROJECT_PAGE: AppPage = 'novo-projeto'

const ITEM = `group relative flex h-8 [@media(max-height:740px)]:h-7 cursor-pointer items-center rounded-md whitespace-nowrap text-left ${INK_FOCUS_CLASSES}`
const ITEM_EXPANDED_PAD = 'pr-2'
// Caixa fixa do ícone: mantém x e y do ícone iguais nos dois modos do trilho.
const ICON_BOX = 'grid size-8 [@media(max-height:740px)]:size-7 flex-none place-items-center'
const PROJECT_BADGE = 'size-4 flex-none'
const ITEM_ON = 'bg-surface-2/85 text-ink font-semibold'
const ITEM_OFF = 'text-muted hover:bg-hover hover:text-ink'
const RAIL_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0.5 left-8 right-2 text-ink-pen/80`
const GROUP = 'flex flex-col gap-0.5'
const SECTION_DIVIDER = 'my-0.5 h-px w-full shrink-0 bg-line'
const HEADER_ICON_BTN = `grid size-6 place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink cursor-pointer ${INK_FOCUS_CLASSES}`
const ICON_SIZE = 16
const SEARCH_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘K' : 'Ctrl+K'
const SEARCH_KBD = 'ml-auto rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-faint'
const TERMINAL_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘`' : 'Ctrl+`'
const LABEL = 'overflow-hidden text-ellipsis text-label'
const PROJECT_LABEL = 'overflow-hidden text-ellipsis text-control font-semibold text-ink'
const RAIL_MOTION = 'duration-260 ease-[cubic-bezier(0.22,1,0.36,1)]'
const SUBLIST = `grid transition-[grid-template-rows,opacity] ${RAIL_MOTION}`
const SUBLIST_OPEN = 'grid-rows-[1fr] opacity-100'
const SUBLIST_CLOSED = 'grid-rows-[0fr] opacity-0'

const { t } = useI18n()
const navigation = useNavigation()
// Novo projeto mantém Projetos ativo; Canvas (live-canvas) é um modo de Work e mantém Work ativo.
const railPage = computed<AppPage>(() => {
  if (navigation.page === 'novo-projeto') return PROJECT_LIST_PAGE
  if (navigation.page === 'live-canvas') return 'conversas'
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
  const all = projectsStore.projects
  const selectedId = projectsStore.selected?.id ?? null
  return [...all].sort((a, b) => {
    if (a.id === selectedId) return -1
    if (b.id === selectedId) return 1
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    return b.id - a.id
  })
})
const pinBusyId = ref<number | null>(null)
const switcherOpen = ref(false)
const switcherTriggerRef = ref<HTMLElement | null>(null)
const switcherMenuRef = ref<HTMLElement | null>(null)
const switcherStyle = ref<{ top: string; left: string }>({ top: '0px', left: '0px' })

async function toggleProjectSwitcher(): Promise<void> {
  if (switcherOpen.value) {
    switcherOpen.value = false
    return
  }
  switcherOpen.value = true
  await nextTick()
  const rect = switcherTriggerRef.value?.getBoundingClientRect()
  if (!rect) return
  const left = Math.min(rect.left, Math.max(8, window.innerWidth - 236))
  const top = Math.min(rect.bottom + 6, Math.max(8, window.innerHeight - 260))
  switcherStyle.value = { top: `${top}px`, left: `${left}px` }
  focusElement(switcherMenuRef.value?.querySelector<HTMLElement>('[role="menuitem"]'))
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
    :class="`relative flex h-full shrink-0 flex-col items-start gap-2 border-r border-line bg-paper px-3 py-3.5 [@media(max-height:740px)]:gap-1.5 [@media(max-height:740px)]:py-2.5 font-sans transition-[width] ${RAIL_MOTION}`"
    :style="{ width: `${expanded ? RAIL_EXPANDED_WIDTH : RAIL_COLLAPSED_WIDTH}px` }"
  >
    <div class="flex shrink-0 items-center gap-2">
      <button
        type="button"
        :class="`${ICON_BOX} rounded-md text-ink [--logo-cut:var(--color-paper)] ${INK_FOCUS_CLASSES}`"
        :aria-label="t('nav.homeAria')"
        title="Vokia"
        @click="navigation.goTo(PROJECT_LIST_PAGE)"
      >
        <VokiaLogo variant="cheio" :size="20" />
      </button>
      <span v-if="expanded" class="order-2 text-lead text-ink">Vokia</span>
    </div>

    <div class="flex min-h-0 w-full flex-1 flex-col items-start gap-2 [@media(max-height:740px)]:gap-1.5 overflow-hidden">
    <button
      type="button"
      data-testid="rail-global-search"
      :class="[itemSize, ITEM_OFF, 'shrink-0', expanded && 'w-full']"
      :aria-label="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      :title="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      @click="globalSearch.openDialog()"
    >
      <span :class="ICON_BOX">
        <UiIcon class="flex-none" :icon="Search" :size="ICON_SIZE" />
      </span>
      <span v-if="expanded" :class="LABEL">{{ t('nav.search') }}</span>
      <kbd v-if="expanded" :class="SEARCH_KBD">{{ SEARCH_SHORTCUT }}</kbd>
    </button>

    <nav
      :aria-label="t('nav.workspace')"
      :class="[GROUP, 'shrink-0', expanded && 'w-full']"
      @keydown="onNavKeydown"
    >
      <button
        v-for="item in VISIBLE_WORKSPACE_ITEMS"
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
          v-if="item.page === 'inbox' && inboxBadgeCount > 0"
          :class="
            expanded
              ? 'ml-auto rounded-full bg-accent-soft px-1.5 py-0.5 font-mono text-tiny font-semibold text-accent tabular-nums'
              : 'absolute top-1 right-1 grid min-w-4 place-items-center rounded-full bg-accent px-1 font-mono text-[10px] font-semibold text-accent-ink tabular-nums'
          "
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
          <div class="flex min-h-0 flex-col gap-0.5 overflow-hidden">
            <div class="mx-2 my-0.5 h-px bg-line/60" aria-hidden="true" />
            <button
              v-for="item in VISIBLE_PROJECT_TOOLS"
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

    <div class="mt-auto flex shrink-0 flex-col items-start gap-0.5" :class="expanded && 'w-full'">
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
        <kbd v-else-if="expanded" :class="SEARCH_KBD">{{ TERMINAL_SHORTCUT }}</kbd>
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
      class="fixed z-60 flex max-h-72 w-56 flex-col gap-0.5 overflow-y-auto rounded-md border border-line bg-surface p-1.5 shadow-paper"
      @keydown="onSwitcherMenuKeydown"
    >
      <button
        v-for="proj in visibleRailProjects"
        :key="proj.id"
        type="button"
        role="menuitem"
        :class="[
          'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
          proj.id === projectsStore.selected?.id ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          INK_FOCUS_CLASSES,
        ]"
        @click="pickProjectFromSwitcher(proj)"
      >
        <ProjectIcon :icon="proj.symbol" :color="projectColorOf(proj)" class="size-3.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ proj.name }}</span>
        <UiIcon v-if="proj.pinned" :icon="Pin" :size="11" class="shrink-0 text-accent" />
        <UiIcon v-if="proj.id === projectsStore.selected?.id" :icon="Check" :size="12" class="shrink-0 text-accent" />
      </button>
      <div class="my-1 h-px bg-line" aria-hidden="true" />
      <button
        type="button"
        role="menuitem"
        :class="`flex w-full cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        @click="closeSwitcher(); navigation.goTo(PROJECT_LIST_PAGE)"
      >
        <span>{{ t('app.topBar.allProjects') }}</span>
      </button>
    </div>
  </div>
</template>
