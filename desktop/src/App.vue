<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, watchEffect } from 'vue'
import { useConnection } from './features/team/useConnection'
import AppRail from './shell/AppRail.vue'
import AppTopBar from './shell/AppTopBar.vue'
import WindowTitleBar from './shell/WindowTitleBar.vue'
import { PAGE_LABELS, RAIL_COLLAPSED_WIDTH, RAIL_EXPANDED_WIDTH } from './shell/railNav'
import { useNavigation } from './shell/useNavigation'
import { useShellLayout } from './shell/useShellLayout'
import { useAppPreferences } from './features/settings/useAppPreferences'
import { useRail } from './shell/useRail'
import { PAGE_VIEWS } from './shell/pages'
import ActionBar from './features/team/ActionBar.vue'
import { useProviderProblems } from './features/providers/useProviderProblems'
import { useGlobalSearch } from './features/search/useGlobalSearch'
import { useQuickRun } from './features/quickRun/useQuickRun'
import RealTerminalWorkspace from './features/terminal/RealTerminalWorkspace.vue'
import { usePtyTerminals } from './features/terminal/usePtyTerminals'
import { useBacklog } from './features/backlog/useBacklog'
import { useUpdater } from './features/updater/useUpdater'
import { useProviders } from './features/providers/useProviders'
import { useUsage } from './features/usage/useUsage'
import { useLimitNotices } from './features/usage/useLimitNotices'
import { useMoments } from './features/balloon/useMoments'
import { useGuidedTour } from './features/onboarding/useGuidedTour'
import { useInterruptedRuns } from './features/panel/useInterruptedRuns'
import SplashScreen from './features/system/SplashScreen.vue'
import AppOverlays from './shell/AppOverlays.vue'
import { useTrayActions } from './shell/useTrayActions'
import { panelSpace } from './features/sidePanel/panelWidths'
import SidePanel from './features/sidePanel/SidePanel.vue'
import { useSidePanel } from './features/sidePanel/useSidePanel'
import { useSplitResize } from './features/sidePanel/useSplitResize'
import { useElementWidth } from './ui/useElementWidth'
import WorkspaceTreePanel from './features/workspaceTree/WorkspaceTreePanel.vue'
import { useWorkspaceTree } from './features/workspaceTree/useWorkspaceTree'
import UiEmpty from './ui/UiEmpty.vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
useTrayActions()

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
const sidePanel = useSidePanel()
const pageViews = computed(() => PAGE_VIEWS[navigation.page] ?? null)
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

