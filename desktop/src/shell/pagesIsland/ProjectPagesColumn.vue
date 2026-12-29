<script setup lang="ts">
import PanelLauncher from '../../features/sidePanel/PanelLauncher.vue'
import ProjectPagesDock from './ProjectPagesDock.vue'
import { useProjectPages } from './useProjectPages'

const pages = useProjectPages()
</script>

<template>
  <!-- Com Files aberto, a coluna dele toma este lugar e leva as páginas no rodapé. -->
  <aside v-if="pages.columnFixed" class="flex h-full min-h-0 w-64 shrink-0 flex-col border-l border-line bg-surface" data-testid="project-pages-column">
    <PanelLauncher fixed />
    <ProjectPagesDock class="mt-auto" />
  </aside>
</template>
