<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { PROJECT_LIST_PAGE } from '../../shell/railNav'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiStepDots from '../../ui/UiStepDots.vue'
import { useFlow } from '../team/useFlow'
import { getStepTitles } from './projetosCopy'
import PrimeiroPedidoStep from './PrimeiroPedidoStep.vue'
import ProjetoOrigemStep from './ProjetoOrigemStep.vue'
import TimeStep from './TimeStep.vue'
import { useNovoProjeto, type WizardStep } from './useNovoProjeto'

const navigation = useNavigation()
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

function closeModal(): void {
  navigation.goTo(PROJECT_LIST_PAGE)
}
</script>

<template>
  <!-- `pb-24`: a pílula de etapas flutua embaixo e não pode cobrir os botões do cartão. -->
  <section class="flex min-h-0 min-w-0 flex-1 items-center justify-center overflow-y-auto bg-paper/70 px-4 pt-6 pb-24">
    <div class="flex max-h-full w-full max-w-xl flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper">
      <header class="flex items-center justify-between gap-3 border-b border-line px-5 py-3">
        <h1 class="min-w-0 truncate text-body font-semibold text-ink">
          {{ stepTitles[index] }}
        </h1>
        <div class="flex shrink-0 items-center gap-3">
          <UiStepDots :total="stepTitles.length" :current="index" />
          <UiCloseButton @press="closeModal" />
        </div>
      </header>

      <div class="min-h-0 flex-1 overflow-y-auto p-5">
        <ProjetoOrigemStep v-if="wizard.step === 1" />
        <TimeStep v-else-if="wizard.step === 2" />
        <PrimeiroPedidoStep v-else />
      </div>
    </div>
  </section>
</template>
