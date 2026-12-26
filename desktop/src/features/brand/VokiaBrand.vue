<script setup lang="ts">
import VokiaLogo from './VokiaLogo.vue'

const PRODUCT_NAME = 'Vokia'
const LOGO_SIZE = 16
</script>

<!-- Sem eventos de ponteiro: o arrasto da janela vale para a barra que a contém. -->
<template>
  <span class="pointer-events-none inline-flex shrink-0 items-center gap-2 text-ink" data-testid="vokia-brand">
    <VokiaLogo variant="cheio" :size="LOGO_SIZE" />
    <span class="text-small font-semibold tracking-tight">{{ PRODUCT_NAME }}</span>
  </span>
</template>
