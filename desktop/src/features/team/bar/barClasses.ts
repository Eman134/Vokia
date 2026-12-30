// Centraliza na janela, mas a borda esquerda nunca entra na coluna fixa do trilho (--rail-w vem de App.vue).
// O invólucro deixa passar o ponteiro: só a pílula captura, para o resto da janela continuar clicável.
export const BAR_MOTION_CLASSES = 'duration-180 ease-out motion-reduce:transition-none'
const BAR_POSITION_BASE = `pointer-events-none fixed z-40 left-[max(--spacing(6),calc(50%-var(--container-bar)/2),var(--rail-w,0px))] right-[max(--spacing(6),calc(50%-var(--container-bar)/2))] flex justify-center transition-[left,bottom] duration-220 ease-out motion-reduce:transition-none`
// Em janelas baixas a barra desce um pouco para devolver altura útil ao conteúdo.
// Com colunas à direita, App.vue define --bar-lift para a barra passar por cima dos rodapés delas.
const BAR_BOTTOM_CLASSES = 'bottom-[calc(--spacing(6)+var(--bar-lift,0px))] [@media(max-height:720px)]:bottom-[calc(--spacing(4)+var(--bar-lift,0px))]'
// Altura padrão mais confortável quando não há SubActionsBar (suavizada na troca de páginas).
const BAR_COMPOSER_OFFSET_BOTTOM_CLASSES =
  'bottom-[calc(4rem+var(--bar-lift,0px))] [@media(max-height:720px)]:bottom-[calc(3rem+var(--bar-lift,0px))]'
const BATCH_BAR_BOTTOM_CLASSES = 'bottom-[calc(--spacing(22)+var(--bar-lift,0px))] [@media(max-height:720px)]:bottom-[calc(--spacing(18)+var(--bar-lift,0px))]'
export const BAR_WRAP_CLASSES = `${BAR_POSITION_BASE} ${BAR_BOTTOM_CLASSES}`
export const BAR_ELEVATED_WRAP_CLASSES = `${BAR_POSITION_BASE} ${BAR_COMPOSER_OFFSET_BOTTOM_CLASSES}`
export const BATCH_BAR_WRAP_CLASSES = `${BAR_POSITION_BASE} ${BATCH_BAR_BOTTOM_CLASSES}`
// Protótipo no panel: a barra fica dentro das bordas dele (--bar-left e --bar-right vêm de App.vue).
export const BAR_PROTOTYPE_WRAP_CLASSES = `pointer-events-none fixed z-40 left-[calc(var(--bar-left)+--spacing(4))] right-[calc(var(--bar-right)+--spacing(4))] flex justify-center ${BAR_BOTTOM_CLASSES}`
// Avisos, /btw, painel e cartão da chamada dividem uma coluna acima da barra: cada um ocupa o seu espaço, sem cobrir o outro.
export const BAR_POPUPS_CLASSES =
  'pointer-events-none absolute bottom-full left-1/2 mb-3 flex max-h-[calc(100vh-14rem)] w-full -translate-x-1/2 flex-col items-center gap-3'
// Largura e altura da pílula são animadas pelo `layout` do Motion (FLIP com mola), não por transição CSS.
const PILL_BASE_CLASSES =
  'pointer-events-auto relative flex items-center gap-3 border border-line bg-surface pl-2.5 pr-1.5 shadow-bar'
export const PILL_CLASSES = `${PILL_BASE_CLASSES} h-12 rounded-full`
// Com a decisão inline a pílula cresce e quebra de linha em vez de estourar; 28px mantém a cápsula quando há uma linha só.
export const PILL_WRAPPING_CLASSES = `${PILL_BASE_CLASSES} min-h-12 flex-wrap justify-center gap-y-1 rounded-[28px] py-1`
// Mesma pele e altura da pílula; em janelas estreitas os grupos quebram de linha em vez de transbordar.
export const SUB_PILL_CLASSES =
  'pointer-events-auto flex min-h-12 max-w-full flex-wrap items-center justify-center gap-x-1 gap-y-1 rounded-full border border-line bg-surface px-2.5 py-1.5 shadow-bar'
export const PILL_ULTRA_CLASSES =
  'pointer-events-auto relative flex flex-col items-stretch gap-2 rounded-[28px] border border-line bg-surface px-3 py-2.5 shadow-bar'
// O conteúdo some aos poucos antes da barra, em vez de aparecer cortado atrás dela; não captura o ponteiro.
export const BAR_FADE_CLASSES = `pointer-events-none fixed z-30 left-[var(--rail-w,0px)] right-[var(--side-w,0px)] h-24 bg-linear-to-t from-bg to-transparent transition-[left] ${BAR_MOTION_CLASSES}`
export const BAR_FADE_EDGE_CLASSES = 'bottom-0'
// O quadro rola na horizontal rente ao rodapé: o degradê para acima da barra de rolagem (10px) para não apagá-la.
export const BAR_FADE_ABOVE_SCROLLBAR_CLASSES = 'bottom-2.5'
export const BAR_SPRING = { duration: 0.22, ease: [0.22, 1, 0.36, 1] } as const
// Rótulo do recolhimento do texto de status (overflow-hidden), enquanto a pílula muda de tamanho.
export const BAR_COLLAPSE_TOTAL_MS = 240
