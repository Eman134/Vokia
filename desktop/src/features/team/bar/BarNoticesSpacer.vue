<script setup lang="ts">
import { watch } from 'vue'
import { barNoticesHeight } from './barNoticesHeight'

const emit = defineEmits<{ resize: [] }>()

// Sem este espaço, o que está no fim da conversa (como o botão de um cartão de decisão) fica preso embaixo do aviso.
watch(barNoticesHeight, () => emit('resize'), { flush: 'post' })
</script>

<template>
  <div v-if="barNoticesHeight > 0" class="mb-3 shrink-0" :style="{ height: `${barNoticesHeight}px` }" aria-hidden="true" data-testid="bar-notices-spacer" />
</template>
