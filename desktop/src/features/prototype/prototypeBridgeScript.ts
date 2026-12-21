// Script injetado em cada frame. Roda num iframe sandbox (origem opaca): só conversa com a tela por postMessage.
// Modos: "canvas" (ferramentas do editor) e "inspect" (iframe fora da vista que mede o frame).
// Ferramentas do canvas: "select" (esquerdo seleciona, Shift/Ctrl soma), "pan" (esquerdo arrasta a tela) e
// "interact" (o protótipo roda e data-go-to navega). O botão do meio arrasta a tela em todas.
export type BridgeMode = 'canvas' | 'inspect'

export function bridgeScript(frameId: string, mode: BridgeMode): string {
  return `<script>
(function(){
  var FRAME_ID = ${JSON.stringify(frameId)};
  var MODE = ${JSON.stringify(mode)};
  var tool = 'select';
  var selected = [];
  var hovered = null;
  var drag = null;
  var errors = [];
  var MAX_ERRORS = 20;

  function post(msg) { msg.frameId = FRAME_ID; window.parent.postMessage(msg, '*'); }

  function recordError(text) {
    if (errors.length >= MAX_ERRORS) return;
    errors.push(String(text).slice(0, 300));
    post({ type: 'vokia-proto-runtime', message: errors[errors.length - 1], count: errors.length });
  }
  window.addEventListener('error', function(e) { recordError(e.message || 'Error'); });
  window.addEventListener('unhandledrejection', function(e) { recordError('Unhandled rejection: ' + (e.reason && e.reason.message || e.reason)); });
  var consoleError = console.error;
  console.error = function() { recordError(Array.prototype.join.call(arguments, ' ')); consoleError.apply(console, arguments); };

  function selectorOf(el) {
    if (!el || el.nodeType !== 1) return '';
    if (el.id) return '#' + el.id;
    var tag = el.tagName.toLowerCase();
    var cls = typeof el.className === 'string'
      ? el.className.trim().split(/\\s+/).filter(function(c){ return c && c.indexOf('__vokia_') !== 0; }).slice(0, 2)
      : [];
    return cls.length ? tag + '.' + cls.join('.') : tag;
  }

  function pathOf(el) {
    var parts = [];
    while (el && el.nodeType === 1 && el !== document.body && parts.length < 6) {
      if (el.id) { parts.unshift('#' + el.id); break; }
      var index = 1, sibling = el;
      while ((sibling = sibling.previousElementSibling)) if (sibling.tagName === el.tagName) index++;
      parts.unshift(el.tagName.toLowerCase() + ':nth-of-type(' + index + ')');
      el = el.parentElement;
    }
    return parts.length ? parts.join(' > ') : 'body';
  }

  function rectOf(el) { var r = el.getBoundingClientRect(); return { left: r.left, top: r.top, width: r.width, height: r.height }; }

  function find(selector) { try { return selector ? document.querySelector(selector) : null; } catch (_) { return null; } }

  function clearSelection() {
    selected.forEach(function(el){ el.classList.remove('__vokia_selected__'); });
    selected = [];
  }

  function describe(el, pointer) {
    return {
      type: 'vokia-proto-select', selector: selectorOf(el), path: pathOf(el), tag: el.tagName.toLowerCase(),
      text: (el.innerText || '').trim().slice(0, 140), outerHtml: (el.outerHTML || '').slice(0, 480),
      rect: rectOf(el), pointer: pointer || { x: 0, y: 0 }
    };
  }

  // Shift/Ctrl num elemento já selecionado tira ele da seleção; sem modificador a seleção recomeça.
  function select(el, pointer, additive) {
    var index = selected.indexOf(el);
    if (additive && index >= 0) {
      selected.splice(index, 1);
      el.classList.remove('__vokia_selected__');
      return { type: 'vokia-proto-deselect', path: pathOf(el) };
    }
    if (!additive) clearSelection();
    selected.push(el);
    el.classList.add('__vokia_selected__');
    var msg = describe(el, pointer);
    msg.additive = !!additive;
    return msg;
  }

  function setTool(next) {
    tool = next;
    document.documentElement.classList.toggle('__vokia_panning__', tool === 'pan');
    if (tool !== 'select' && hovered) { hovered.classList.remove('__vokia_hover__'); hovered = null; }
  }

  function targetOf(e) { return e.target && e.target !== document.documentElement && e.target.nodeType === 1 ? e.target : document.body; }

  function outline(el, depth) {
    var children = [];
    if (depth < 7) for (var i = 0; i < el.children.length && i < 40; i++) {
      var c = el.children[i];
      if (c.tagName === 'SCRIPT' || c.tagName === 'STYLE') continue;
      children.push(outline(c, depth + 1));
    }
    var own = '';
    for (var j = 0; j < el.childNodes.length; j++) if (el.childNodes[j].nodeType === 3) own += el.childNodes[j].nodeValue;
    return { selector: selectorOf(el), path: pathOf(el), tag: el.tagName.toLowerCase(), text: own.trim().slice(0, 60), children: children };
  }

  // Aplica o HTML novo no DOM vivo, nó a nó, para manter rolagem, foco e estado de formulários entre revisões.
  function syncAttributes(target, source) {
    for (var i = target.attributes.length - 1; i >= 0; i--) {
      var name = target.attributes[i].name;
      if (!source.hasAttribute(name) && name !== 'class') target.removeAttribute(name);
    }
    for (var k = 0; k < source.attributes.length; k++) {
      var attr = source.attributes[k];
      if (attr.name === 'class') continue;
      if (target.getAttribute(attr.name) !== attr.value) target.setAttribute(attr.name, attr.value);
    }
    var keep = Array.prototype.filter.call(target.classList, function(c){ return c.indexOf('__vokia_') === 0; });
    var next = (source.getAttribute('class') || '').split(/\\s+/).filter(Boolean).concat(keep).join(' ');
    if ((target.getAttribute('class') || '') !== next) { if (next) target.setAttribute('class', next); else target.removeAttribute('class'); }
  }

  function morphChildren(target, source) {
    var from = Array.prototype.slice.call(target.childNodes).filter(function(n){ return !(n.nodeType === 1 && n.hasAttribute('data-vokia-bridge')); });
    var to = Array.prototype.slice.call(source.childNodes);
    for (var i = 0; i < to.length; i++) {
      var a = from[i], b = to[i];
      if (!a) { target.appendChild(document.importNode(b, true)); continue; }
      if (a.nodeType !== b.nodeType || (a.nodeType === 1 && a.tagName !== b.tagName)) { target.replaceChild(document.importNode(b, true), a); continue; }
      if (a.nodeType === 3 || a.nodeType === 8) { if (a.nodeValue !== b.nodeValue) a.nodeValue = b.nodeValue; continue; }
      if (a.nodeType === 1) { syncAttributes(a, b); morphChildren(a, b); }
    }
    for (var j = to.length; j < from.length; j++) from[j].remove();
  }

  function morph(html) {
    var next = new DOMParser().parseFromString(html, 'text/html');
    Array.prototype.slice.call(document.head.children).forEach(function(n){ if (!n.hasAttribute('data-vokia-bridge')) n.remove(); });
    Array.prototype.slice.call(next.head.children).forEach(function(n){ if (n.tagName !== 'SCRIPT') document.head.appendChild(document.importNode(n, true)); });
    syncAttributes(document.body, next.body);
    morphChildren(document.body, next.body);
  }

  // Montagem animada: o HTML final já está no DOM; as peças folha ficam escondidas e o host as revela uma a uma.
  var MAX_PIECES = 60;
  var LEAF_TAGS = { IMG: 1, BUTTON: 1, A: 1, INPUT: 1, SELECT: 1, TEXTAREA: 1, SVG: 1, VIDEO: 1, CANVAS: 1, H1: 1, H2: 1, H3: 1, H4: 1, P: 1, LI: 1, LABEL: 1 };
  var SKIP_TAGS = { SCRIPT: 1, STYLE: 1, LINK: 1, META: 1, TEMPLATE: 1, NOSCRIPT: 1 };
  var assembly = null;

  function contentChildren(el) {
    return Array.prototype.filter.call(el.children, function(c){ return !SKIP_TAGS[c.tagName] && !c.hasAttribute('data-vokia-bridge'); });
  }

  function assemblyRoot() {
    var root = document.body;
    var kids = contentChildren(root);
    while (kids.length === 1 && contentChildren(kids[0]).length > 0) { root = kids[0]; kids = contentChildren(root); }
    return root;
  }

  function collectPieces() {
    var pieces = [];
    var sections = contentChildren(assemblyRoot());
    function walk(el, section) {
      if (pieces.length >= MAX_PIECES) return;
      var r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      var kids = contentChildren(el);
      if (LEAF_TAGS[el.tagName.toUpperCase()] || kids.length === 0) { pieces.push({ el: el, section: section }); return; }
      kids.forEach(function(k){ walk(k, section); });
    }
    sections.forEach(function(el, index){ walk(el, index); });
    return pieces;
  }

  function startAssembly() {
    endAssembly();
    var pieces = collectPieces();
    pieces.forEach(function(piece, index) {
      piece.el.style.setProperty('--vk-dx', (index % 2 ? 26 : -26) + 'px');
      piece.el.style.setProperty('--vk-rot', (index % 3 === 0 ? -2 : index % 3 === 1 ? 1.6 : -0.8) + 'deg');
      piece.el.classList.add('__vokia_piece__', '__vokia_hidden__');
    });
    assembly = pieces;
    return pieces.map(function(piece){ return { section: piece.section }; });
  }

  function revealPiece(index) {
    var piece = assembly && assembly[index];
    if (!piece) return null;
    piece.el.classList.remove('__vokia_hidden__');
    return rectOf(piece.el);
  }

  function endAssembly() {
    if (!assembly) return;
    assembly.forEach(function(piece) {
      piece.el.classList.remove('__vokia_hidden__', '__vokia_piece__');
      piece.el.style.removeProperty('--vk-dx');
      piece.el.style.removeProperty('--vk-rot');
      if (!piece.el.getAttribute('style')) piece.el.removeAttribute('style');
      if (!piece.el.getAttribute('class')) piece.el.removeAttribute('class');
    });
    assembly = null;
  }

  function intersects(a, b) {
    var x = Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left));
    var y = Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
    return x * y > 0.25 * Math.min(a.width * a.height, b.width * b.height);
  }

  function layoutReport() {
    var root = document.documentElement, vw = window.innerWidth, vh = window.innerHeight;
    var offscreen = [], tinyText = [], overlapping = [];
    var all = document.body ? document.body.querySelectorAll('*') : [];
    for (var i = 0; i < all.length && i < 1500; i++) {
      var el = all[i], r = el.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      if ((r.right > vw + 1 || r.left < -1) && offscreen.length < 10) offscreen.push(pathOf(el));
      var own = false;
      for (var k = 0; k < el.childNodes.length; k++) if (el.childNodes[k].nodeType === 3 && el.childNodes[k].nodeValue.trim()) own = true;
      if (own && parseFloat(getComputedStyle(el).fontSize) < 11 && tinyText.length < 10) tinyText.push(pathOf(el));
    }
    var interactive = Array.prototype.slice.call(document.querySelectorAll('a,button,input,select,textarea,[onclick],[data-go-to]'), 0, 150);
    for (var p = 0; p < interactive.length && overlapping.length < 10; p++)
      for (var q = p + 1; q < interactive.length; q++) {
        var ra = interactive[p].getBoundingClientRect(), rb = interactive[q].getBoundingClientRect();
        if (ra.width && rb.width && !interactive[p].contains(interactive[q]) && !interactive[q].contains(interactive[p]) && intersects(ra, rb)) {
          overlapping.push(pathOf(interactive[p]) + ' × ' + pathOf(interactive[q])); break;
        }
      }
    return { viewport: { width: vw, height: vh }, scroll: { width: root.scrollWidth, height: root.scrollHeight },
      overflowX: root.scrollWidth > vw + 1, overflowY: root.scrollHeight > vh + 1, offscreen: offscreen, tinyText: tinyText, overlapping: overlapping };
  }

  // PNG via SVG foreignObject: desenha o próprio DOM num canvas, sem biblioteca. Imagens externas podem faltar.
  function screenshot(done) {
    try {
      var clone = document.documentElement.cloneNode(true);
      Array.prototype.forEach.call(clone.querySelectorAll('script'), function(s){ s.remove(); });
      var w = window.innerWidth, h = window.innerHeight;
      var xml = new XMLSerializer().serializeToString(clone);
      var svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h + '"><foreignObject width="100%" height="100%">' + xml + '</foreignObject></svg>';
      var img = new Image();
      img.onload = function() {
        try {
          var canvas = document.createElement('canvas'); canvas.width = w; canvas.height = h;
          var ctx = canvas.getContext('2d'); ctx.fillStyle = getComputedStyle(document.body).backgroundColor || '#fff';
          ctx.fillRect(0, 0, w, h); ctx.drawImage(img, 0, 0);
          done({ png: canvas.toDataURL('image/png') });
        } catch (e) { done({ error: String(e && e.message || e) }); }
      };
      img.onerror = function() { done({ error: 'svg render failed' }); };
      img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
    } catch (e) { done({ error: String(e && e.message || e) }); }
  }

  // Com "focus" age como o botão direito no elemento: rola até ele e pede o menu no centro dele.
  function selectByRequest(p) {
    var target = find(p.selector);
    if (!target) return null;
    if (p.focus) target.scrollIntoView({ block: 'center', inline: 'center' });
    var msg = select(target, null, false);
    if (p.focus) {
      msg.pointer = { x: msg.rect.left + msg.rect.width / 2, y: msg.rect.top + msg.rect.height / 2 };
      msg.menu = true;
    }
    return msg;
  }

  // Pré-seleção vinda da lista de layers: mesmo contorno do mouse sobre o elemento. Seletor vazio limpa.
  function hoverBySelector(selector) {
    if (hovered) hovered.classList.remove('__vokia_hover__');
    hovered = find(selector);
    if (hovered) hovered.classList.add('__vokia_hover__');
  }

  function reply(token, data) { post({ type: 'vokia-proto-reply', token: token, data: data }); }

  function handleRequest(msg) {
    var p = msg.payload || {};
    if (msg.action === 'locate') { var el = find(p.selector); return reply(msg.token, el ? { rect: rectOf(el) } : null); }
    if (msg.action === 'select') return reply(msg.token, selectByRequest(p));
    if (msg.action === 'outline') return reply(msg.token, document.body ? outline(document.body, 0) : null);
    if (msg.action === 'html') {
      endAssembly();
      morph(String(p.html || ''));
      return reply(msg.token, p.assemble ? { pieces: startAssembly() } : true);
    }
    if (msg.action === 'reveal') return reply(msg.token, { rect: revealPiece(Number(p.index)) });
    if (msg.action === 'assemble-end') { endAssembly(); return reply(msg.token, true); }
    if (msg.action === 'inspect') {
      endAssembly();
      var report = { errors: errors.slice(), layout: layoutReport() };
      if (!p.screenshot) return reply(msg.token, report);
      return screenshot(function(shot) {
        if (shot.png) report.screenshotPng = shot.png; else report.screenshotError = shot.error;
        reply(msg.token, report);
      });
    }
  }

  if (MODE === 'canvas') {
    setTool('select');
    // Botão direito sobre a seleção abre o menu dela inteira; fora dela, seleciona só o alvo.
    document.addEventListener('contextmenu', function(e) {
      e.preventDefault();
      var target = targetOf(e);
      var pointer = { x: e.clientX, y: e.clientY };
      var msg = selected.indexOf(target) >= 0 ? describe(target, pointer) : select(target, pointer, false);
      msg.keep = selected.length > 1;
      msg.menu = true;
      post(msg);
    }, true);
    document.addEventListener('mousedown', function(e) {
      var pans = e.button === 1 || (e.button === 0 && tool === 'pan');
      // Selecionar não pode focar campos nem iniciar seleção de texto dentro do frame.
      if (e.button === 0 && tool === 'select') e.preventDefault();
      if (!pans) return;
      e.preventDefault();
      drag = { x: e.screenX, y: e.screenY, mask: e.button === 1 ? 4 : 1 };
    }, true);
    // Ctrl/⌘ + roda sobre o frame é zoom do canvas, não do conteúdo: a ponte repassa à tela.
    window.addEventListener('wheel', function(e) {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      post({ type: 'vokia-proto-zoom', x: e.clientX, y: e.clientY, deltaY: e.deltaY });
    }, { passive: false, capture: true });
    document.documentElement.addEventListener('mouseleave', function() {
      if (hovered) { hovered.classList.remove('__vokia_hover__'); hovered = null; }
    });
    document.addEventListener('mouseover', function(e) {
      if (tool !== 'select') return;
      if (hovered) hovered.classList.remove('__vokia_hover__');
      hovered = targetOf(e);
      hovered.classList.add('__vokia_hover__');
    }, true);
    document.addEventListener('mousemove', function(e) {
      if (!drag) return;
      // A tela anda e o frame sai de baixo do cursor: o mouseup cai fora do iframe e nunca chega aqui.
      if ((e.buttons & drag.mask) === 0) { drag = null; return; }
      post({ type: 'vokia-proto-pan', dx: e.screenX - drag.x, dy: e.screenY - drag.y });
      drag = { x: e.screenX, y: e.screenY, mask: drag.mask };
    }, true);
    window.addEventListener('mouseup', function() { drag = null; }, true);
    document.addEventListener('click', function(e) {
      if (tool === 'pan') { e.preventDefault(); e.stopPropagation(); return; }
      if (tool === 'select') {
        e.preventDefault();
        e.stopPropagation();
        post(select(targetOf(e), { x: e.clientX, y: e.clientY }, e.shiftKey || e.ctrlKey || e.metaKey));
        return;
      }
      var node = e.target && e.target.nodeType === 1 ? e.target : (e.target && e.target.parentElement);
      var link = node && node.closest ? node.closest('[data-go-to]') : null;
      if (link) { e.preventDefault(); post({ type: 'vokia-proto-goto', target: link.getAttribute('data-go-to') }); }
    }, true);
  }

  window.addEventListener('message', function(e) {
    var msg = e.data;
    if (!msg || typeof msg !== 'object') return;
    if (msg.type === 'vokia-proto-mode') setTool(msg.tool);
    else if (msg.type === 'vokia-proto-tokens' && typeof msg.css === 'string') {
      var el = document.getElementById('__vokia_proto_tokens__');
      if (el) el.textContent = msg.css;
    } else if (msg.type === 'vokia-proto-clear-selection') clearSelection();
    else if (msg.type === 'vokia-proto-hover') hoverBySelector(msg.selector);
    else if (msg.type === 'vokia-proto-request') handleRequest(msg);
  });
  post({ type: 'vokia-proto-ready', errors: errors.length });
})();
</script>`
}
