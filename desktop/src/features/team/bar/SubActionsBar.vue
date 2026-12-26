<script setup lang="ts">
import { computed } from 'vue'
import ProjectPagesBar from '../../../shell/pagesIsland/ProjectPagesBar.vue'
import { useProjectPages } from '../../../shell/pagesIsland/useProjectPages'
import { useShellLayout } from '../../../shell/useShellLayout'
import PrototypeSubActions from '../../prototype/PrototypeSubActions.vue'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import { useFlow } from '../useFlow'
import { SUB_PILL_CLASSES } from './barClasses'

// Ações da tela aberta ficam numa pílula própria acima da ActionBar, para não disputar espaço com o campo de pedido.
// Ela entra no fluxo do invólucro da barra: balão, /btw e painel (ancorados em bottom-full) sobem junto quando ela aparece.

const prototypeEditor = usePrototypeEditor()
const flow = useFlow()
const layout = useShellLayout()
const pages = useProjectPages()
const showPrototype = computed(() => prototypeEditor.active && !flow.active)
const showPages = computed(() => layout.pagesPlacement === 'subbar' && pages.available && !flow.active)
</script>

<template>
  <div v-if="showPrototype || showPages" :class="SUB_PILL_CLASSES" data-testid="sub-actions-bar">
    <PrototypeSubActions v-if="showPrototype" />
    <span v-if="showPrototype && showPages" class="mx-0.5 h-5 w-px shrink-0 bg-line" aria-hidden="true" />
    <ProjectPagesBar v-if="showPages" :compact="showPrototype" />
  </div>
</template>
