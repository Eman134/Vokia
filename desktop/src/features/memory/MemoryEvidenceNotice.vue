<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { EvidenceStatus, MemoryEvidenceReport } from './learningApi'

const props = defineProps<{ stale: ReadonlyMap<string, MemoryEvidenceReport[]>; nodeId: string }>()

const { t } = useI18n()
const reports = computed(() => props.stale.get(props.nodeId) ?? [])
const STATUS_KEY: Record<Exclude<EvidenceStatus, 'current'>, string> = {
  changed: 'memory.graphPanel.evidenceChanged',
  missing: 'memory.graphPanel.evidenceMissing',
}

function statusLabel(status: EvidenceStatus): string {
  return status === 'current' ? '' : t(STATUS_KEY[status])
}
</script>

<template>
  <div v-if="reports.length > 0" class="flex flex-col gap-1 rounded-sm bg-warn-soft px-2 py-1.5 text-small text-warn-text" role="status">
    <span class="font-semibold">{{ t('memory.graphPanel.staleEvidenceTitle') }}</span>
    <ul class="flex flex-col gap-0.5">
      <li v-for="report in reports" :key="report.path" class="truncate" :title="report.path">
        <code>{{ report.path }}</code> · {{ statusLabel(report.status) }}
      </li>
    </ul>
  </div>
</template>
