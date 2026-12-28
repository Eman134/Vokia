<script setup lang="ts">
import VokiaLogo from './VokiaLogo.vue'
import type { LogoTone } from './brandLogo'

const PRODUCT_NAME = 'Vokia'
const LOGO_SIZE = 20
const BRAND_TONE: LogoTone = import.meta.env.DEV ? 'dev' : 'prod'
</script>

<!-- Sem eventos de ponteiro: o arrasto da janela vale para a barra que a contém. -->
<template>
  <span class="pointer-events-none inline-flex shrink-0 items-center gap-2 text-ink" data-testid="vokia-brand">
    <VokiaLogo variant="cor" :tone="BRAND_TONE" :size="LOGO_SIZE" />
    <span class="text-small font-semibold tracking-tight">{{ PRODUCT_NAME }}</span>
  </span>
</template>
