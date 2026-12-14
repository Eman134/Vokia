<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import ProjectIcon from '../features/projects/ProjectIcon.vue'
import { projectColorOf } from '../features/projects/projectColors'
import { useProjects } from '../features/projects/useProjects'
import { GENERAL_CHANNEL_NAME, LOGS_CHANNEL_NAME } from '../features/channels/channelRouting'
import { useChannels } from '../features/channels/useChannels'
import { useLearningSuggestions } from '../features/memory/useLearningSuggestions'
import { splitThreads } from '../features/team/threadStatus'
import type { ConversationScreen } from '../features/team/timeline'
import { useFeed } from '../features/team/useFeed'
import { useRoster } from '../features/team/useRoster'
import { useThreads } from '../features/team/useThreads'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useWorkspaceTree } from '../features/workspaceTree/useWorkspaceTree'
import { INK_FOCUS_CLASSES } from '../ui/handDrawn'
import UiIcon from '../ui/UiIcon.vue'
import {
  isProjectPage,
  PAGE_LABELS,
  PROJECT_LIST_PAGE,
  VISIBLE_PROJECT_TOOLS,
  VISIBLE_WORKSPACE_ITEMS,
  type AppPage,
} from './railNav'
import { useNavigation } from './useNavigation'
import { useShellLayout, type ShellLayoutState } from './useShellLayout'

const CHEVRON_DOWN = 'M4.5 6.5 8 10l3.5-3.5'
const RAIL_SHOW_ICON = 'M2 2.5h12v11H2zM6 2.5v11M9 6l2 2-2 2'
const FILES_ICON =
  'M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.3 1.5h4.7A1.5 1.5 0 0 1 14 6v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z'
const VIEW_SETTINGS_ICON =
  'M2.5 4.5h11M2.5 8h11M2.5 11.5h11M5.5 3v3M10.5 6.5v3M6.5 10v3'
const PLUS_ICON = 'M8 3v10M3 8h10'
const DOCK_ICON = 'M2 2.5h12v11H2zM2 9h12'
const MINIMIZE_ICON = 'M3.5 8h9'
const TERMINAL_ICON = 'M2.3 3.4 Q8 2.8 13.6 3.5 Q14 8 13.5 12.5 Q8 13.1 2.5 12.4 Q2.1 8 2.3 3.4 M4.6 6.2 L7.1 8 L4.6 9.8 M8.4 10 Q9.9 9.8 11.4 10'
const CHECK_ICON = 'M3.5 8.5 6.5 11.5 12.5 5'
const MEMORY_ICON =
  'M8 3.2C5.9 2.2 3.2 3.4 3.2 5.9c0 .7.2 1.3.5 1.8-.6.6-.9 1.4-.9 2.3 0 1.9 1.4 3.3 3.3 3.3.7 0 1.4-.2 1.9-.6 M8 3.2c2.1-1 4.8.2 4.8 2.7 0 .7-.2 1.3-.5 1.8.6.6.9 1.4.9 2.3 0 1.9-1.4 3.3-3.3 3.3-.7 0-1.4-.2-1.9-.6 M8 3.2v9.5 M5.2 6.5h1.3 M9.5 6.5h1.3 M5 9.8h1.5 M9.5 9.8h1.5'

type OpenMenu = 'project' | 'page' | 'conversation' | 'settings' | null

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const ptyTerminals = usePtyTerminals()
const workspaceTree = useWorkspaceTree()
const channels = useChannels()
const feed = useFeed()
const threads = useThreads()
const roster = useRoster()
const learningStore = useLearningSuggestions()

const openMenu = ref<OpenMenu>(null)
const barRef = ref<HTMLElement | null>(null)
const projectTriggerRef = ref<HTMLElement | null>(null)
const pageTriggerRef = ref<HTMLElement | null>(null)
const conversationTriggerRef = ref<HTMLElement | null>(null)
const settingsTriggerRef = ref<HTMLElement | null>(null)

