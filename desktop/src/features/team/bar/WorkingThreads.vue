<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useGlobalWork } from '../../workHub/now/useGlobalWork'

const ROTATION_MS = 3000

const { t } = useI18n()
const work = useGlobalWork()
const titles = computed(() => work.activePlaces.titles)
const turn = ref(0)
const current = computed(() => turn.value % Math.max(1, titles.value.length))
let timer: ReturnType<typeof setInterval> | undefined

watch(
  () => titles.value.length > 1,
  (rotates) => {
    clearInterval(timer)
    if (rotates) timer = setInterval(() => turn.value++, ROTATION_MS)
  },
  { immediate: true },
)
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <span class="flex min-w-0 items-center gap-1 text-label font-medium" data-testid="working-threads">
    <span class="shrink-0 text-muted">{{ work.activePlaces.waiting ? t('team.statusRing.waitingOn') : t('team.statusRing.workingOn') }}</span>
    <!-- Títulos empilhados na mesma célula: a largura é a do maior e a barra não pula a cada troca. -->
    <span class="grid min-w-0 grid-cols-[minmax(0,1fr)]">
      <span
        v-for="(title, index) in titles"
        :key="title"
        class="col-start-1 row-start-1 max-w-56 truncate text-ink transition-opacity duration-300 motion-reduce:transition-none"
        :class="index === current ? 'opacity-100' : 'opacity-0'"
        :aria-hidden="index !== current"
      >{{ title }}</span>
    </span>
  </span>
</template>
