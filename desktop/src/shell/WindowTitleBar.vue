<script setup lang="ts">
import VokiaBrand from '../features/brand/VokiaBrand.vue'
import WindowControls from './topBar/WindowControls.vue'
</script>

<!-- A janela não tem moldura nativa: telas sem a barra do topo ainda precisam mover, minimizar e fechar. -->
<template>
  <header data-tauri-drag-region class="flex h-9 min-h-9 shrink-0 select-none items-center justify-between border-b border-line bg-paper pl-4" data-testid="window-title-bar">
    <VokiaBrand />
    <WindowControls />
  </header>
</template>
