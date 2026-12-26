<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ChevronLeft, ChevronRight } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import { useShellLayout } from '../useShellLayout'
import { IDLE_CLASSES, ISLAND_COMPACT_CLASSES, ISLAND_EXPANDED_CLASSES, SLIM_BUTTON_CLASSES } from './pagesClasses'
import ProjectPagesIcons from './ProjectPagesIcons.vue'
import ProjectPagesList from './ProjectPagesList.vue'
import ProjectPicker from './ProjectPicker.vue'
import { useProjectPages } from './useProjectPages'

defineProps<{ overCanvas: boolean }>()

// Sobre o canvas ela desce para livrar as abas do panel e o botão Voltar.
const OVER_CANVAS_CLASSES = 'pointer-events-none pt-20'
const COLUMN_CLASSES = 'pt-8'
const PICKER_PANEL_CLASSES = 'top-0 right-full mr-3'

const { t } = useI18n()
const layout = useShellLayout()
const pages = useProjectPages()
</script>

<template>
  <Transition name="island" appear>
    <nav v-if="pages.floating" class="relative z-20 shrink-0" :class="overCanvas ? OVER_CANVAS_CLASSES : [COLUMN_CLASSES, ISLAND_COMPACT_CLASSES]" :aria-label="t('pages.aria')" data-testid="project-pages-island" :data-slim="!layout.islandExpanded">
      <div class="island-surface pointer-events-auto relative flex flex-col border border-r-0 border-line bg-surface" :class="layout.islandExpanded ? [ISLAND_EXPANDED_CLASSES, 'px-2 py-2.5', !overCanvas && 'float-right'] : 'items-center gap-0.5 px-1.25 py-1.75'">
        <ProjectPagesList v-if="layout.islandExpanded" :collapse-icon="ChevronRight" :picker-panel-class="PICKER_PANEL_CLASSES" @collapse="layout.patch({ islandExpanded: false })" />
        <template v-else>
          <ProjectPicker pinged :trigger-class="`relative ${SLIM_BUTTON_CLASSES} ${IDLE_CLASSES}`" :panel-class="PICKER_PANEL_CLASSES" />
          <span class="my-0.5 h-px w-5 bg-line" aria-hidden="true" />
          <ProjectPagesIcons />
          <button type="button" data-testid="project-pages-expand" :class="[SLIM_BUTTON_CLASSES, IDLE_CLASSES]" :aria-label="t('pages.expand')" :title="t('pages.expand')" @click="layout.patch({ islandExpanded: true })">
            <UiIcon :icon="ChevronLeft" :size="14" />
          </button>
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
