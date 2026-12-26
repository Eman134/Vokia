import type { Component } from 'vue'
import { File, FileCode, FileText, Image } from 'lucide-vue-next'
import { PREVIEW_IMAGE_EXTS } from './attachmentBlock'

const ALL_IMAGE_EXTS = new Set([...PREVIEW_IMAGE_EXTS, 'svg', 'bmp', 'ico'])
const CODE_EXTS = new Set([
  'ts', 'tsx', 'js', 'jsx', 'vue', 'rs', 'py', 'go', 'java', 'c', 'cpp', 'h', 'hpp',
  'css', 'scss', 'html', 'json', 'yaml', 'yml', 'toml', 'sh', 'sql', 'xml',
])
const DOC_EXTS = new Set(['pdf', 'doc', 'docx', 'odt', 'rtf'])
const TEXT_EXTS = new Set(['txt', 'md', 'csv', 'log'])

export function attachmentIcon(name: string): Component {
  const ext = name.split('.').pop()?.toLowerCase() ?? ''
  if (ALL_IMAGE_EXTS.has(ext)) return Image
  if (CODE_EXTS.has(ext)) return FileCode
  if (DOC_EXTS.has(ext) || TEXT_EXTS.has(ext)) return FileText
  return File
}
