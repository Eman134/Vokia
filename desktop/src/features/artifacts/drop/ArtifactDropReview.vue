<script setup lang="ts">
import { File as FileIcon, FileText, Link2 } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiModal from '../../../ui/UiModal.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import UiTextarea from '../../../ui/UiTextarea.vue'
import type { DroppedItem } from './droppedContent'

const SOURCE_ICONS = { file: FileIcon, link: Link2, text: FileText } as const
const ICON_SIZE = 14

// O mesmo retângulo tracejado do alvo: soltar e revisar são um passo só.
const DIALOG_CLASSES = 'border-2! border-dashed! border-ink-pen!'

defineProps<{ items: readonly DroppedItem[]; isKnown: (item: DroppedItem) => boolean; triageable: boolean; importing: boolean; error: string | null }>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()
const withTriage = defineModel<boolean>('withTriage', { required: true })
const instructions = defineModel<string>('instructions', { required: true })

const { t } = useI18n()
</script>

<template>
  <UiModal open :title="t('artifacts.drop.reviewTitle', { count: items.length }, items.length)" :busy="importing" blurred :dialog-class="DIALOG_CLASSES" test-id="artifact-drop-review" @close="emit('cancel')">
    <div class="flex flex-col gap-4">
      <ul class="flex max-h-48 flex-col gap-1.5 overflow-y-auto">
        <li v-for="item in items" :key="`${item.source}:${item.name}`" class="flex min-w-0 items-center gap-2 text-control text-ink">
          <UiIcon :icon="SOURCE_ICONS[item.source]" :size="ICON_SIZE" class="shrink-0 text-muted" />
          <span class="min-w-0 truncate" :title="item.name">{{ item.name }}</span>
          <span class="ml-auto shrink-0 text-caption text-muted">{{ isKnown(item) ? t('artifacts.drop.known') : t(`artifacts.drop.source.${item.source}`) }}</span>
        </li>
      </ul>
      <div v-if="triageable" class="flex items-start justify-between gap-4 border-t border-line pt-4">
        <div class="min-w-0">
          <p class="text-control font-medium text-ink">{{ t('artifacts.triage.action') }}</p>
          <p class="text-pretty text-caption text-muted">{{ t('artifacts.drop.triageHint') }}</p>
        </div>
        <UiSwitch v-model="withTriage" :label="t('artifacts.triage.action')" :disabled="importing" data-testid="artifact-drop-triage" />
      </div>
      <UiTextarea
        v-if="triageable && withTriage"
        v-model="instructions"
        :rows="2"
        :disabled="importing"
        :placeholder="t('artifacts.drop.instructionsPlaceholder')"
        :aria-label="t('artifacts.drop.instructionsLabel')"
        data-testid="artifact-drop-instructions"
      />
      <p v-if="error" role="alert" class="text-small text-danger" data-testid="artifact-drop-error">{{ error }}</p>
    </div>
    <template #footer>
      <UiButton variant="quiet" size="sm" :disabled="importing" @press="emit('cancel')">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="importing" data-testid="artifact-drop-confirm" @press="emit('confirm')">
        {{ importing ? t('artifacts.drop.importing') : t('artifacts.drop.confirm') }}
      </UiButton>
    </template>
  </UiModal>
</template>
