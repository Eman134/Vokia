<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, watchEffect } from 'vue'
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
import QuickRunDialog from './features/quickRun/QuickRunDialog.vue'
import { useQuickRun } from './features/quickRun/useQuickRun'
import RealTerminalWorkspace from './features/terminal/RealTerminalWorkspace.vue'
import TerminalModelPalette from './features/terminal/TerminalModelPalette.vue'
import { usePtyTerminals } from './features/terminal/usePtyTerminals'
import { useBacklog } from './features/backlog/useBacklog'
import UpdatePrompt from './features/updater/UpdatePrompt.vue'
import { useUpdater } from './features/updater/useUpdater'
import ProviderUpdatePrompt from './features/providers/ProviderUpdatePrompt.vue'
import { useProviders } from './features/providers/useProviders'
import { useUsage } from './features/usage/useUsage'
import { useLimitNotices } from './features/usage/useLimitNotices'
import { useMoments } from './features/balloon/useMoments'
import CelebrationOverlay from './features/balloon/CelebrationOverlay.vue'
import GuidedTourOverlay from './features/onboarding/GuidedTourOverlay.vue'
import { useGuidedTour } from './features/onboarding/useGuidedTour'
import { useInterruptedRuns } from './features/panel/useInterruptedRuns'
import SplashScreen from './features/system/SplashScreen.vue'
import CloseConfirmDialog from './shell/CloseConfirmDialog.vue'
import WorkspaceEditorPane from './features/workspaceTree/WorkspaceEditorPane.vue'
import WorkspaceTreeEdgeTab from './features/workspaceTree/WorkspaceTreeEdgeTab.vue'
import WorkspaceTreePanel from './features/workspaceTree/WorkspaceTreePanel.vue'
import PainelCompactBar from './features/workspaceTree/panel/PainelCompactBar.vue'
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
const quickRun = useQuickRun()
const ptyTerminals = usePtyTerminals()
const updater = useUpdater()
const providers = useProviders()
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

const editorAreaRef = ref<HTMLElement | null>(null)
const terminalsTabActive = computed(() => ptyTerminals.workspaceOpen && !ptyTerminals.docked)
const showEditorPane = computed(
  () =>
    workspaceTree.openFiles.length > 0 &&
    (workspaceTree.editorLayout === 'split' || workspaceTree.editorLayout === 'full'),
)
const isEditorFull = computed(() => showEditorPane.value && workspaceTree.editorLayout === 'full')

const AUTO_FULL_LEFT_MIN_PX = 240
const AUTO_FULL_EDITOR_PCT = 78
const UNEXPAND_DRAG_MIN_PX = 80

const isResizingEditor = ref(false)
const editorResizePreview = ref<{ mode: 'expand' } | { mode: 'collapse'; rightPx: number } | null>(null)

function startEditorSplitResize(event: PointerEvent): void {
  if (event.button !== 0) return
  const container = editorAreaRef.value
  const handle = event.currentTarget as HTMLElement | null
  const layout = workspaceTree.editorLayout
  if (!container || !handle || (layout !== 'split' && layout !== 'full')) return
  event.preventDefault()

  const rect = container.getBoundingClientRect()
  if (rect.width <= 0) return

  handle.setPointerCapture(event.pointerId)
  isResizingEditor.value = true
  editorResizePreview.value = null

  const startX = event.clientX
  const initialPct = workspaceTree.editorWidthPct
  let lastX = startX
  let finished = false

  function cleanup(): void {
    handle?.removeEventListener('pointermove', onMove)
    handle?.removeEventListener('pointerup', onUp)
    handle?.removeEventListener('pointercancel', onCancel)
    window.removeEventListener('blur', onCancel)
    if (handle?.hasPointerCapture(event.pointerId)) {
      try {
        handle.releasePointerCapture(event.pointerId)
      } catch {
        // Ignora se já foi liberado.
      }
    }
    isResizingEditor.value = false
    editorResizePreview.value = null
  }

  function finish(applyThreshold: boolean): void {
    if (finished) return
    finished = true
    cleanup()
    if (!applyThreshold) return

    const remainingPx = Math.max(0, lastX - rect.left)
    const pct = ((rect.right - lastX) / rect.width) * 100
    if (layout === 'split') {
      if (remainingPx < AUTO_FULL_LEFT_MIN_PX || pct >= AUTO_FULL_EDITOR_PCT) {
        workspaceTree.setEditorWidthPct(initialPct)
        workspaceTree.setEditorLayout('full')
      }
    } else if (layout === 'full') {
      if (lastX - startX >= UNEXPAND_DRAG_MIN_PX && remainingPx >= UNEXPAND_DRAG_MIN_PX) {
        workspaceTree.setEditorLayout('split')
        workspaceTree.setEditorWidthPct(pct)
      }
    }
  }

  function onMove(moveEvent: PointerEvent): void {
    if ((moveEvent.buttons & 1) === 0) {
      finish(true)
      return
    }
    lastX = moveEvent.clientX
    const remainingPx = Math.max(0, lastX - rect.left)
    const pct = ((rect.right - lastX) / rect.width) * 100

    if (layout === 'split') {
      workspaceTree.setEditorWidthPct(pct)
      if (remainingPx < AUTO_FULL_LEFT_MIN_PX || pct >= AUTO_FULL_EDITOR_PCT) {
        editorResizePreview.value = { mode: 'expand' }
      } else {
        editorResizePreview.value = null
      }
    } else if (layout === 'full') {
      if (lastX - startX >= UNEXPAND_DRAG_MIN_PX && remainingPx >= UNEXPAND_DRAG_MIN_PX) {
        const rightPx = Math.max(120, rect.right - lastX)
        editorResizePreview.value = { mode: 'collapse', rightPx }
      } else {
        editorResizePreview.value = null
      }
    }
  }

  function onUp(): void {
    finish(true)
  }

  function onCancel(): void {
    finish(false)
  }

  handle.addEventListener('pointermove', onMove)
  handle.addEventListener('pointerup', onUp)
  handle.addEventListener('pointercancel', onCancel)
  window.addEventListener('blur', onCancel)
}

