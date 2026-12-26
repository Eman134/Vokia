<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ChevronsDown, ChevronsUp } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import { useShellLayout } from '../useShellLayout'
import { IDLE_CLASSES, SLIM_BUTTON_CLASSES } from './pagesClasses'
import ProjectPagesIcons from './ProjectPagesIcons.vue'
import ProjectPagesList from './ProjectPagesList.vue'
import ProjectPicker from './ProjectPicker.vue'
import { useProjectPages } from './useProjectPages'

const PICKER_PANEL_CLASSES = 'bottom-full left-0 mb-2'

const { t } = useI18n()
const layout = useShellLayout()
const pages = useProjectPages()
</script>

<template>
  <!-- `w-0 min-w-full`: o rodapé não dita a largura automática da coluna. -->
  <nav v-if="pages.docked || pages.columnFixed" class="w-0 min-w-full shrink-0 border-t-2 border-line bg-surface-2/40" :aria-label="t('pages.aria')" data-testid="project-pages-dock">
    <div v-if="pages.alwaysComplete || layout.dockExpanded" class="flex flex-col px-2 py-2">
      <ProjectPagesList :collapse-icon="pages.alwaysComplete ? undefined : ChevronsDown" :picker-panel-class="PICKER_PANEL_CLASSES" @collapse="layout.patch({ dockExpanded: false })" />
    </div>
    <!-- Botões menores: projeto, páginas e expandir cabem numa linha na largura mínima da coluna. -->
    <div v-else class="flex items-center justify-between px-1 py-1 [&>button]:size-7.5 [&>div>button]:size-7.5">
      <ProjectPicker pinged :trigger-class="`relative ${SLIM_BUTTON_CLASSES} ${IDLE_CLASSES}`" :panel-class="PICKER_PANEL_CLASSES" />
      <ProjectPagesIcons />
      <button type="button" data-testid="project-pages-expand" :class="[SLIM_BUTTON_CLASSES, IDLE_CLASSES]" :aria-label="t('pages.expand')" :title="t('pages.expand')" @click="layout.patch({ dockExpanded: true })">
        <UiIcon :icon="ChevronsUp" :size="14" />
      </button>
    </div>
  </nav>
</template>