const terminalsTabActive = computed(() => ptyTerminals.workspaceOpen && !ptyTerminals.docked)
const activeProject = computed(() => projects.selected)
const showProjectSegment = computed(
  () => activeProject.value !== null && (isProjectPage(navigation.page) || terminalsTabActive.value),
)
const pageLabel = computed(() =>
  terminalsTabActive.value ? t('nav.terminals') : (PAGE_LABELS[navigation.page] ?? ''),
)
const siblingPages = computed(() =>
  isProjectPage(navigation.page) ? VISIBLE_PROJECT_TOOLS : VISIBLE_WORKSPACE_ITEMS,
)
const isWorkModePage = computed(
  () => !terminalsTabActive.value && (navigation.page === 'conversas' || navigation.page === 'live-canvas'),
)

function shortThreadId(thread: { itemId: string; publicId?: string }): string | null {
  const raw = (thread.publicId ?? thread.itemId).trim()
  return raw.length > 0 && raw.length <= 12 ? raw : null
}

function formatThreadLabel(thread: { itemId: string; publicId?: string; title: string }): string {
  const id = shortThreadId(thread)
  return id ? `${id} · ${thread.title}` : thread.title
}

const orderedThreads = computed(() => {
  const { active, done } = splitThreads(threads.threads)
  const byRecent = (a: { lastActivity: number }, b: { lastActivity: number }) => b.lastActivity - a.lastActivity
  return [...active.sort(byRecent), ...done.sort(byRecent)]
})

const conversationSubLabel = computed(() => {
  if (terminalsTabActive.value || navigation.page !== 'conversas') return null
  const screen = feed.screen
  if (screen.kind === 'channel') {
    if (screen.channel === GENERAL_CHANNEL_NAME) return `#${GENERAL_CHANNEL_NAME}`
    const found = channels.channels.find((c) => c.id === screen.channel)
    return found ? `#${found.name}` : null
  }
  if (screen.kind === 'triage') return t('nav.backlog')
  if (screen.kind === 'logs') return LOGS_CHANNEL_NAME
  if (screen.kind === 'agent') return `@${screen.agent}`
  if (screen.kind === 'copy') return `@${screen.baseAgent}`
  if (screen.kind === 'thread') {
    const thread = threads.find(screen.itemId)
    if (screen.subItemId) {
      const sub = thread?.subthreads.find((s) => s.itemId === screen.subItemId)
      return sub ? formatThreadLabel(sub) : screen.subItemId
    }
    return thread ? formatThreadLabel(thread) : screen.itemId
  }
  return null
})

const viewToggleItems: readonly { key: keyof ShellLayoutState; labelKey: string }[] = [
  { key: 'showRail', labelKey: 'app.topBar.toggleRail' },
  { key: 'showBreadcrumb', labelKey: 'app.topBar.toggleBreadcrumb' },
  { key: 'showPageTitle', labelKey: 'app.topBar.togglePageTitle' },
  { key: 'showConversationSidebar', labelKey: 'app.topBar.toggleConversationSidebar' },
  { key: 'showFilesEdgeTab', labelKey: 'app.topBar.toggleFilesEdgeTab' },
  { key: 'showActionBar', labelKey: 'app.topBar.toggleActionBar' },
]

function toggleMenu(menu: Exclude<OpenMenu, null>): void {
  openMenu.value = openMenu.value === menu ? null : menu
}

function closeMenus(restoreFocus = false): void {
  const prev = openMenu.value
  openMenu.value = null
  if (!restoreFocus) return
  if (prev === 'project') projectTriggerRef.value?.focus()
  else if (prev === 'page') pageTriggerRef.value?.focus()
  else if (prev === 'conversation') conversationTriggerRef.value?.focus()
  else if (prev === 'settings') settingsTriggerRef.value?.focus()
}

function selectConversation(screen: ConversationScreen): void {
  closeMenus()
  feed.showScreen(screen)
}

async function selectProject(projectId: number): Promise<void> {
  closeMenus()
  if (projects.selected?.id !== projectId) {
    await projects.select(projectId)
  }
  if (!isProjectPage(navigation.page) || terminalsTabActive.value) {
    navigation.goTo(navigation.rememberedPage(projectId))
  }
}

function navigateTo(page: AppPage): void {
  closeMenus()
  navigation.goTo(page)
}