function onGlobalKeydown(event: KeyboardEvent): void {
  if (event.altKey || !(event.ctrlKey || event.metaKey)) return
  if (!connection.ready || connection.startupError || navigation.page === 'onboarding') {
    return
  }
  if (event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (event.shiftKey) {
      quickRun.toggle()
    } else {
      globalSearch.toggle()
    }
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
onMounted(() => void providers.startStartupSync())
onMounted(updater.startAutoCheck)
onMounted(usage.start)
onMounted(limitNotices.start)
onMounted(moments.start)
onMounted(guidedTour.start)
onMounted(interruptedRuns.start)
onMounted(() => void ptyTerminals.start())
onMounted(() => window.addEventListener('keydown', onGlobalKeydown))
onUnmounted(connection.stop)
onUnmounted(updater.stopAutoCheck)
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
        <div ref="editorAreaRef" class="relative flex min-h-0 min-w-0 flex-1">
          <div v-show="!isEditorFull && !terminalsTabActive" class="flex min-h-0 min-w-0 flex-1">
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
          <RealTerminalWorkspace :hidden-by-editor="isEditorFull" />
          <template v-if="showEditorPane">
            <div
              v-if="workspaceTree.editorLayout === 'split' || workspaceTree.editorLayout === 'full'"
              class="z-10 w-1.5 shrink-0 cursor-col-resize touch-none bg-line/60 transition-colors hover:bg-accent"
              :class="isResizingEditor ? 'bg-accent' : ''"
              aria-hidden="true"
              @pointerdown="startEditorSplitResize"
            />
            <div
              class="flex min-h-0 min-w-0 flex-col"
              :class="isResizingEditor ? 'pointer-events-none select-none' : ''"
              :style="
                workspaceTree.editorLayout === 'split'
                  ? { width: `${workspaceTree.editorWidthPct}%` }
                  : { flex: '1 1 0%' }
              "
            >
              <WorkspaceEditorPane />
            </div>
          </template>
          <div
            v-if="editorResizePreview?.mode === 'expand'"
            class="pointer-events-none absolute inset-0 z-30 border-2 border-dashed border-accent/70 bg-accent/15 transition-opacity"
            aria-hidden="true"
          />
          <div
            v-else-if="editorResizePreview?.mode === 'collapse'"
            class="pointer-events-none absolute inset-y-0 right-0 z-30 border-l-2 border-dashed border-accent/70 bg-accent/15 transition-opacity"
            :style="{ width: `${editorResizePreview.rightPx}px` }"
            aria-hidden="true"
          />
        </div>
      </div>
      <WorkspaceTreePanel v-if="shellLayout.showFilesEdgeTab && workspaceTree.pinned && !workspaceTree.compact" />
      <PainelCompactBar v-if="shellLayout.showFilesEdgeTab && workspaceTree.compact" />
    </div>
    <WorkspaceTreePanel v-if="shellLayout.showFilesEdgeTab && !workspaceTree.pinned && !workspaceTree.compact" />
    <WorkspaceTreeEdgeTab v-if="shellLayout.showFilesEdgeTab" />
    <ActionBar v-if="shellLayout.showActionBar && !terminalsTabActive" @compose="backlog.startRequest()" />
  </div>
  <SplashScreen v-else />
  <NewRequestDialog />
  <TaskItemModal />
  <PlanDialog />
  <ProviderSetupDialog />
  <GlobalSearchDialog />
  <QuickRunDialog />
  <TerminalModelPalette />
  <ProviderProblemsCard />
  <ProviderUpdatePrompt />
  <UpdatePrompt />
  <CelebrationOverlay />
  <GuidedTourOverlay />
  <CloseConfirmDialog />
</template>
