<script setup lang="ts">
import { computed, ref, watch } from 'vue'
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
import UiHandDivider from '../ui/UiHandDivider.vue'
import UiHandLine from '../ui/UiHandLine.vue'
import UiIcon from '../ui/UiIcon.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../ui/handDrawn'
import UsageAvatar from '../features/usage/UsageAvatar.vue'
import VokiaLogo from '../features/brand/VokiaLogo.vue'
import ProjectIcon from '../features/projects/ProjectIcon.vue'
import { projectColorOf } from '../features/projects/projectColors'
import type { Project } from '../features/projects/projectsApi'
import { useProjects } from '../features/projects/useProjects'
import { useGlobalSearch } from '../features/search/useGlobalSearch'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useFeed } from '../features/team/useFeed'

const NEW_PROJECT_PAGE: AppPage = 'novo-projeto'

const ITEM = `group relative flex h-9.5 [@media(max-height:860px)]:h-8.5 [@media(max-height:740px)]:h-7.5 cursor-pointer items-center rounded-md whitespace-nowrap text-left ${INK_FOCUS_CLASSES}`
const ITEM_EXPANDED_PAD = 'pr-2.5'
// Caixa fixa do ícone: mantém x e y do ícone iguais nos dois modos do trilho.
const ICON_BOX = 'grid size-9.5 [@media(max-height:860px)]:size-8.5 [@media(max-height:740px)]:size-7.5 flex-none place-items-center'
const PROJECT_BADGE = 'size-4.5 flex-none'
// SVG não estica por left/right como uma div: a largura precisa ser explícita para o traço não vazar do botão.
const ACTIVE_MARK = `${HAND_MARK_CLASSES} text-ink-pen! bottom-0.5 left-1.5 w-[calc(100%-0.75rem)]`
const ITEM_ON = 'text-ink-pen'
const ITEM_OFF = 'text-muted hover:bg-hover hover:text-ink'
const TOGGLE = 'cursor-pointer bg-transparent text-ink'
const GROUP = 'flex flex-col gap-0.5'
const SECTION_DIVIDER = 'my-0.5 h-px w-full shrink-0 bg-graphite-soft'
const ICON_SIZE = 17
const SEARCH_ICON = 'M6.8 11.9 C4.1 11.9 2.2 9.9 2.3 7.1 C2.4 4.3 4.3 2.4 7.1 2.4 C9.9 2.4 11.8 4.4 11.7 7.2 C11.6 9.9 9.7 11.9 6.8 11.9 M10.6 10.6 Q12.3 12.2 13.9 13.9'
const SEARCH_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘K' : 'Ctrl+K'
const SEARCH_KBD = 'ml-auto rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-faint'
const NEW_PROJECT_ICON = 'M8 3v10M3 8h10'
const PIN_GLYPH_PATH = 'M5.5 2.5h5M6 2.5v4L4.5 9h7L10 6.5v-4M8 9v5'
const SETTINGS_ICON =
  'M6.52 3.43 L6.69 1.84 L9.31 1.84 L9.48 3.43 L11.21 4.43 L12.68 3.78 L13.99 6.05 L12.69 7 L12.69 9 L13.99 9.95 L12.68 12.22 L11.21 11.57 L9.48 12.57 L9.31 14.16 L6.69 14.16 L6.52 12.57 L4.79 11.57 L3.32 12.22 L2.01 9.95 L3.31 9 L3.31 7 L2.01 6.05 L3.32 3.78 L4.79 4.43 Z M10 8 a2 2 0 1 0 -4 0 a2 2 0 1 0 4 0'
const PANEL_ICON = 'M2.2 2.7 Q8 2.2 13.8 2.7 Q14.1 8 13.7 13.3 Q8 13.7 2.3 13.2 Q1.9 8 2.2 2.7 M6 2.6 Q6.2 8 6 13.3'
const TERMINAL_ICON = 'M2.3 3.4 Q8 2.8 13.6 3.5 Q14 8 13.5 12.5 Q8 13.1 2.5 12.4 Q2.1 8 2.3 3.4 M4.6 6.2 L7.1 8 L4.6 9.8 M8.4 10 Q9.9 9.8 11.4 10'
const TERMINAL_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘`' : 'Ctrl+`'
const PANEL_COLLAPSE_ARROW = 'M11 6L9 8l2 2'
const PANEL_EXPAND_ARROW = 'M9 6l2 2-2 2'
const LABEL = 'overflow-hidden text-ellipsis text-label'
// O nome do projeto saiu do cabeçalho das páginas e vive aqui, no estilo manuscrito.
const PROJECT_LABEL = 'overflow-hidden text-ellipsis font-hand text-annotation'
const RAIL_MOTION = 'duration-260 ease-[cubic-bezier(0.22,1,0.36,1)]'
const SUBLIST = `grid transition-[grid-template-rows,opacity] ${RAIL_MOTION}`
const SUBLIST_OPEN = 'grid-rows-[1fr] opacity-100'
const SUBLIST_CLOSED = 'grid-rows-[0fr] opacity-0'

