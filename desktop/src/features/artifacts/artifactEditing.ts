const NON_TEXT_KINDS = new Set(['prototipo', 'arquivo'])

// Só documento de texto abre o editor com corpo; protótipo e arquivos (imagem, vídeo, áudio, PDF) mudam por pedido ao agente na barra.
export function isTextArtifact(document: { kind: string; filePath?: string | null } | undefined): boolean {
  return document !== undefined && !NON_TEXT_KINDS.has(document.kind) && !document.filePath
}
