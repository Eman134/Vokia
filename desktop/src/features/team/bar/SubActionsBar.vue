<script setup lang="ts">
import { computed } from 'vue'
import PrototypeSubActions from '../../prototype/PrototypeSubActions.vue'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import { useFlow } from '../useFlow'
import { SUB_PILL_CLASSES } from './barClasses'

// Ações da tela aberta ficam numa pílula própria acima da ActionBar, para não disputar espaço com o campo de pedido.
// Ela entra no fluxo do invólucro da barra: balão, /btw e painel (ancorados em bottom-full) sobem junto quando ela aparece.

const prototypeEditor = usePrototypeEditor()
const flow = useFlow()
const visible = computed(() => prototypeEditor.active && !flow.active)
</script>

<template>
  <div v-if="visible" :class="SUB_PILL_CLASSES" data-testid="sub-actions-bar">
    <PrototypeSubActions />
  </div>
</template>