const { t } = useI18n()
const navigation = useNavigation()
// Novo projeto é página fora do trilho: o item Projetos segue ativo enquanto ela aparece.
const railPage = computed<AppPage>(() =>
  navigation.page === 'novo-projeto' ? PROJECT_LIST_PAGE : navigation.page,
)
const rail = useRail()
const { expanded } = storeToRefs(rail)
const projectsStore = useProjects()
const globalSearch = useGlobalSearch()
const ptyTerminals = usePtyTerminals()
const feed = useFeed()
const openProject = ref<string | null>(projectsStore.selected?.name ?? null)
watch(
  () => projectsStore.selected?.name ?? null,
  (name) => {
    openProject.value = name
  },
)
const itemSize = computed(() => [ITEM, expanded.value && ITEM_EXPANDED_PAD])
const togglePath = computed(() => `${PANEL_ICON} ${expanded.value ? PANEL_COLLAPSE_ARROW : PANEL_EXPAND_ARROW}`)
const toggleLabel = computed(() => (expanded.value ? t('nav.collapseMenu') : t('nav.expandMenu')))
const hasSingleProject = computed(() => projectsStore.projects.length === 1)
const MAX_RAIL_PROJECTS = 3
const visibleRailProjects = computed(() => {
  const all = projectsStore.projects
  if (all.length <= MAX_RAIL_PROJECTS) return all
  const selectedId = projectsStore.selected?.id ?? null
  const prioritized = [...all].sort((a, b) => {
    if (a.id === selectedId) return -1
    if (b.id === selectedId) return 1
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    return 0
  })
  return prioritized.slice(0, MAX_RAIL_PROJECTS)
})
const hiddenRailProjectsCount = computed(() =>
  Math.max(0, projectsStore.projects.length - visibleRailProjects.value.length),
)
const pinBusyId = ref<number | null>(null)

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

const terminalsTabActive = computed(() => ptyTerminals.workspaceOpen && !ptyTerminals.docked)

