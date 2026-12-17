import type { PrototypeTokens } from './prototypeTypes'

export interface HtmlElementSelection {
  frameId: string
  selector: string
  tag: string
  text: string
  outerHtml: string
  rect: { left: number; top: number; width: number; height: number }
  pointer: { x: number; y: number }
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

// Injeta tokens CSS e a ponte do frame: botão direito escolhe o elemento e, no modo mover, arrastar pan a tela.
export function buildPrototypeSrcdoc(frameId: string, rawHtml: string, tokens: PrototypeTokens): string {
  const bridgeStyle = `<style id="__vokia_proto_tokens__">${tokenCssBlock(tokens)}</style>
<style id="__vokia_proto_inspector_css__">
  .__vokia_selected__ { outline: 2px solid #c94a1d !important; outline-offset: 2px !important; }
  .__vokia_panning__, .__vokia_panning__ * { cursor: grab !important; user-select: none !important; }
</style>`

  const safeFrameId = JSON.stringify(frameId)
  const bridgeScript = `<script>
(function(){
  var FRAME_ID = ${safeFrameId};
  var panMode = true;
  var selected = null;
  var drag = null;

  function selectorOf(el) {
    if (!el || el.nodeType !== 1) return '';
    if (el.id) return '#' + el.id;
    var tag = el.tagName.toLowerCase();
    var cls = typeof el.className === 'string'
      ? el.className.trim().split(/\\s+/).filter(function(c){ return c && !c.startsWith('__vokia_'); }).slice(0, 2)
      : [];
    return cls.length ? tag + '.' + cls.join('.') : tag;
  }

  function clearSelection() {
    if (selected) { selected.classList.remove('__vokia_selected__'); selected = null; }
  }

  function setPanMode(on) {
    panMode = !!on;
    document.documentElement.classList.toggle('__vokia_panning__', panMode);
  }
  setPanMode(true);

  document.addEventListener('contextmenu', function(e) {
    e.preventDefault();
    var target = e.target;
    if (!target || target === document.documentElement) target = document.body;
    clearSelection();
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
      rect: { left: r.left, top: r.top, width: r.width, height: r.height },
      pointer: { x: e.clientX, y: e.clientY }
    }, '*');
  }, true);

  document.addEventListener('mousedown', function(e) {
    if (!panMode || e.button !== 0) return;
    e.preventDefault();
    drag = { x: e.screenX, y: e.screenY };
  }, true);

  document.addEventListener('mousemove', function(e) {
    if (!drag) return;
    window.parent.postMessage({ type: 'vokia-proto-pan', dx: e.screenX - drag.x, dy: e.screenY - drag.y }, '*');
    drag = { x: e.screenX, y: e.screenY };
  }, true);

  window.addEventListener('mouseup', function() { drag = null; }, true);

  document.addEventListener('click', function(e) {
    if (panMode) { e.preventDefault(); e.stopPropagation(); }
  }, true);

  window.addEventListener('message', function(e) {
    var msg = e.data;
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'vokia-proto-mode') {
      setPanMode(msg.pan);
    } else if (msg.type === 'vokia-proto-tokens' && typeof msg.css === 'string') {
      var el = document.getElementById('__vokia_proto_tokens__');
      if (el) el.textContent = msg.css;
    } else if (msg.type === 'vokia-proto-clear-selection') {
      clearSelection();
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
