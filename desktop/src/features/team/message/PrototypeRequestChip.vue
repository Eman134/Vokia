<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { FileText } from 'lucide-vue-next'
import { useOpenTarget } from '../../sidePanel/useOpenTarget'
import { CHIP_TONE_CLASSES, MESSAGE_CHIP_CLASSES } from '../mentionChips'
import type { PrototypeRequestInfo } from './prototypeRequestBlock'

const props = defineProps<{
  prototype: PrototypeRequestInfo
  projectId?: number | null
}>()

const { t } = useI18n()
const openTarget = useOpenTarget()

function openPrototype(event: MouseEvent): void {
  openTarget.artifact(props.prototype.documentId, event, props.projectId ?? null)
}
</script>

<template>
  <button
    type="button"
    :class="[MESSAGE_CHIP_CLASSES, CHIP_TONE_CLASSES.artifact, 'cursor-pointer hover:underline']"
    :title="prototype.title"
    :data-artifact-id="prototype.documentId"
    data-testid="prototype-request-chip"
    @click="openPrototype"
  >
    <FileText class="size-3 shrink-0 opacity-85" aria-hidden="true" />
    <span class="truncate">{{ t('prototype.request.changeTag', { title: prototype.title }) }}</span>
  </button>
</template>
