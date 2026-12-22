<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import GlobalWorkRow from './GlobalWorkRow.vue'
import { useGlobalWork } from './useGlobalWork'

const { t } = useI18n()
const work = useGlobalWork()
const groups = computed(() => [
  { id: 'needs-you', title: t('sidebar.now.needsYou'), empty: t('sidebar.now.nothingWaiting'), items: work.needsYou, urgent: true },
  { id: 'running', title: t('sidebar.now.running'), empty: t('sidebar.now.nothingRunning'), items: work.running, urgent: false },
])
</script>

<template>
  <div class="min-h-0 flex-1 overflow-y-auto px-4 pt-10 pb-28" data-testid="work-home">
    <div class="mx-auto flex w-full max-w-2xl flex-col gap-8">
      <section v-for="group in groups" :key="group.id" :data-testid="`work-home-${group.id}`">
        <h2 class="mb-1.5 px-2 text-label font-semibold text-ink">{{ group.title }}</h2>
        <GlobalWorkRow v-for="item in group.items" :key="item.key" :item="item" :urgent="group.urgent" @open="work.open(item)" />
        <p v-if="group.items.length === 0" class="px-2 text-caption text-muted">{{ group.empty }}</p>
      </section>
    </div>
  </div>
</template>
