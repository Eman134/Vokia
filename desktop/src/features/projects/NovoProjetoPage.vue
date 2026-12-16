<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useFlow } from '../team/useFlow'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { getStepTitles } from './projetosCopy'
import PrimeiroPedidoStep from './PrimeiroPedidoStep.vue'
import ProjetoOrigemStep from './ProjetoOrigemStep.vue'
import TimeStep from './TimeStep.vue'
import { useNovoProjeto, type WizardStep } from './useNovoProjeto'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col overflow-y-auto ${PAGE_INSET_CLASSES}`
const CONTAINER_CLASSES = 'mx-auto flex w-full max-w-2xl flex-col gap-5 py-2'
const FORM_CLASSES = 'flex w-full flex-col gap-5 rounded-md border border-line bg-surface p-5 shadow-paper sm:p-6'

const wizard = useNovoProjeto()
const flow = useFlow()

flow.start('novo-projeto', wizard.step)
watch(
  () => wizard.step,
  (value) => flow.goTo(value),
)
watch(
  () => flow.step,
  (value) => wizard.goBackTo(value as WizardStep),
)
onBeforeUnmount(() => flow.finish())

const stepTitles = computed(() => getStepTitles())
const index = computed(() => wizard.step - 1)
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div :class="CONTAINER_CLASSES">
      <div class="flex flex-col gap-3">
        <UiPageHeader :title="stepTitles[index]" />
        <nav aria-label="Etapas" class="flex items-center gap-2">
          <button
            v-for="(title, i) in stepTitles"
            :key="i"
            type="button"
            :disabled="i + 1 >= wizard.step"
            class="flex items-center gap-2 rounded-full px-2.5 py-1 text-caption transition-colors"
            :class="[
              i + 1 === wizard.step
                ? 'bg-ink text-bg font-medium'
                : i + 1 < wizard.step
                  ? 'cursor-pointer bg-surface-2 text-ink hover:bg-accent-soft'
                  : 'cursor-default text-muted',
            ]"
            @click="i + 1 < wizard.step && wizard.goBackTo((i + 1) as WizardStep)"
          >
            <span class="font-mono text-tiny">{{ i + 1 }}</span>
            <span class="truncate">{{ title }}</span>
          </button>
        </nav>
      </div>

      <div :class="FORM_CLASSES">
        <ProjetoOrigemStep v-if="wizard.step === 1" />
        <TimeStep v-else-if="wizard.step === 2" />
        <PrimeiroPedidoStep v-else />
      </div>
    </div>
  </section>
</template>
