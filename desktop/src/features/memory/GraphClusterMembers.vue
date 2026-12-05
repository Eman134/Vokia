<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { GraphCompaction } from './learningApi'

const props = defineProps<{ compaction: GraphCompaction | undefined; nodeId: string }>()

const { t } = useI18n()
const members = computed(() => props.compaction?.groups.find((group) => group.id === props.nodeId)?.members ?? [])
</script>

<template>
  <div v-if="members.length > 0" class="flex flex-col gap-1" data-testid="graph-cluster-members">
    <span class="text-tiny font-semibold text-muted">{{ t('memory.graphCompaction.members', { count: members.length }) }}</span>
    <ul class="flex max-h-32 flex-col gap-0.5 overflow-y-auto text-small text-ink">
      <li v-for="member in members" :key="member.id" class="truncate" :title="member.subtitle ?? member.label">{{ member.label }}</li>
    </ul>
  </div>
</template>
