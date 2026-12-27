<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderPlus, Inbox, Search } from 'lucide-vue-next'
import VokiaBrand from '../../features/brand/VokiaBrand.vue'
import { useDecisions } from '../../features/decisions/useDecisions'
import { useGlobalSearch } from '../../features/search/useGlobalSearch'
import { useFeed } from '../../features/team/useFeed'
import { useLogs } from '../../features/team/useLogs'
import { useSidebarScope } from '../../features/workHub/sidebar/useSidebarScope'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { PAGE_LABELS, SIDEBAR_WIDTH } from '../railNav'
import { useNavigation } from '../useNavigation'
import NewThreadMenu from './NewThreadMenu.vue'
import ProjectSwitcher from './ProjectSwitcher.vue'
import SidebarChannels from './SidebarChannels.vue'
import { ICON_BUTTON_CLASSES, ICON_BUTTON_ON_CLASSES, NEEDS_YOU_DOT_CLASSES } from './sidebarClasses'
import SidebarFooter from './SidebarFooter.vue'
import SidebarThreads from './SidebarThreads.vue'
import SidebarViewBar from './SidebarViewBar.vue'
import { useSidebarVisibility } from './useSidebarVisibility'

const SEARCH_SHORTCUT = /mac/i.test(navigator.platform) ? '⌘K' : 'Ctrl+K'
const ICON_SIZE = 14

const { t } = useI18n()
const navigation = useNavigation()
const visibility = useSidebarVisibility()
const scope = useSidebarScope()
const search = useGlobalSearch()
const decisions = useDecisions()
const logs = useLogs()
const feed = useFeed()
const failure = ref<string | null>(null)
const aside = ref<HTMLElement>()

const inboxCount = computed(() => decisions.cards.length + logs.unreadCount)
const inboxLabel = computed(() => (inboxCount.value > 0 ? `${PAGE_LABELS.inbox}: ${inboxCount.value}` : PAGE_LABELS.inbox))

function onKeydown(event: KeyboardEvent): void {
  if (visibility.narrow && event.key === 'Escape') visibility.closeDrawer()
}

// Na gaveta, escolher um destino já é o fim da visita à sidebar.
watch([() => navigation.page, () => navigation.workView, () => navigation.settingsOpen, () => feed.screen], () => visibility.closeDrawer())

onMounted(() => {
  if (visibility.narrow) aside.value?.focus()
  window.addEventListener('keydown', onKeydown)
})
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <div v-if="visibility.narrow" class="fixed inset-0 z-47 bg-overlay" data-testid="sidebar-backdrop" @click="visibility.closeDrawer" />
  <aside
    ref="aside"
    tabindex="-1"
    data-testid="app-sidebar"
    :aria-label="t('sidebar.aria')"
    :style="{ width: `${SIDEBAR_WIDTH}px` }"
    :class="['z-48 flex h-full shrink-0 flex-col border-r border-line bg-paper outline-none', visibility.narrow ? 'fixed inset-y-0 left-0 shadow-paper' : 'relative']"
  >
    <!-- Mesma altura da barra do topo: a marca ocupa o canto superior esquerdo da janela. -->
    <div data-tauri-drag-region class="flex h-9 shrink-0 items-center border-b border-line px-3.5" data-testid="sidebar-brand">
      <VokiaBrand />
    </div>
    <header class="relative flex h-11 shrink-0 items-center gap-0.5 pr-1.5 pl-2">
      <ProjectSwitcher />
      <UiTooltip :text="`${t('nav.search')} (${SEARCH_SHORTCUT})`">
        <button type="button" data-testid="rail-global-search" :class="ICON_BUTTON_CLASSES" :aria-label="t('nav.search')" @click="search.toggle()">
          <UiIcon :icon="Search" :size="ICON_SIZE" />
        </button>
      </UiTooltip>
      <UiTooltip :text="inboxLabel">
        <button
          type="button"
          data-testid="sidebar-inbox"
          :class="[ICON_BUTTON_CLASSES, navigation.page === 'inbox' && ICON_BUTTON_ON_CLASSES]"
          :aria-label="inboxLabel"
          :aria-current="navigation.page === 'inbox' ? 'page' : undefined"
          @click="navigation.goTo('inbox')"
        >
          <UiIcon :icon="Inbox" :size="ICON_SIZE" />
          <span v-if="inboxCount > 0" :class="[NEEDS_YOU_DOT_CLASSES, 'absolute top-1 right-1']" aria-hidden="true" />
        </button>
      </UiTooltip>
      <UiTooltip :text="PAGE_LABELS['novo-projeto']">
        <button
          type="button"
          data-testid="sidebar-new-project"
          :class="[ICON_BUTTON_CLASSES, navigation.page === 'novo-projeto' && ICON_BUTTON_ON_CLASSES]"
          :aria-label="PAGE_LABELS['novo-projeto']"
          @click="navigation.goTo('novo-projeto')"
        >
          <UiIcon :icon="FolderPlus" :size="ICON_SIZE" />
        </button>
      </UiTooltip>
    </header>
    <div class="relative z-10 shrink-0 px-2">
      <NewThreadMenu @error="failure = $event" />
      <SidebarViewBar />
      <UiNotice v-if="failure" :text="failure" @close="failure = null" />
    </div>
    <nav
      class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-2"
      :class="scope.showsChannels ? 'pb-3' : 'flex flex-col'"
      :aria-label="t('sidebar.conversationsAria')">
      <SidebarChannels v-if="scope.showsChannels && scope.project" :key="scope.project.id" :project-id="scope.project.id" />
      <SidebarThreads v-else />
    </nav>
    <SidebarFooter />
  </aside>
</template>
