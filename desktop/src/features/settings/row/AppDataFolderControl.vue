<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { appDataDir } from '@tauri-apps/api/path'

const folder = ref('')

onMounted(async () => {
  folder.value = await appDataDir().catch((error) => {
    console.warn('[settings] falha ao ler a pasta de dados:', error)
    return ''
  })
})
</script>

<template>
  <span class="font-mono text-caption break-all text-muted select-text" data-testid="settings-app-data-folder">{{ folder }}</span>
</template>
