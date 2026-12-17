import type { PrototypeTokens } from './prototypeTypes'

export interface HtmlElementSelection {
  frameId: string
  selector: string
  tag: string
  text: string
  outerHtml: string
  rect: { left: number; top: number; width: number; height: number }
}

export function tokenCssBlock(tokens: PrototypeTokens): string {
  const dark = tokens.theme === 'dark'
  return `:root {
  color-scheme: ${dark ? 'dark' : 'light'};
  --p-radius: ${tokens.radius}px;
  --p-gap: ${tokens.gap}px;
  --p-bg: ${dark ? '#18181b' : '#ffffff'};
  --p-surface: ${dark ? '#232328' : '#f8f7f4'};
  --p-ink: ${dark ? '#f4f4f5' : '#18181b'};
  --p-muted: ${dark ? '#a1a1aa' : '#64646f'};
  --p-line: ${dark ? '#32323a' : '#e4e2dc'};
  --p-accent: ${dark ? '#f58a5b' : '#c94a1d'};
}`
}

// Injeta tokens CSS e bridge de inspeção (hover/click) no HTML do frame para funcionar como Claude Design.
export function buildPrototypeSrcdoc(frameId: string, rawHtml: string, tokens: PrototypeTokens, inspectMode: boolean): string {
  const bridgeStyle = `<style id="__vokia_proto_tokens__">${tokenCssBlock(tokens)}</style>
<style id="__vokia_proto_inspector_css__">
  .__vokia_hover__ { outline: 1.5px solid #c94a1d !important; outline-offset: 2px !important; cursor: crosshair !important; }
  .__vokia_selected__ { outline: 2px solid #c94a1d !important; outline-offset: 2px !important; }
</style>`

  const safeFrameId = JSON.stringify(frameId)
  const bridgeScript = `<script>
(function(){
  var FRAME_ID = ${safeFrameId};
  var inspect = ${inspectMode ? 'true' : 'false'};
  var hovered = null;
  var selected = null;

  function selectorOf(el) {
    if (!el || el.nodeType !== 1) return '';
    if (el.id) return '#' + el.id;
    var tag = el.tagName.toLowerCase();
    var cls = typeof el.className === 'string'
      ? el.className.trim().split(/\\s+/).filter(function(c){ return c && !c.startsWith('__vokia_'); }).slice(0, 2)
      : [];
    return cls.length ? tag + '.' + cls.join('.') : tag;
  }

  function clearHover() {
    if (hovered) { hovered.classList.remove('__vokia_hover__'); hovered = null; }
  }

  document.addEventListener('mouseover', function(e) {
    if (!inspect) return;
    var target = e.target;
    if (!target || target === document.body || target === document.documentElement) { clearHover(); return; }
    if (hovered !== target) {
      clearHover();
      hovered = target;
      hovered.classList.add('__vokia_hover__');
    }
  }, true);

  document.addEventListener('mouseout', function(e) {
    if (!inspect) return;
    if (hovered && e.target === hovered) clearHover();
  }, true);

  document.addEventListener('click', function(e) {
    if (!inspect) return;
    var target = e.target;
    if (!target || target === document.body || target === document.documentElement) return;
    e.preventDefault();
    e.stopPropagation();
    if (selected) selected.classList.remove('__vokia_selected__');
    selected = target;
    selected.classList.add('__vokia_selected__');
    var r = target.getBoundingClientRect();
    window.parent.postMessage({
      type: 'vokia-proto-select',
      frameId: FRAME_ID,
      selector: selectorOf(target),
      tag: target.tagName.toLowerCase(),
      text: (target.innerText || '').trim().slice(0, 140),
      outerHtml: (target.outerHTML || '').slice(0, 480),
      rect: { left: r.left, top: r.top, width: r.width, height: r.height }
    }, '*');
  }, true);

  window.addEventListener('message', function(e) {
    var msg = e.data;
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'vokia-proto-mode') {
      inspect = !!msg.inspect;
      if (!inspect) {
        clearHover();
        if (selected) { selected.classList.remove('__vokia_selected__'); selected = null; }
      }
    } else if (msg.type === 'vokia-proto-tokens' && typeof msg.css === 'string') {
      var el = document.getElementById('__vokia_proto_tokens__');
      if (el) el.textContent = msg.css;
    } else if (msg.type === 'vokia-proto-clear-selection') {
      if (selected) { selected.classList.remove('__vokia_selected__'); selected = null; }
    }
  });
})();
</script>`

  const trimmed = rawHtml.trim()
  if (/<\/head>/i.test(trimmed)) {
    return trimmed.replace(/<\/head>/i, `${bridgeStyle}\n</head>`).replace(/<\/body>/i, `${bridgeScript}\n</body>`)
  }
  return `<!DOCTYPE html><html><head><meta charset="UTF-8" />${bridgeStyle}</head><body>${trimmed}${bridgeScript}</body></html>`
}
