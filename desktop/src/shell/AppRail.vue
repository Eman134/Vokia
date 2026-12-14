<script setup lang="ts">
import { ArrowLeftRight, Pin, Plus, Search, Settings, Terminal } from 'lucide-vue-next'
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

const ITEM = `group relative flex h-8 [@media(max-height:740px)]:h-7 cursor-pointer items-center rounded-md whitespace-nowrap text-left ${INK_FOCUS_CLASSES}`
const ITEM_EXPANDED_PAD = 'pr-2'
// Caixa fixa do ícone: mantém x e y do ícone iguais nos dois modos do trilho.
const ICON_BOX = 'grid size-8 [@media(max-height:740px)]:size-7 flex-none place-items-center'
const PROJECT_BADGE = 'size-4 flex-none'
// SVG não estica por left/right como uma div: a largura precisa ser explícita para o traço não vazar do botão.
const ACTIVE_MARK = `${HAND_MARK_CLASSES} text-ink-pen! bottom-0.5 left-1.5 w-[calc(100%-0.75rem)]`
const ITEM_ON = 'text-ink-pen'
const ITEM_OFF = 'text-muted hover:bg-hover hover:text-ink'
const GROUP = 'flex flex-col gap-0.5'
const SECTION_DIVIDER = 'my-0.5 h-px w-full shrink-0 bg-graphite-soft'
const HEADER_ICON_BTN = `grid size-6 place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink cursor-pointer ${INK_FOCUS_CLASSES}`
const ICON_SIZE = 16
const SEARCH_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘K' : 'Ctrl+K'
const SEARCH_KBD = 'ml-auto rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-faint'
const TERMINAL_SHORTCUT = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform) ? '⌘`' : 'Ctrl+`'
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
    :class="`relative flex h-full shrink-0 flex-col items-start gap-2 bg-paper px-3 py-3.5 [@media(max-height:740px)]:gap-1.5 [@media(max-height:740px)]:py-2.5 font-sans transition-[width] ${RAIL_MOTION}`"
    :style="{ width: `${expanded ? RAIL_EXPANDED_WIDTH : RAIL_COLLAPSED_WIDTH}px` }"
  >
    <UiHandDivider class="absolute inset-y-0 right-0 h-full text-line!" />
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
          <UiIcon class="flex-none" :icon="item.icon" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ item.label }}</span>
        <UiHandLine :class="[ACTIVE_MARK, handReveal(isActive(item.page))]" />
      </button>
    </nav>

    <div v-if="projectsStore.projects.length > 0 || projectsStore.loaded" :class="SECTION_DIVIDER" aria-hidden="true" />
    <div v-if="expanded && projectsStore.loaded" class="flex w-full shrink-0 items-center justify-between px-1.5">
      <span class="text-tiny font-semibold tracking-wider text-faint uppercase">{{ t('nav.projects') }}</span>
      <div class="flex items-center gap-0.5">
        <button
          type="button"
          :class="HEADER_ICON_BTN"
          :aria-label="PAGE_LABELS.projetos"
          :title="PAGE_LABELS.projetos"
          @click="navigation.goTo(PROJECT_LIST_PAGE)"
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
    >
      <template v-for="(project, index) in visibleRailProjects" :key="project.id">
        <div v-if="index > 0" class="my-0.5 h-px w-full shrink-0 bg-line/60" aria-hidden="true" />
        <div
          class="flex flex-col rounded-md transition-colors"
          :class="isOpen(project.name) ? 'bg-surface-2/45 py-0.5' : undefined"
        >
        <div class="group/proj relative flex items-center">
          <button
            type="button"
            :class="[itemSize, ITEM_OFF, isOpen(project.name) && 'bg-surface-2', expanded && 'w-full', expanded && canPinProject(project) && 'pr-7']"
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
            <UiHandLine class="mx-1.5 my-0.5 h-1.5 text-line" />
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
              <UiHandLine :class="[ACTIVE_MARK, handReveal(isActiveSubpage(project.name, item.page))]" />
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
        @click="ptyTerminals.toggleWorkspace()"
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
          <UiIcon class="flex-none" :icon="Settings" :size="ICON_SIZE" />
        </span>
        <span v-if="expanded" :class="LABEL">{{ PAGE_LABELS.config }}</span>
        <UiHandLine :class="[ACTIVE_MARK, handReveal(isActive('config'))]" />
      </button>
      <UsageAvatar :expanded="expanded" />
    </div>
  </div>
</template>