const rowRef = ref<HTMLElement | null>(null)
const editorAreaRef = ref<HTMLElement | null>(null)
const treeColumn = ref<HTMLElement | null>(null)
const rowWidth = useElementWidth(rowRef)
const treeWidth = useElementWidth(treeColumn)
const isEditorFull = computed(() => sidePanel.tabsShown && workspaceTree.editorLayout === 'full')
const space = computed(() => panelSpace(rowWidth.value, sidePanel.filesShown ? treeWidth.value : 0, sidePanel.columnShown))
const pageHidden = computed(() => isEditorFull.value || space.value.hidePage)
// O editor em tela cheia cobre o workspace de terminais: a barra de ação volta a ficar disponível sobre ele.
const terminalsVisible = computed(() => ptyTerminals.workspaceOpen && !isEditorFull.value)
// Em tela cheia os terminais saem da aba do panel, que fica escondida por baixo.
const terminalTarget = computed(() => (ptyTerminals.workspaceOpen ? null : sidePanel.terminalHost))
const panelStyle = computed(() => (pageHidden.value ? { flex: '1 1 0%' } : { width: `${workspaceTree.editorWidthPct}%` }))
const { resizing, preview: resizePreview, start: startSplitResize } = useSplitResize(editorAreaRef)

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
  if (event.shiftKey && event.key.toLowerCase() === 'b') {
    event.preventDefault()
    sidePanel.toggle()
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
  <div v-if="connection.startupError" class="flex h-dvh flex-col bg-bg">
    <WindowTitleBar />
    <main class="flex min-h-0 flex-1 items-center justify-center p-8 text-center text-body text-danger">
      {{ connection.startupError }}
    </main>
  </div>
  <div v-else-if="connection.ready" class="flex h-dvh bg-bg text-ink">
    <AppRail v-if="showRail" />
    <div class="flex min-h-0 min-w-0 flex-1 flex-col">
      <AppTopBar />
      <!-- A faixa reservada à direita é do menu flutuante da navegação, que nunca cobre o conteúdo. -->
      <div ref="rowRef" class="relative flex min-h-0 min-w-0 flex-1 pr-[var(--edge-dock-w,0px)]">
        <div ref="editorAreaRef" class="relative flex min-h-0 min-w-0 flex-1">
          <div v-show="!pageHidden && !terminalsVisible" class="@container/page flex min-h-0 min-w-0 flex-1">
            <Transition
              mode="out-in"
              enter-active-class="transition-opacity duration-150 ease-out motion-reduce:transition-none"
              enter-from-class="opacity-0"
              enter-to-class="opacity-100"
              leave-active-class="transition-opacity duration-100 ease-in motion-reduce:transition-none"
              leave-from-class="opacity-100"
              leave-to-class="opacity-0"
            >
              <div v-if="pageViews" :key="navigation.page" class="flex min-h-0 min-w-0 flex-1">
                <component :is="view" v-for="(view, index) in pageViews" :key="index" />
              </div>
              <UiEmpty
                v-else
                :key="`empty-${navigation.page}`"
                class="flex-1 justify-center"
                :title="PAGE_LABELS[navigation.page]"
                :text="t('app.unbuiltPage')"
              />
            </Transition>
          </div>
          <!-- Uma única instância, levada até a aba do panel: os terminais não são recriados nem perdem histórico. -->
          <Teleport :to="terminalTarget ?? 'body'" :disabled="!terminalTarget">
            <RealTerminalWorkspace v-show="terminalTarget || terminalsVisible" :in-panel="!!terminalTarget" />
          </Teleport>
          <div
            v-show="sidePanel.columnShown && !pageHidden && !terminalsVisible"
            class="z-10 w-1.5 shrink-0 cursor-col-resize touch-none bg-line/60 transition-colors hover:bg-accent"
            :class="resizing ? 'bg-accent' : ''"
            aria-hidden="true"
            data-testid="panel-resize"
            @pointerdown="startSplitResize"
          />
          <!-- Escondido em vez de desmontado: rolagem, escopo do diff e edição continuam ao reabrir. -->
          <div
            v-show="sidePanel.columnShown && !terminalsVisible"
            class="flex min-h-0 min-w-0 flex-col"
            :class="[resizing ? 'pointer-events-none select-none' : '', pageHidden ? '' : 'min-w-[360px]!']"
            :style="panelStyle"
          >
            <SidePanel />
          </div>
          <div
            v-if="resizePreview?.mode === 'expand'"
            class="pointer-events-none absolute inset-0 z-30 border-2 border-dashed border-accent/70 bg-accent/15"
            aria-hidden="true"
          />
          <div
            v-else-if="resizePreview?.mode === 'collapse'"
            class="pointer-events-none absolute inset-y-0 right-0 z-30 border-l-2 border-dashed border-accent/70 bg-accent/15"
            :style="{ width: `${resizePreview.rightPx}px` }"
            aria-hidden="true"
          />
        </div>
        <div ref="treeColumn" class="flex min-h-0 shrink-0" :class="space.floatFiles ? 'absolute inset-y-0 right-[var(--edge-dock-w,0px)] z-30 shadow-paper' : ''">
          <WorkspaceTreePanel v-show="!terminalsVisible" />
        </div>
      </div>
    </div>
    <ActionBar v-if="shellLayout.showActionBar && !terminalsVisible && navigation.page !== 'work-hub' && navigation.page !== 'conversas'" @compose="backlog.startRequest()" />
  </div>
  <div v-else class="flex h-dvh flex-col bg-bg">
    <WindowTitleBar />
    <SplashScreen />
  </div>
  <AppOverlays />
</template>
