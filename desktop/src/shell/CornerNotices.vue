<script setup lang="ts">
import ProviderProblemsCard from '../features/providers/ProviderProblemsCard.vue'
import ProviderUpdatePrompt from '../features/providers/ProviderUpdatePrompt.vue'
import { useBarPopups } from '../features/team/bar/useBarPopups'
import UpdatePrompt from '../features/updater/UpdatePrompt.vue'

defineProps<{ guiding: boolean }>()

// Atualização não é urgente: espera o que está aberto acima da barra, que em janela pequena ela cobriria.
const { popupOpen } = useBarPopups()

// Uma coluna só: avisos simultâneos se empilham em vez de se cobrir. Fica abaixo do cabeçalho da página e à
// esquerda da ilha (--bar-right e --island-cover vêm de App.vue), longe da barra de ação, e sob os modais.
const COLUMN_CLASSES =
  'pointer-events-none fixed top-22 right-[calc(var(--bar-right,0px)+var(--island-cover,0px)+--spacing(3))] z-40 flex max-h-[calc(100vh-7rem)] max-w-[calc(100vw-2rem)] flex-col items-end gap-3 overflow-y-auto p-1 *:pointer-events-auto *:shrink-0'
</script>

<template>
  <div :class="COLUMN_CLASSES" data-testid="corner-notices">
    <ProviderProblemsCard />
    <div v-show="!popupOpen" class="flex max-w-full flex-col items-end gap-3" data-testid="update-notices">
      <UpdatePrompt />
      <ProviderUpdatePrompt v-if="!guiding" />
    </div>
  </div>
</template>
