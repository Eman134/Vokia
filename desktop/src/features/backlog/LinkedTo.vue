<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BacklogLink } from './backlogTypes'
import { linkKind } from './planBreakdown'

const props = defineProps<{
  itemId: string
  hasPlan: boolean
  links?: readonly BacklogLink[]
}>()

const emit = defineEmits<{
  'open-plan': []
  'open-link': [link: BacklogLink]
}>()

const CHIP_CLASSES = 'shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-muted'
const LINK_BUTTON_CLASSES =
  'flex w-full cursor-pointer items-center gap-2 rounded-md px-1.5 py-1 text-left text-caption text-ink transition-colors hover:bg-hover focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent'
const COPIED_FEEDBACK_MS = 1500

const { t } = useI18n()
const copiedId = ref<string | null>(null)
let copiedTimer: ReturnType<typeof setTimeout> | undefined

const visible = computed(() => props.hasPlan || (props.links?.length ?? 0) > 0)

// O app não abre navegador externo: link com URL (issue, PR) é copiado para a área de transferência.
async function activate(link: BacklogLink): Promise<void> {
  if (!link.url) {
    emit('open-link', link)
    return
  }
  await navigator.clipboard.writeText(link.url)
  copiedId.value = link.id
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => (copiedId.value = null), COPIED_FEEDBACK_MS)
}

onBeforeUnmount(() => clearTimeout(copiedTimer))
</script>

<template>
  <section v-if="visible" data-testid="linked-to">
    <h3 class="mb-1.5 text-label font-semibold text-ink">{{ t('backlog.linkedTo') }}</h3>
    <ul class="flex flex-col gap-1">
      <li v-if="hasPlan">
        <button type="button" :class="LINK_BUTTON_CLASSES" @click="emit('open-plan')">
          <span :class="CHIP_CLASSES">{{ t('backlog.plan.linkKindPlan') }}</span>
          <span class="min-w-0 flex-1 truncate">plano-{{ itemId }}</span>
        </button>
      </li>
      <li v-for="link in links" :key="link.id">
        <button
          type="button"
          :class="LINK_BUTTON_CLASSES"
          :title="link.url ? t('backlog.linkedCopyUrl', { url: link.url }) : undefined"
          @click="activate(link)"
        >
          <span :class="CHIP_CLASSES">{{ linkKind(link.id) }}</span>
          <span class="min-w-0 flex-1 truncate" aria-live="polite">
            {{ copiedId === link.id ? t('backlog.linkedCopied') : link.label }}
          </span>
        </button>
      </li>
    </ul>
  </section>
</template>
