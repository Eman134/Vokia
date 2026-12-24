const DIACRITICS_RE = /\p{M}/gu
const NON_WORD_RE = /[^\p{L}\p{N}]+/gu
const OPTION_NUMBER_RE = /^(?:a )?(?:opcao|option) (\d+|\p{L}+)$/u
const NUMBER_WORDS: Record<string, number> = {
  um: 1, dois: 2, tres: 3, quatro: 4, cinco: 5, seis: 6,
  one: 1, two: 2, three: 3, four: 4, five: 5, six: 6,
}

function normalize(text: string): string {
  return text.normalize('NFD').replace(DIACRITICS_RE, '').toLowerCase().replace(NON_WORD_RE, ' ').trim()
}

// Só casa a opção dita por inteiro ou pelo número: procurar dentro da frase escolheria "azul" em "não quero azul".
export function matchSpokenOption(options: readonly string[], speech: string): string | null {
  const said = normalize(speech)
  const exact = options.find((option) => normalize(option) === said)
  if (exact !== undefined) return exact
  const position = OPTION_NUMBER_RE.exec(said)?.[1]
  if (position === undefined) return null
  return options[(NUMBER_WORDS[position] ?? Number(position)) - 1] ?? null
}