function toggleFilesPanel(): void {
  if (!shellLayout.showFilesEdgeTab) {
    shellLayout.set('showFilesEdgeTab', true)
    workspaceTree.setPinned(true)
    return
  }
  if (workspaceTree.visible) {
    workspaceTree.toggleOpen()
    return
  }
  workspaceTree.setPinned(true)
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (openMenu.value === null) return
  const target = event.target as Node | null
  if (target && barRef.value?.contains(target)) return
  closeMenus()
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && openMenu.value !== null) {
    event.preventDefault()
    closeMenus(true)
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocumentPointerDown)
  document.addEventListener('keydown', onDocumentKeydown)
})

onUnmounted(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown)
  document.removeEventListener('keydown', onDocumentKeydown)
})
</script>

<template>
  <header
    ref="barRef"
    class="relative z-46 flex h-10 min-h-10 shrink-0 select-none items-center justify-between gap-2 border-b border-line bg-paper px-3 md:px-4"
    data-testid="app-top-bar"
    :aria-label="t('app.topBar.aria')"
  >
    <div class="flex min-w-0 flex-1 items-center gap-1.5">
      <button
        v-if="!shellLayout.showRail"
        type="button"
        data-testid="topbar-show-rail"
        :class="`grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        :title="t('app.topBar.showRail')"
        :aria-label="t('app.topBar.showRail')"
        @click="shellLayout.set('showRail', true)"
      >
        <UiIcon :path="RAIL_SHOW_ICON" :size="15" />
      </button>

      <nav
        v-if="shellLayout.showBreadcrumb"
        class="flex min-w-0 items-center gap-1 text-small"
        data-testid="project-context-bar"
        :aria-label="activeProject ? t('app.projectContextAria', { project: activeProject.name, page: pageLabel }) : pageLabel"
      >
        <button
          type="button"
          :class="`inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          @click="navigateTo(PROJECT_LIST_PAGE)"
        >
          <span class="font-medium tracking-tight">Vokia</span>
        </button>

        <template v-if="showProjectSegment && activeProject">
          <span class="text-graphite-soft" aria-hidden="true">/</span>
          <div class="relative min-w-0">
            <button
              ref="projectTriggerRef"
              type="button"
              data-testid="breadcrumb-project-trigger"
              :aria-expanded="openMenu === 'project'"
              :aria-label="t('app.topBar.switchProject')"
              :title="activeProject.path || activeProject.name"
              :class="[
                'group inline-flex max-w-[200px] sm:max-w-[260px] cursor-pointer items-center gap-1.5 rounded-sm px-1.5 py-0.5 transition-colors hover:bg-hover',
                openMenu === 'project' ? 'bg-surface-2 text-ink' : 'text-ink',
                INK_FOCUS_CLASSES,
              ]"
              @click="toggleMenu('project')"
            >
              <ProjectIcon
                :icon="activeProject.symbol"
                :color="projectColorOf(activeProject)"
                class="size-3.5 shrink-0"
              />
              <span class="truncate font-hand text-[15px] leading-none font-semibold text-ink">
                {{ activeProject.name }}
              </span>
              <UiIcon
                :path="CHEVRON_DOWN"
                :size="11"
                class="shrink-0 text-faint opacity-60 transition-opacity group-hover:opacity-100"
              />
            </button>

            <div
              v-if="openMenu === 'project'"
              role="menu"
              class="absolute left-0 top-full z-50 mt-1.5 flex w-60 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
            >
              <button
                v-for="proj in projects.projects"
                :key="proj.id"
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  proj.id === activeProject.id ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="selectProject(proj.id)"
              >
                <ProjectIcon :icon="proj.symbol" :color="projectColorOf(proj)" class="size-3.5 shrink-0" />
                <span class="min-w-0 flex-1 truncate">{{ proj.name }}</span>
                <UiIcon v-if="proj.id === activeProject.id" :path="CHECK_ICON" :size="12" class="shrink-0 text-accent" />
              </button>
              <div class="my-1 h-px bg-line" aria-hidden="true" />
              <button
                type="button"
                role="menuitem"
                :class="`flex w-full cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
                @click="navigateTo(PROJECT_LIST_PAGE)"
              >
                <span>{{ t('app.topBar.allProjects') }}</span>
              </button>
            </div>
          </div>
        </template>

        <template v-if="terminalsTabActive || (shellLayout.showPageTitle && pageLabel)">
          <span class="text-graphite-soft" aria-hidden="true">/</span>
          <div v-if="!terminalsTabActive" class="relative min-w-0">
            <button
              ref="pageTriggerRef"
              type="button"
              data-testid="breadcrumb-page-trigger"
              :aria-expanded="openMenu === 'page'"
              :aria-label="t('app.topBar.switchPage')"
              :class="[
                'group inline-flex cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 font-semibold tracking-tight transition-colors hover:bg-hover',
                openMenu === 'page' ? 'bg-surface-2 text-ink' : 'text-ink',
                INK_FOCUS_CLASSES,
              ]"
              @click="toggleMenu('page')"
            >
              <span class="truncate text-[clamp(0.8125rem,1.1vw,0.9375rem)]">{{ pageLabel }}</span>
              <UiIcon
                :path="CHEVRON_DOWN"
                :size="11"
                class="shrink-0 text-faint opacity-50 transition-opacity group-hover:opacity-100"
              />
            </button>

            <div
              v-if="openMenu === 'page'"
              role="menu"
              class="absolute left-0 top-full z-50 mt-1.5 flex w-52 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
            >
              <button
                v-for="item in siblingPages"
                :key="item.page"
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  item.page === navigation.page ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="navigateTo(item.page)"
              >
                <UiIcon :path="item.path" :size="14" class="shrink-0" />
                <span class="min-w-0 flex-1 truncate">{{ item.label }}</span>
                <UiIcon v-if="item.page === navigation.page" :path="CHECK_ICON" :size="12" class="shrink-0 text-accent" />
              </button>
            </div>
          </div>

          <span
            v-else
            class="inline-flex items-center gap-1.5 px-1.5 py-0.5 font-semibold tracking-tight text-ink"
          >
            <UiIcon :path="TERMINAL_ICON" :size="13" class="shrink-0 text-accent" />
            <span class="truncate text-[clamp(0.8125rem,1.1vw,0.9375rem)]">{{ t('terminal.workspace.title') }}</span>
            <span class="font-mono text-tiny font-normal text-faint">
              {{ t('terminal.workspace.activeCount', { count: ptyTerminals.activeCount }) }}
            </span>
          </span>
        </template>

        <template v-if="conversationSubLabel">
          <span class="text-graphite-soft max-sm:hidden" aria-hidden="true">›</span>
          <div class="relative min-w-0 max-sm:hidden">
            <button
              ref="conversationTriggerRef"
              type="button"
              data-testid="breadcrumb-conversation-trigger"
              :aria-expanded="openMenu === 'conversation'"
              :aria-label="t('app.topBar.switchConversation')"
              :title="conversationSubLabel"
              :class="[
                'group inline-flex max-w-[200px] cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-tiny font-medium transition-colors hover:bg-hover hover:text-ink',
                openMenu === 'conversation' ? 'bg-surface-2 text-ink' : 'text-muted',
                INK_FOCUS_CLASSES,
              ]"
              @click="toggleMenu('conversation')"
            >
              <span class="truncate">{{ conversationSubLabel }}</span>
              <UiIcon
                :path="CHEVRON_DOWN"
                :size="11"
                class="shrink-0 text-faint opacity-50 transition-opacity group-hover:opacity-100"
              />
            </button>

            <div
              v-if="openMenu === 'conversation'"
              role="menu"
              data-testid="breadcrumb-conversation-menu"
              class="absolute left-0 top-full z-50 mt-1.5 flex max-h-80 w-64 flex-col gap-0.5 overflow-y-auto rounded-md border border-line bg-surface p-1.5 shadow-paper"
            >
              <p class="px-2 pt-0.5 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">
                {{ t('team.sidebar.channels') }}
              </p>
              <button
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  feed.screen.kind === 'channel' && feed.screen.channel === GENERAL_CHANNEL_NAME
                    ? 'bg-surface-2 font-semibold text-ink'
                    : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="selectConversation({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })"
              >
                <span class="min-w-0 flex-1 truncate">#{{ GENERAL_CHANNEL_NAME }}</span>
                <UiIcon
                  v-if="feed.screen.kind === 'channel' && feed.screen.channel === GENERAL_CHANNEL_NAME"
                  :path="CHECK_ICON"
                  :size="12"
                  class="shrink-0 text-accent"
                />
              </button>
              <button
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  feed.screen.kind === 'triage' ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="selectConversation({ kind: 'triage' })"
              >
                <span class="min-w-0 flex-1 truncate">{{ t('nav.backlog') }}</span>
                <UiIcon v-if="feed.screen.kind === 'triage'" :path="CHECK_ICON" :size="12" class="shrink-0 text-accent" />
              </button>
              <button
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  feed.screen.kind === 'logs' ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="selectConversation({ kind: 'logs' })"
              >
                <span class="min-w-0 flex-1 truncate">{{ LOGS_CHANNEL_NAME }}</span>
                <UiIcon v-if="feed.screen.kind === 'logs'" :path="CHECK_ICON" :size="12" class="shrink-0 text-accent" />
              </button>
              <button
                v-for="channel in channels.channels"
                :key="channel.id"
                type="button"
                role="menuitem"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                  feed.screen.kind === 'channel' && feed.screen.channel === channel.id
                    ? 'bg-surface-2 font-semibold text-ink'
                    : 'text-muted hover:bg-hover hover:text-ink',
                  INK_FOCUS_CLASSES,
                ]"
                @click="selectConversation({ kind: 'channel', channel: channel.id })"
              >
                <span class="min-w-0 flex-1 truncate">#{{ channel.name }}</span>
                <UiIcon
                  v-if="feed.screen.kind === 'channel' && feed.screen.channel === channel.id"
                  :path="CHECK_ICON"
                  :size="12"
                  class="shrink-0 text-accent"
                />
              </button>

              <template v-if="orderedThreads.length > 0">
                <div class="my-1 h-px shrink-0 bg-line" aria-hidden="true" />
                <p class="px-2 pt-0.5 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">
                  {{ t('team.sidebar.threads') }}
                </p>
                <button
                  v-for="thread in orderedThreads"
                  :key="thread.itemId"
                  type="button"
                  role="menuitem"
                  :class="[
                    'flex w-full cursor-pointer items-center gap-1.5 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                    feed.screen.kind === 'thread' && feed.screen.itemId === thread.itemId
                      ? 'bg-surface-2 font-semibold text-ink'
                      : thread.status === 'done'
                        ? 'text-faint hover:bg-hover hover:text-ink'
                        : 'text-muted hover:bg-hover hover:text-ink',
                    INK_FOCUS_CLASSES,
                  ]"
                  @click="selectConversation({ kind: 'thread', itemId: thread.itemId })"
                >
                  <span
                    v-if="shortThreadId(thread)"
                    class="shrink-0 font-mono text-tiny font-semibold text-faint"
                  >
                    {{ shortThreadId(thread) }}
                  </span>
                  <span class="min-w-0 flex-1 truncate">{{ thread.title }}</span>
                  <UiIcon
                    v-if="feed.screen.kind === 'thread' && feed.screen.itemId === thread.itemId"
                    :path="CHECK_ICON"
                    :size="12"
                    class="shrink-0 text-accent"
                  />
                </button>
              </template>

              <template v-if="roster.agents.length > 0">
                <div class="my-1 h-px shrink-0 bg-line" aria-hidden="true" />
                <p class="px-2 pt-0.5 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">
                  {{ t('team.sidebar.agents') }}
                </p>
                <button
                  v-for="agent in roster.agents"
                  :key="agent.id"
                  type="button"
                  role="menuitem"
                  :class="[
                    'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
                    feed.screen.kind === 'agent' && feed.screen.agent === agent.id
                      ? 'bg-surface-2 font-semibold text-ink'
                      : 'text-muted hover:bg-hover hover:text-ink',
                    INK_FOCUS_CLASSES,
                  ]"
                  @click="selectConversation({ kind: 'agent', agent: agent.id })"
                >
                  <span class="min-w-0 flex-1 truncate">@{{ agent.id }}</span>
                  <UiIcon
                    v-if="feed.screen.kind === 'agent' && feed.screen.agent === agent.id"
                    :path="CHECK_ICON"
                    :size="12"
                    class="shrink-0 text-accent"
                  />
                </button>
              </template>
            </div>
          </div>
        </template>
      </nav>

      <h1
        v-else-if="shellLayout.showPageTitle && pageLabel"
        class="truncate text-[clamp(0.875rem,1.2vw,1rem)] font-semibold tracking-tight text-ink"
      >
        {{ terminalsTabActive ? t('terminal.workspace.title') : pageLabel }}
      </h1>
    </div>

    <div class="flex shrink-0 items-center gap-1">
      <div
        v-if="isWorkModePage"
        role="group"
        :aria-label="t('app.topBar.switchPage')"
        data-testid="topbar-work-mode-switch"
        class="mr-1 inline-flex h-7 items-center rounded-sm border border-line bg-surface p-0.5"
      >
        <button
          type="button"
          :aria-pressed="navigation.page === 'conversas'"
          :class="[
            'cursor-pointer rounded-xs px-2 py-0.5 text-tiny font-medium transition-colors',
            INK_FOCUS_CLASSES,
            navigation.page === 'conversas' ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:text-ink',
          ]"
          @click="navigateTo('conversas')"
        >
          {{ t('app.topBar.feedMode') }}
        </button>
        <button
          type="button"
          :aria-pressed="navigation.page === 'live-canvas'"
          :class="[
            'cursor-pointer rounded-xs px-2 py-0.5 text-tiny font-medium transition-colors',
            INK_FOCUS_CLASSES,
            navigation.page === 'live-canvas' ? 'bg-surface-2 font-semibold text-ink' : 'text-muted hover:text-ink',
          ]"
          @click="navigateTo('live-canvas')"
        >
          {{ t('app.topBar.canvasMode') }}
        </button>
      </div>
      <template v-if="terminalsTabActive">
        <button
          type="button"
          data-terminal-launcher
          :class="`inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm border border-ink bg-ink px-2 text-tiny font-medium text-bg transition-opacity hover:opacity-90 ${INK_FOCUS_CLASSES}`"
          @click="ptyTerminals.openPalette($event.currentTarget as HTMLElement)"
        >
          <UiIcon :path="PLUS_ICON" :size="12" />
          <span class="max-sm:hidden">{{ t('terminal.workspace.newTerminal') }}</span>
        </button>
        <button
          type="button"
          :class="[
            'h-7 cursor-pointer rounded-sm px-2 text-tiny font-medium transition-colors max-md:hidden',
            INK_FOCUS_CLASSES,
            ptyTerminals.layoutMode === 'auto' ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="ptyTerminals.setLayoutMode('auto')"
        >
          {{ t('terminal.workspace.layoutAuto') }}
        </button>
        <button
          type="button"
          :class="[
            'h-7 cursor-pointer rounded-sm px-2 text-tiny font-medium transition-colors max-md:hidden',
            INK_FOCUS_CLASSES,
            ptyTerminals.layoutMode === 'columns' ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="ptyTerminals.setLayoutMode('columns')"
        >
          {{ t('terminal.workspace.layoutColumns') }}
        </button>
        <button
          type="button"
          :class="`inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm px-2 text-tiny font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          :title="t('terminal.workspace.dock')"
          @click="ptyTerminals.toggleDock()"
        >
          <UiIcon :path="DOCK_ICON" :size="13" />
          <span class="max-sm:hidden">{{ t('terminal.workspace.dock') }}</span>
        </button>
        <button
          type="button"
          :class="`grid size-7 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
          :aria-label="t('terminal.workspace.minimize')"
          :title="t('terminal.workspace.minimize')"
          @click="ptyTerminals.closeWorkspace()"
        >
          <UiIcon :path="MINIMIZE_ICON" :size="13" />
        </button>
        <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
      </template>

      <button
        v-if="activeProject"
        type="button"
        data-testid="topbar-project-memory"
        :aria-label="t('app.topBar.memoryAndGraph')"
        :title="t('app.topBar.memoryAndGraph')"
        :aria-pressed="navigation.page === 'memoria'"
        :class="[
          'relative inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-sm px-2 text-tiny font-medium transition-colors',
          navigation.page === 'memoria' ? 'bg-surface-2 text-ink' : 'text-ink/80 hover:bg-hover hover:text-ink',
          INK_FOCUS_CLASSES,
        ]"
        @click="navigateTo(navigation.page === 'memoria' ? navigation.rememberedPage(activeProject.id) : 'memoria')"
      >
        <UiIcon :path="MEMORY_ICON" :size="16" />
        <span class="hidden md:inline">{{ t('nav.memoria') }}</span>
        <span
          v-if="learningStore.pendingCount > 0"
          class="inline-flex min-w-4 items-center justify-center rounded-full bg-accent-soft px-1 font-mono text-[10px] font-semibold text-accent"
        >
          {{ learningStore.pendingCount }}
        </span>
      </button>

      <button
        v-if="workspaceTree.available"
        type="button"
        data-testid="topbar-files-button"
        :aria-label="t('workspaceTree.toggleLabel')"
        :title="t('workspaceTree.toggleLabel')"
        :aria-pressed="shellLayout.showFilesEdgeTab && workspaceTree.visible"
        :class="[
          'relative inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm px-1.5 text-tiny font-medium transition-colors',
          shellLayout.showFilesEdgeTab && workspaceTree.visible ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
          INK_FOCUS_CLASSES,
        ]"
        @click="toggleFilesPanel()"
      >
        <UiIcon :path="FILES_ICON" :size="14" />
        <span
          v-if="workspaceTree.changedCount > 0"
          class="inline-flex min-w-4 items-center justify-center rounded-full bg-warn/20 px-1 font-mono text-[10px] font-semibold text-warn"
        >
          {{ workspaceTree.changedCount }}
        </span>
      </button>

      <div class="relative">
        <button
          ref="settingsTriggerRef"
          type="button"
          data-testid="topbar-view-settings"
          :aria-label="t('app.topBar.viewSettings')"
          :title="t('app.topBar.viewSettings')"
          :aria-expanded="openMenu === 'settings'"
          :class="[
            'grid size-7 cursor-pointer place-items-center rounded-sm transition-colors',
            openMenu === 'settings' ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink',
            INK_FOCUS_CLASSES,
          ]"
          @click="toggleMenu('settings')"
        >
          <UiIcon :path="VIEW_SETTINGS_ICON" :size="14" />
        </button>

        <div
          v-if="openMenu === 'settings'"
          role="dialog"
          :aria-label="t('app.topBar.viewSettingsTitle')"
          data-testid="topbar-view-settings-popover"
          class="absolute right-0 top-full z-50 mt-1.5 flex w-64 flex-col gap-1 rounded-md border border-line bg-surface p-2.5 shadow-paper"
        >
          <p class="px-1.5 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">
            {{ t('app.topBar.viewSettingsTitle') }}
          </p>
          <label
            class="mb-1 flex cursor-pointer items-center justify-between gap-2 rounded-sm border border-line bg-surface-2/60 px-1.5 py-1.5 text-small font-medium text-ink hover:bg-hover"
          >
            <span>{{ t('app.topBar.focusMode') }}</span>
            <input
              type="checkbox"
              data-testid="topbar-focus-mode-toggle"
              class="size-3.5 cursor-pointer accent-accent"
              :checked="shellLayout.isFocusMode"
              @change="shellLayout.toggleFocusMode()"
            />
          </label>
          <label
            v-for="item in viewToggleItems"
            :key="item.key"
            class="flex cursor-pointer items-center justify-between gap-2 rounded-sm px-1.5 py-1 text-small text-ink hover:bg-hover"
          >
            <span>{{ t(item.labelKey) }}</span>
            <input
              type="checkbox"
              class="size-3.5 cursor-pointer accent-accent"
              :checked="shellLayout[item.key]"
              @change="shellLayout.toggle(item.key)"
            />
          </label>
          <div class="mt-1 border-t border-line pt-1.5">
            <button
              type="button"
              :class="`w-full cursor-pointer rounded-sm px-1.5 py-1 text-left text-tiny font-medium text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
              @click="shellLayout.reset()"
            >
              {{ t('app.topBar.resetDefaults') }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </header>
</template>