function isActive(page: AppPage) {
  if (terminalsTabActive.value) return false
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
    :class="`relative flex h-full shrink-0 flex-col items-start gap-3 bg-paper px-[25px] py-5 [@media(max-height:860px)]:gap-2 [@media(max-height:860px)]:py-3.5 [@media(max-height:740px)]:gap-1.5 [@media(max-height:740px)]:py-2.5 font-sans transition-[width] ${RAIL_MOTION}`"
    :style="{ width: `${expanded ? RAIL_EXPANDED_WIDTH : RAIL_COLLAPSED_WIDTH}px` }"
  >
    <UiHandDivider class="absolute inset-y-0 right-0 h-full text-line!" />
    <div class="flex shrink-0 items-center gap-2.5">
      <button
        type="button"
        :class="`${ICON_BOX} rounded-md text-ink [--logo-cut:var(--color-paper)] ${INK_FOCUS_CLASSES}`"
        :aria-label="t('nav.homeAria')"
        title="Vokia"
        @click="navigation.goTo(PROJECT_LIST_PAGE)"
      >
        <VokiaLogo variant="cheio" :size="24" />
      </button>
      <span v-if="expanded" class="order-2 text-lead text-ink">Vokia</span>
    </div>

    <div class="flex min-h-0 w-full flex-1 flex-col items-start gap-3 [@media(max-height:860px)]:gap-2 [@media(max-height:740px)]:gap-1.5 overflow-y-auto overflow-x-hidden [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
    <button
      type="button"
      data-testid="rail-global-search"
      :class="[itemSize, ITEM_OFF, 'shrink-0', expanded && 'w-full']"
      :aria-label="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      :title="`${t('nav.search')} (${SEARCH_SHORTCUT})`"
      @click="globalSearch.openDialog()"
    >
      <span :class="ICON_BOX">
        <UiIcon class="flex-none" :path="SEARCH_ICON" :size="ICON_SIZE" />
      </span>
      <span v-if="expanded" :class="LABEL">{{ t('nav.search') }}</span>
      <kbd v-if="expanded" :class="SEARCH_KBD">{{ SEARCH_SHORTCUT }}</kbd>
    </button>

    <nav :aria-label="t('nav.workspace')" :class="[GROUP, 'shrink-0', expanded && 'w-full']">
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
          <UiIcon class="flex-none" :path="item.path" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ item.label }}</span>
        <UiHandLine :class="[ACTIVE_MARK, handReveal(isActive(item.page))]" />
      </button>
    </nav>

    <div v-if="projectsStore.projects.length > 0 || projectsStore.loaded" :class="SECTION_DIVIDER" aria-hidden="true" />
    <nav
      v-if="projectsStore.projects.length > 0"
      :aria-label="t('nav.projects')"
      :class="[GROUP, 'shrink-0', expanded && 'w-full']"
    >
      <template v-for="(project, index) in visibleRailProjects" :key="project.id">
        <div v-if="index > 0" :class="SECTION_DIVIDER" aria-hidden="true" />
        <div
          class="flex flex-col rounded-md transition-colors"
          :class="isOpen(project.name) ? 'bg-surface-2/45 py-0.5' : undefined"
        >
        <div class="group/proj relative flex items-center">
          <button
            type="button"
            :class="[itemSize, ITEM_OFF, isOpen(project.name) && 'bg-surface-2', expanded && 'w-full', expanded && canPinProject(project) && 'pr-8']"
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
              'absolute right-1.5 grid size-6 place-items-center rounded-sm transition-opacity',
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
            <UiIcon :path="PIN_GLYPH_PATH" :size="13" />
          </button>
        </div>
        <div
          :id="groupId(project.name)"
          :class="[SUBLIST, isOpen(project.name) ? SUBLIST_OPEN : SUBLIST_CLOSED]"
          :inert="!isOpen(project.name)"
        >
          <div class="flex min-h-0 flex-col gap-0.5 overflow-hidden">
            <UiHandLine class="mx-1.5 my-0.75 h-1.5 text-line" />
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
                <UiIcon class="flex-none" :path="item.path" :size="ICON_SIZE" />
              </span>
              <span v-if="expanded" :class="LABEL">{{ item.label }}</span>
              <UiHandLine :class="[ACTIVE_MARK, handReveal(isActiveSubpage(project.name, item.page))]" />
            </button>
          </div>
        </div>
        </div>
      </template>
      <button
        v-if="expanded && hiddenRailProjectsCount > 0"
        type="button"
        data-testid="rail-more-projects"
        :class="[itemSize, ITEM_OFF, 'w-full pl-9.5 text-tiny font-medium']"
        @click="navigation.goTo(PROJECT_LIST_PAGE)"
      >
        <span :class="LABEL">{{ t('app.topBar.moreProjects', { count: hiddenRailProjectsCount }) }}</span>
      </button>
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
            <UiIcon class="flex-none" :path="NEW_PROJECT_ICON" :size="ICON_SIZE" />
          </span>
          <span v-if="expanded" :class="LABEL">{{ PAGE_LABELS[NEW_PROJECT_PAGE] }}</span>
        </button>
      </nav>
    </div>
    </div>

    <div class="mt-auto flex shrink-0 flex-col items-start gap-1" :class="expanded && 'w-full'">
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
        @click="ptyTerminals.toggleWorkspace()"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :path="TERMINAL_ICON" :size="ICON_SIZE" />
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
        <UiHandLine :class="[ACTIVE_MARK, handReveal(terminalsTabActive)]" />
      </button>
      <button
        type="button"
        :class="[itemSize, isActive('config') ? ITEM_ON : ITEM_OFF]"
        :aria-current="isActive('config') ? 'page' : undefined"
        :aria-label="PAGE_LABELS.config"
        :title="PAGE_LABELS.config"
        @click="navigation.goTo('config')"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :path="SETTINGS_ICON" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ PAGE_LABELS.config }}</span>
        <UiHandLine :class="[ACTIVE_MARK, handReveal(isActive('config'))]" />
      </button>
      <button
        v-if="rail.canExpand"
        type="button"
        :class="[itemSize, TOGGLE]"
        :aria-label="toggleLabel"
        :aria-expanded="expanded"
        :title="toggleLabel"
        @click="rail.toggle"
      >
        <span :class="ICON_BOX">
          <UiIcon class="flex-none" :path="togglePath" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ t('nav.collapse') }}</span>
      </button>
      <UsageAvatar class="-ml-0.75" :expanded="expanded" />
    </div>
  </div>
</template>
