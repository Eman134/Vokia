<script setup lang="ts">
import WindowControls from './topBar/WindowControls.vue'

const PRODUCT_NAME = 'Vokia'
</script>

<!-- A janela não tem moldura nativa: telas sem a barra do topo ainda precisam mover, minimizar e fechar. -->
<template>
  <header data-tauri-drag-region class="flex h-9 min-h-9 shrink-0 select-none items-center justify-between border-b border-line bg-paper pl-4" data-testid="window-title-bar">
    <span data-tauri-drag-region class="text-small font-medium tracking-tight text-muted">{{ PRODUCT_NAME }}</span>
    <WindowControls />
  </header>
</template>
