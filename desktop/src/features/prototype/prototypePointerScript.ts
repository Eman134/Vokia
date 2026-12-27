// Trecho da ponte com os gestos do canvas; roda no mesmo escopo de bridgeScript (post, select, describe, targetOf...).
// O esquerdo segue a ferramenta: interage, seleciona ou arrasta a tela. O direito sempre seleciona o elemento sob o cursor.
export const POINTER_SCRIPT = `
    var RIGHT_BUTTON = 2;
    setTool('interact');
    document.addEventListener('contextmenu', function(e) {
      e.preventDefault();
      e.stopPropagation();
      var target = targetOf(e);
      var pointer = { x: e.clientX, y: e.clientY };
      // No macOS, Ctrl + clique é o próprio botão direito: ali só Shift soma.
      if (e.shiftKey || (e.button === RIGHT_BUTTON && (e.ctrlKey || e.metaKey))) { post(select(target, pointer, true)); return; }
      var msg = selected.indexOf(target) >= 0 ? describe(target, pointer) : select(target, pointer, false);
      msg.keep = selected.length > 1;
      msg.menu = true;
      post(msg);
    }, true);
    // O direito é do editor: os scripts do protótipo não o recebem.
    ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'auxclick'].forEach(function(type) {
      window.addEventListener(type, function(e) {
        if (e.button !== RIGHT_BUTTON) return;
        e.preventDefault();
        e.stopImmediatePropagation();
      }, true);
    });
    document.addEventListener('mousedown', function(e) {
      if (e.button === 0 && tool === 'interact') post({ type: 'vokia-proto-press' });
      // Selecionar não pode focar campos nem iniciar seleção de texto dentro do frame.
      if (e.button === 0 && tool === 'select') e.preventDefault();
      if (e.button !== 1 && !(e.button === 0 && tool === 'pan')) return;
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
    // Pelo movimento, e não por mouseover: voltar da barra ao mesmo elemento não dispara outro mouseover.
    document.addEventListener('mousemove', function(e) {
      var target = targetOf(e);
      if (tool !== 'select' || target === hovered) return;
      if (hovered) hovered.classList.remove('__vokia_hover__');
      hovered = target;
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
    function closestOf(e, selector) {
      var node = e.target && e.target.nodeType === 1 ? e.target : (e.target && e.target.parentElement);
      return node && node.closest ? node.closest(selector) : null;
    }
    document.addEventListener('click', function(e) {
      if (tool === 'pan') { e.preventDefault(); e.stopPropagation(); return; }
      if (tool === 'select') {
        e.preventDefault();
        e.stopPropagation();
        post(select(targetOf(e), { x: e.clientX, y: e.clientY }, e.shiftKey || e.ctrlKey || e.metaKey));
        return;
      }
      var link = closestOf(e, '[data-go-to]');
      if (link) { e.preventDefault(); post({ type: 'vokia-proto-goto', target: link.getAttribute('data-go-to') }); }
    }, true);
    // Link comum e envio de formulário trocariam o documento do iframe e o protótipo sumiria. Na fase de bolha,
    // os scripts do protótipo já trataram o evento.
    window.addEventListener('click', function(e) {
      var anchor = closestOf(e, 'a[href]');
      if (!anchor || e.defaultPrevented || anchor.target === '_blank') return;
      var href = anchor.getAttribute('href');
      if (/^javascript:/i.test(href)) return;
      e.preventDefault();
      var section = href.length > 1 && href.charAt(0) === '#' ? document.getElementById(decodeURIComponent(href.slice(1))) : null;
      if (section) section.scrollIntoView({ behavior: 'smooth' });
    });
    window.addEventListener('submit', function(e) { e.preventDefault(); });
`

// O sandbox tem origem opaca: ler localStorage lança e derruba o script do protótipo. A cópia em memória dura até recarregar.
export const STORAGE_SCRIPT = `
  ['localStorage', 'sessionStorage'].forEach(function(name) {
    try { if (window[name]) return; } catch (_) {}
    var data = new Map();
    Object.defineProperty(window, name, { configurable: true, value: {
      get length() { return data.size; },
      key: function(index) { return Array.from(data.keys())[index] || null; },
      getItem: function(key) { return data.has(String(key)) ? data.get(String(key)) : null; },
      setItem: function(key, value) { data.set(String(key), String(value)); },
      removeItem: function(key) { data.delete(String(key)); },
      clear: function() { data.clear(); }
    } });
  });
`
