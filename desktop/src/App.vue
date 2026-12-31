<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, watchEffect } from 'vue'
import { useConnection } from './features/team/useConnection'
import ProjectPagesDock from './shell/pagesIsland/ProjectPagesDock.vue'
import ProjectPagesIsland from './shell/pagesIsland/ProjectPagesIsland.vue'
import { ISLAND_OVERLAP_REM } from './shell/pagesIsland/pagesClasses'
import ProjectPagesColumn from './shell/pagesIsland/ProjectPagesColumn.vue'
import { useProjectPages } from './shell/pagesIsland/useProjectPages'
import AppSidebar from './shell/sidebar/AppSidebar.vue'
import { useSidebarVisibility } from './shell/sidebar/useSidebarVisibility'
import AppTopBar from './shell/AppTopBar.vue'
import WindowTitleBar from './shell/WindowTitleBar.vue'
import { PAGE_LABELS } from './shell/railNav'
import { useNavigation } from './shell/useNavigation'
import { useShellLayout } from './shell/useShellLayout'
import { useAppPreferences } from './features/settings/useAppPreferences'
import { PAGE_VIEWS } from './shell/pages'
import ActionBar from './features/team/ActionBar.vue'
import VoiceCallHost from './features/team/bar/voiceCall/VoiceCallHost.vue'
import { useVoiceCallStore } from './features/team/bar/voiceCall/useVoiceCallStore'
import { useBarPlacement } from './features/team/bar/useBarPlacement'
import { useProviderProblems } from './features/providers/useProviderProblems'
import { useGlobalSearch } from './features/search/useGlobalSearch'
import { useQuickRun } from './features/quickRun/useQuickRun'
import RealTerminalWorkspace from './features/terminal/RealTerminalWorkspace.vue'
import { usePtyTerminals } from './features/terminal/usePtyTerminals'
import { useBacklog } from './features/backlog/useBacklog'
import { useUpdater } from './features/updater/useUpdater'
import { useProviders } from './features/providers/useProviders'
import { useUsage } from './features/usage/useUsage'
import { useEconomy } from './features/usage/useEconomy'
import { useLimitNotices } from './features/usage/useLimitNotices'
import { useMoments } from './features/balloon/useMoments'
import { useGuidedTour } from './features/onboarding/useGuidedTour'
import { useInterruptedRuns } from './features/panel/useInterruptedRuns'
import SplashScreen from './features/system/SplashScreen.vue'
import AppOverlays from './shell/AppOverlays.vue'
import { useTrayActions } from './shell/useTrayActions'
import { panelSpace } from './features/sidePanel/panelWidths'
import { usePrototypeEditor } from './features/prototype/usePrototypeEditor'
import SidePanel from './features/sidePanel/SidePanel.vue'
import { useSidePanel } from './features/sidePanel/useSidePanel'
import { useSplitResize } from './features/sidePanel/useSplitResize'
import { useElementWidth } from './ui/useElementSize'
import WorkspaceTreePanel from './features/workspaceTree/WorkspaceTreePanel.vue'
import { useWorkHub } from './features/workHub/useWorkHub'
import { useWorkspaceTree } from './features/workspaceTree/useWorkspaceTree'
import UiEmpty from './ui/UiEmpty.vue'
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
useTrayActions()

const connection = useConnection()
const providerProblems = useProviderProblems()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const projectPages = useProjectPages()
const appPreferences = useAppPreferences()
const sidebar = useSidebarVisibility()
const backlog = useBacklog()
const globalSearch = useGlobalSearch()
const quickRun = useQuickRun()
const ptyTerminals = usePtyTerminals()
const updater = useUpdater()
const providers = useProviders()
const usage = useUsage()
const economy = useEconomy()
const limitNotices = useLimitNotices()
const moments = useMoments()
const guidedTour = useGuidedTour()
const interruptedRuns = useInterruptedRuns()
const workspaceTree = useWorkspaceTree()
const sidePanel = useSidePanel()
const prototypeEditor = usePrototypeEditor()
const voiceCall = useVoiceCallStore()
useWorkHub()
const pageViews = computed(() => PAGE_VIEWS[navigation.page] ?? null)
// Conversas e a tela Work têm a própria barra embutida (evita duplicar com a barra flutuante do app).
const { overPrototype } = useBarPlacement()
const conversationHasOwnBar = computed(
  () => !overPrototype.value && (navigation.conversationOpen || navigation.page === 'work-hub'),
)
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
// Publicada na raiz: o workspace de terminais e a paleta renderizam fora do container do shell.
watchEffect(() => document.documentElement.style.setProperty('--rail-w', `${sidebar.reservedWidth}px`))

