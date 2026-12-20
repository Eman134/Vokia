<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiField from '../../ui/UiField.vue'
import { getCommandAllowlist, resetCommandAllowlist, setCommandAllowlist, type CommandAllowlist } from './commandAllowlistApi'

const ROW_CLASSES = 'flex items-center gap-2 rounded-md border border-line bg-surface-2 px-2.5 py-1.5'

const { t } = useI18n()
const list = ref<CommandAllowlist | null>(null)
const draft = ref('')
const error = ref<string | null>(null)

async function run(action: () => Promise<CommandAllowlist>): Promise<boolean> {
  try {
    list.value = await action()
    error.value = null
    return true
  } catch (cause) {
    error.value = String(cause)
    return false
  }
}

async function add(): Promise<void> {
  const pattern = draft.value.trim()
  if (!list.value || pattern === '') return
  if (await run(() => setCommandAllowlist([...list.value!.patterns, pattern]))) draft.value = ''
}

function remove(pattern: string): Promise<boolean> {
  return run(() => setCommandAllowlist(list.value!.patterns.filter((entry) => entry !== pattern)))
}

onMounted(() => run(getCommandAllowlist))
</script>

<template>
  <section class="flex flex-col gap-3" data-testid="command-allowlist">
    <p class="text-meta text-muted">{{ t('permissions.allowlist.description') }}</p>
    <p v-if="list && list.patterns.length === 0" class="rounded-md border border-dashed border-line px-3 py-2.5 text-caption text-muted">
      {{ t('permissions.allowlist.empty') }}
    </p>
    <ul v-else class="flex flex-col gap-1.5">
      <li v-for="pattern in list?.patterns ?? []" :key="pattern" :class="ROW_CLASSES">
        <code class="min-w-0 flex-1 truncate font-mono text-meta text-ink" :title="pattern">{{ pattern }}</code>
        <UiConfirm
          :label="t('permissions.allowlist.remove')"
          :message="t('permissions.allowlist.removeMessage')"
          :confirm-label="t('permissions.allowlist.removeConfirm')"
          @confirm="remove(pattern)"
        />
      </li>
    </ul>
    <form class="flex items-end gap-2" @submit.prevent="add">
      <div class="min-w-0 flex-1">
        <UiField v-model="draft" mono :label="t('permissions.allowlist.addLabel')" :placeholder="t('permissions.allowlist.addPlaceholder')" :error="error ?? undefined" />
      </div>
      <UiButton variant="primary" size="lg" :disabled="draft.trim() === ''" @press="add">{{ t('permissions.allowlist.add') }}</UiButton>
    </form>
    <div v-if="list?.customized">
      <UiConfirm
        :label="t('permissions.allowlist.restore')"
        :message="t('permissions.allowlist.restoreMessage')"
        :confirm-label="t('permissions.allowlist.restoreConfirm')"
        @confirm="run(resetCommandAllowlist)"
      />
    </div>
  </section>
</template>
