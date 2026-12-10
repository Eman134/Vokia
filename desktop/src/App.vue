<script setup lang="ts">
import { computed, onMounted, onUnmounted, watch, watchEffect } from 'vue'
import { useConnection } from './features/team/useConnection'
import AppRail from './shell/AppRail.vue'
import AppTopBar from './shell/AppTopBar.vue'
import { PAGE_LABELS, RAIL_COLLAPSED_WIDTH, RAIL_EXPANDED_WIDTH } from './shell/railNav'
import { useNavigation } from './shell/useNavigation'
import { useShellLayout } from './shell/useShellLayout'
import { useAppPreferences } from './features/settings/useAppPreferences'
import { useRail } from './shell/useRail'
import { PAGE_VIEWS } from './shell/pages'
import ActionBar from './features/team/ActionBar.vue'
import ProviderProblemsCard from './features/providers/ProviderProblemsCard.vue'
import { useProviderProblems } from './features/providers/useProviderProblems'
import NewRequestDialog from './features/backlog/NewRequestDialog.vue'
import TaskItemModal from './features/backlog/TaskItemModal.vue'
import PlanDialog from './features/backlog/PlanDialog.vue'
import ProviderSetupDialog from './features/providers/ProviderSetupDialog.vue'
import GlobalSearchDialog from './features/search/GlobalSearchDialog.vue'
import { useGlobalSearch } from './features/search/useGlobalSearch'
import RealTerminalWorkspace from './features/terminal/RealTerminalWorkspace.vue'
import TerminalModelPalette from './features/terminal/TerminalModelPalette.vue'
import { usePtyTerminals } from './features/terminal/usePtyTerminals'
import { useBacklog } from './features/backlog/useBacklog'
import UpdatePrompt from './features/updater/UpdatePrompt.vue'
import { useUpdater } from './features/updater/useUpdater'
import { useUsage } from './features/usage/useUsage'
import { useLimitNotices } from './features/usage/useLimitNotices'
import { useMoments } from './features/balloon/useMoments'
import CelebrationOverlay from './features/balloon/CelebrationOverlay.vue'
import GuidedTourOverlay from './features/onboarding/GuidedTourOverlay.vue'
import { useGuidedTour } from './features/onboarding/useGuidedTour'
import { useInterruptedRuns } from './features/panel/useInterruptedRuns'
import SplashScreen from './features/system/SplashScreen.vue'
import CloseConfirmDialog from './shell/CloseConfirmDialog.vue'
import WorkspaceFileModal from './features/workspaceTree/WorkspaceFileModal.vue'
import WorkspaceTreeEdgeTab from './features/workspaceTree/WorkspaceTreeEdgeTab.vue'
import WorkspaceTreePanel from './features/workspaceTree/WorkspaceTreePanel.vue'
import { useWorkspaceTree } from './features/workspaceTree/useWorkspaceTree'
import UiEmpty from './ui/UiEmpty.vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()

const connection = useConnection()
const providerProblems = useProviderProblems()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const appPreferences = useAppPreferences()
const rail = useRail()
const backlog = useBacklog()
const globalSearch = useGlobalSearch()
const ptyTerminals = usePtyTerminals()
const updater = useUpdater()
const usage = useUsage()
const limitNotices = useLimitNotices()
const moments = useMoments()
const guidedTour = useGuidedTour()
const interruptedRuns = useInterruptedRuns()
const workspaceTree = useWorkspaceTree()
const pageViews = computed(() => PAGE_VIEWS[navigation.page] ?? null)
const showTopBar = computed(() => navigation.page !== 'onboarding')
const showRail = computed(() => navigation.page !== 'onboarding' && shellLayout.showRail)
const workspaceReady = computed(
  () => connection.ready && !connection.startupError && navigation.page !== 'onboarding',
)
watch(
  workspaceReady,
  (ready) => {
    void ptyTerminals.setAppReady(ready)
  },
  { immediate: true },
)
const railWidth = computed(() => {
  if (!showRail.value) return 0
  return rail.expanded ? RAIL_EXPANDED_WIDTH : RAIL_COLLAPSED_WIDTH
})
// Publicada na raiz: o workspace de terminais e a paleta renderizam fora do container do shell.
watchEffect(() => document.documentElement.style.setProperty('--rail-w', `${railWidth.value}px`))

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.altKey || !(event.ctrlKey || event.metaKey)) return
  if (!connection.ready || connection.startupError || navigation.page === 'onboarding') {
    return
  }
  if (event.key.toLowerCase() === 'k') {
    event.preventDefault()
    globalSearch.toggle()
    return
  }
  if (event.key === '`') {
    event.preventDefault()
    ptyTerminals.toggleWorkspace()
  }
}

onMounted(connection.start)
onMounted(() => void appPreferences.load())
onMounted(providerProblems.refresh)
onMounted(updater.check)
onMounted(usage.start)
onMounted(limitNotices.start)
onMounted(moments.start)
onMounted(guidedTour.start)
onMounted(interruptedRuns.start)
onMounted(() => void ptyTerminals.start())
onMounted(() => window.addEventListener('keydown', onGlobalKeydown))
onUnmounted(connection.stop)
onUnmounted(ptyTerminals.stop)
onUnmounted(usage.stop)
onUnmounted(limitNotices.stop)
onUnmounted(moments.stop)
onUnmounted(() => window.removeEventListener('keydown', onGlobalKeydown))
</script>

<template>
  <main
    v-if="connection.startupError"
    class="flex h-dvh items-center justify-center bg-bg p-8 text-center text-body text-danger"
  >
    {{ connection.startupError }}
  </main>
  <div v-else-if="connection.ready" class="flex h-dvh bg-bg text-ink">
    <AppRail v-if="showRail" />
    <div
      class="flex min-h-0 min-w-0 flex-1"
      :style="ptyTerminals.docked ? { paddingBottom: ptyTerminals.dockHeight } : undefined"
    >
      <div class="flex min-h-0 min-w-0 flex-1 flex-col">
        <AppTopBar v-if="showTopBar" />
        <div class="flex min-h-0 min-w-0 flex-1">
          <template v-if="pageViews">
            <component :is="view" v-for="(view, index) in pageViews" :key="index" />
          </template>
          <UiEmpty
            v-else
            class="flex-1 justify-center"
            :title="PAGE_LABELS[navigation.page]"
            :text="t('app.unbuiltPage')"
          />
        </div>
      </div>
      <WorkspaceTreePanel v-if="workspaceTree.pinned" />
    </div>
    <WorkspaceTreePanel v-if="!workspaceTree.pinned" />
    <WorkspaceTreeEdgeTab v-if="shellLayout.showFilesEdgeTab" />
    <ActionBar v-if="shellLayout.showActionBar" @compose="backlog.startRequest()" />
  </div>
  <SplashScreen v-else />
  <NewRequestDialog />
  <TaskItemModal />
  <PlanDialog />
  <ProviderSetupDialog />
  <GlobalSearchDialog />
  <TerminalModelPalette />
  <RealTerminalWorkspace />
  <ProviderProblemsCard />
  <UpdatePrompt />
  <CelebrationOverlay />
  <GuidedTourOverlay />
  <WorkspaceFileModal />
  <CloseConfirmDialog />
</template>