const rowRef = ref<HTMLElement | null>(null)
const editorAreaRef = ref<HTMLElement | null>(null)
const treeColumn = ref<HTMLElement | null>(null)
const islandColumn = ref<HTMLElement | null>(null)
const islandWidth = useElementWidth(islandColumn)
const panelColumn = ref<HTMLElement | null>(null)
const panelWidth = useElementWidth(panelColumn)
const rowWidth = useElementWidth(rowRef)
const treeWidth = useElementWidth(treeColumn)
const isEditorFull = computed(() => sidePanel.tabsShown && workspaceTree.editorLayout === 'full')
// Encostada num canvas de protótipo, a ilha flutua sobre ele em vez de reservar uma coluna vazia.
const islandFloats = computed(
  () => prototypeEditor.active && !terminalsVisible.value && prototypeEditor.inPanel === sidePanel.columnShown,
)
const islandSpace = computed(() => (islandFloats.value ? 0 : islandWidth.value))
// Os avisos do canto param antes da ilha, inclusive do que ela cobre quando expandida.
const islandCover = computed(() => {
  if (islandFloats.value) return `calc(${islandWidth.value}px + ${prototypeEditor.sidePanelRem}rem)`
  return projectPages.floating && shellLayout.islandExpanded ? `${ISLAND_OVERLAP_REM}rem` : '0px'
})
const space = computed(() => panelSpace(rowWidth.value - islandSpace.value, sidePanel.filesShown || projectPages.columnFixed ? treeWidth.value : 0, sidePanel.columnShown))
const pageHidden = computed(() => isEditorFull.value || space.value.hidePage)
// O editor em tela cheia cobre o workspace de terminais: a barra de ação volta a ficar disponível sobre ele.
const terminalsVisible = computed(() => ptyTerminals.workspaceOpen && !isEditorFull.value)
// Em tela cheia os terminais saem da aba do panel, que fica escondida por baixo.
const terminalTarget = computed(() => (ptyTerminals.workspaceOpen ? null : sidePanel.terminalHost))
const panelStyle = computed(() => (pageHidden.value ? { flex: '1 1 0%' } : { width: `${workspaceTree.editorWidthPct}%` }))
const { resizing, preview: resizePreview, start: startSplitResize } = useSplitResize(editorAreaRef)

// Os rodapés do panel e dos arquivos ficam sob a barra de ação: ela sobe e o degradê dela não os cobre.
const SIDE_FOOTER_CLEARANCE = '1.75rem'
watchEffect(() => {
  const width = panelWidth.value + islandSpace.value + treeWidth.value
  const root = document.documentElement.style
  root.setProperty('--side-w', `${width}px`)
  const barRight = islandSpace.value + (space.value.floatFiles ? 0 : treeWidth.value)
  root.setProperty('--bar-right', `${barRight}px`)
  root.setProperty('--bar-left', `calc(100vw - ${barRight + panelWidth.value}px)`)
  prototypeEditor.coveredRightPx = islandWidth.value - islandSpace.value
  root.setProperty('--island-cover', islandCover.value)
  root.setProperty('--bar-lift', panelWidth.value + treeWidth.value > 0 ? SIDE_FOOTER_CLEARANCE : '0px')
})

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
onMounted(() => void economy.load())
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
    <AppSidebar v-if="sidebar.visible" />
    <div class="flex min-h-0 min-w-0 flex-1 flex-col">
      <AppTopBar />
      <div ref="rowRef" class="relative flex min-h-0 min-w-0 flex-1">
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
            <RealTerminalWorkspace v-show="terminalTarget || (terminalsVisible && !pageHidden)" :in-panel="!!terminalTarget" />
          </Teleport>
          <div
            v-show="sidePanel.columnShown && !pageHidden"
            class="z-10 w-1.5 shrink-0 cursor-col-resize touch-none bg-line/60 transition-colors hover:bg-accent"
            :class="resizing ? 'bg-accent' : ''"
            aria-hidden="true"
            data-testid="panel-resize"
            @pointerdown="startSplitResize"
          />
          <!-- Escondido em vez de desmontado: rolagem, escopo do diff e edição continuam ao reabrir. -->
          <div
            ref="panelColumn"
            v-show="sidePanel.columnShown"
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
        <div
          ref="islandColumn"
          class="flex min-h-0 shrink-0 items-start"
          :class="islandFloats ? 'pointer-events-none absolute top-0 z-20' : ''"
          :style="islandFloats ? { right: `${prototypeEditor.sidePanelRem}rem` } : undefined"
        >
          <ProjectPagesIsland :over-canvas="islandFloats" />
        </div>
        <!-- Flutuando, os arquivos param antes da ilha: a navegação nunca fica coberta. -->
        <div
          ref="treeColumn"
          class="flex min-h-0 shrink-0"
          :class="space.floatFiles ? 'absolute inset-y-0 z-30 shadow-paper' : ''"
          :style="space.floatFiles ? { right: `${islandSpace}px` } : undefined"
        >
          <WorkspaceTreePanel>
            <template #footer><ProjectPagesDock /></template>
          </WorkspaceTreePanel>
          <ProjectPagesColumn />
        </div>
      </div>
    </div>
    <ActionBar v-if="shellLayout.showActionBar && navigation.page !== 'onboarding' && !terminalsVisible && !conversationHasOwnBar" @compose="backlog.startRequest()" />
    <VoiceCallHost v-if="voiceCall.target" :target="voiceCall.target" />
  </div>
  <div v-else class="flex h-dvh flex-col bg-bg">
    <WindowTitleBar />
    <SplashScreen />
  </div>
  <AppOverlays />
</template>
