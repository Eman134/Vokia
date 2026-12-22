<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronLeft, ChevronRight, GitBranch } from 'lucide-vue-next'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { AppPage } from '../railNav'
import { useNavigation } from '../useNavigation'
import { useShellLayout } from '../useShellLayout'
import DiffTotals from './DiffTotals.vue'
import ProjectPicker from './ProjectPicker.vue'
import { useProjectPages } from './useProjectPages'

const DIFF_PAGE: AppPage = 'diff'
const TASKS_PAGE: AppPage = 'backlog'
const SLIM_BUTTON_CLASSES = `grid size-8.5 shrink-0 cursor-pointer place-items-center rounded-full transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const WIDE_ROW_CLASSES = `flex min-h-8 w-full min-w-0 cursor-pointer items-center gap-2 rounded-[14px] px-2.5 text-left text-caption transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const IDLE_CLASSES = 'text-muted hover:bg-hover hover:text-ink'
const ACTIVE_CLASSES = 'bg-surface-2 text-ink'
const PICKER_PANEL_CLASSES = 'top-0 right-full mr-3'

const { t } = useI18n()
const navigation = useNavigation()
const layout = useShellLayout()
const pages = useProjectPages()
const workspaceTree = useWorkspaceTree()

// Com Files aberto, a ilha expandida apertaria o conteúdo entre dois painéis.
const filesOpen = computed(() => workspaceTree.visible)
const slim = computed(() => !layout.islandExpanded || filesOpen.value)
const mainPages = computed(() => pages.pages.filter((item) => item.page !== DIFF_PAGE))
const diffPage = computed(() => pages.pages.find((item) => item.page === DIFF_PAGE))
</script>

<template>
  <Transition name="island" appear>
    <nav v-if="pages.available && layout.pagesPlacement === 'island'" class="relative z-20 shrink-0 pt-8" :aria-label="t('pages.aria')" data-testid="project-pages-island" :data-slim="slim">
      <div class="island-surface relative border border-r-0 border-line bg-surface" :class="slim ? 'flex flex-col items-center gap-0.5 px-1.25 py-1.75' : 'flex w-56.5 flex-col px-2 py-2.5'">
        <template v-if="slim">
          <ProjectPicker :trigger-class="`${SLIM_BUTTON_CLASSES} ${IDLE_CLASSES}`" :panel-class="PICKER_PANEL_CLASSES" />
          <span class="my-0.5 h-px w-5 bg-line" aria-hidden="true" />
          <button
            v-for="item in pages.pages"
            :key="item.page"
            type="button"
            :data-testid="`project-page-${item.page}`"
            :class="[SLIM_BUTTON_CLASSES, navigation.page === item.page ? ACTIVE_CLASSES : IDLE_CLASSES]"
            :aria-pressed="navigation.page === item.page"
            :aria-label="item.label"
            :title="item.label"
            @click="pages.open(item.page)"
          >
            <UiIcon :icon="item.icon" :size="16" />
          </button>
          <button v-if="!filesOpen" type="button" data-testid="project-pages-expand" :class="[SLIM_BUTTON_CLASSES, IDLE_CLASSES]" :aria-label="t('pages.expand')" :title="t('pages.expand')" @click="layout.patch({ islandExpanded: true })">
            <UiIcon :icon="ChevronLeft" :size="14" />
          </button>
        </template>
        <template v-else>
          <div class="flex items-center">
            <ProjectPicker v-slot="{ label }" class="flex-1" :trigger-class="`${WIDE_ROW_CLASSES} font-semibold text-ink hover:bg-hover`" :panel-class="PICKER_PANEL_CLASSES">
              <span class="min-w-0 flex-1 truncate">{{ label }}</span>
              <UiIcon :icon="ChevronDown" :size="12" class="shrink-0 text-muted" />
            </ProjectPicker>
            <button type="button" data-testid="project-pages-collapse" :class="[SLIM_BUTTON_CLASSES, IDLE_CLASSES]" :aria-label="t('pages.collapse')" :title="t('pages.collapse')" @click="layout.patch({ islandExpanded: false })">
              <UiIcon :icon="ChevronRight" :size="14" />
            </button>
          </div>
          <button
            v-for="item in mainPages"
            :key="item.page"
            type="button"
            :data-testid="`project-page-${item.page}`"
            :class="[WIDE_ROW_CLASSES, navigation.page === item.page ? ACTIVE_CLASSES : 'text-ink hover:bg-hover']"
            :aria-pressed="navigation.page === item.page"
            @click="pages.open(item.page)"
          >
            <UiIcon :icon="item.icon" :size="15" class="shrink-0 text-muted" />
            <span class="min-w-0 flex-1 truncate">{{ item.label }}</span>
            <span v-if="item.page === TASKS_PAGE && pages.openTasks > 0" class="shrink-0 text-tiny tabular-nums text-muted">{{ pages.openTasks }}</span>
          </button>
          <template v-if="diffPage">
            <span class="mx-2 my-1 h-px bg-line" aria-hidden="true" />
            <div v-if="pages.git.branch" class="flex min-h-8 items-center gap-2 px-2.5 text-caption text-muted" :title="pages.git.branch">
              <UiIcon :icon="GitBranch" :size="15" class="shrink-0" />
              <span class="min-w-0 truncate">{{ pages.git.branch }}</span>
            </div>
            <button
              type="button"
              data-testid="project-page-diff"
              :class="[WIDE_ROW_CLASSES, navigation.page === DIFF_PAGE ? ACTIVE_CLASSES : 'text-ink hover:bg-hover']"
              :aria-pressed="navigation.page === DIFF_PAGE"
              @click="pages.open(DIFF_PAGE)"
            >
              <UiIcon :icon="diffPage.icon" :size="15" class="shrink-0 text-muted" />
              <span class="min-w-0 flex-1 truncate">{{ diffPage.label }}</span>
              <DiffTotals />
            </button>
          </template>
        </template>
      </div>
    </nav>
  </Transition>
</template>

<style scoped>
.island-surface {
  --island-corner: 22px;
  border-radius: 24px 0 0 24px;
}

/* Cantos invertidos: ligam a ilha à borda da janela como se ela brotasse dali. */
.island-surface::before,
.island-surface::after {
  content: '';
  position: absolute;
  right: 0;
  width: var(--island-corner);
  height: var(--island-corner);
  pointer-events: none;
}

.island-surface::before {
  bottom: 100%;
  background: radial-gradient(circle at 0 0, transparent 20.6px, var(--color-line) 21px, var(--color-line) 21.8px, var(--color-surface) 22.2px);
}

.island-surface::after {
  top: 100%;
  background: radial-gradient(circle at 0 100%, transparent 20.6px, var(--color-line) 21px, var(--color-line) 21.8px, var(--color-surface) 22.2px);
}

.island-enter-active,
.island-leave-active {
  transition:
    opacity 160ms ease-out,
    translate 160ms ease-out;
}

.island-enter-from,
.island-leave-to {
  opacity: 0;
  translate: 20px 0;
}

@media (prefers-reduced-motion: reduce) {
  .island-enter-active,
  .island-leave-active {
    transition: none;
  }
}
</style>
