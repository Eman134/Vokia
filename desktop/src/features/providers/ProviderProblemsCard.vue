<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCommandBlock from '../../ui/UiCommandBlock.vue'
import { useProviderProblems } from './useProviderProblems'

const { t } = useI18n()
const store = useProviderProblems()

const CARD_CLASSES =
  'fixed right-4 top-4 z-40 flex max-h-[calc(100vh-2rem)] w-96 max-w-[calc(100vw-2rem)] flex-col gap-3 overflow-y-auto rounded-md border border-line bg-surface p-4 text-ink shadow-paper'
const DETAILS_CLASSES =
  'max-h-40 overflow-auto whitespace-pre-wrap wrap-break-word font-mono text-tiny text-muted'

const visible = computed(() => store.problems.length > 0 && !store.dismissed)
</script>

<template>
  <section v-if="visible" role="alert" :class="CARD_CLASSES" data-testid="provider-problems-card">
    <article
      v-for="problem in store.problems"
      :key="problem.id"
      class="flex flex-col gap-2"
      :data-testid="`provider-problem-${problem.id}`"
    >
      <h2 class="text-label font-semibold" data-testid="provider-problem-title">
        {{ t(`providers.problem.${problem.kind}Title`, { provider: problem.label }) }}
      </h2>
      <p class="text-caption text-muted">{{ t(`providers.problem.${problem.kind}Text`, { provider: problem.label }) }}</p>
      <UiCommandBlock v-if="problem.command" :command="problem.command" />
      <details v-if="problem.details" class="text-tiny text-muted">
        <summary class="cursor-pointer select-none hover:text-ink">{{ t('providers.problem.details') }}</summary>
        <p :class="DETAILS_CLASSES" data-testid="provider-problem-details">{{ problem.details }}</p>
      </details>
    </article>
    <p v-if="store.stillBroken" class="text-caption text-danger" data-testid="provider-problems-still-broken">
      {{ t('providers.problem.stillBroken') }}
    </p>
    <div class="flex justify-end gap-1.5">
      <UiButton variant="quiet" size="sm" @press="store.dismissed = true">{{ t('providers.problem.dismiss') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="store.checking" @press="store.recheck()">
        {{ store.checking ? t('providers.problem.rechecking') : t('providers.problem.recheck') }}
      </UiButton>
    </div>
  </section>
</template>
