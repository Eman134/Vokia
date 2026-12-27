// Trecho da ponte que marca uma área livre na ferramenta Selecionar; roda no mesmo escopo de bridgeScript.
// O frame só informa o gesto e descreve o que há na área, sem selecionar nem marcar elementos: quem desenha o retângulo é a tela, porque a
// área pode atravessar vários frames.
export const AREA_SCRIPT = `
    var MARQUEE_SLOP_PX = 5;
    var MOSTLY_INSIDE = 0.7;
    var MAX_AREA_ELEMENTS = 8;
    var MAX_NEAR_ELEMENTS = 3;
    var WHOLE_TAGS = { SVG: 1, BUTTON: 1, SELECT: 1 };
    var marquee = null;
    var swallowClick = false;

    function postMarquee(phase, e) { post({ type: 'vokia-proto-area', phase: phase, x: e.clientX, y: e.clientY }); }
    document.addEventListener('mousedown', function(e) {
      swallowClick = false;
      if (e.button === 0 && tool === 'select') marquee = { event: { clientX: e.clientX, clientY: e.clientY }, active: false };
    }, true);
    document.addEventListener('mousemove', function(e) {
      if (!marquee) return;
      if ((e.buttons & 1) === 0) return finishMarquee(e);
      var from = marquee.event;
      if (!marquee.active && Math.hypot(e.clientX - from.clientX, e.clientY - from.clientY) < MARQUEE_SLOP_PX) return;
      if (!marquee.active) { marquee.active = true; clearHover(); postMarquee('start', from); }
      postMarquee('move', e);
    }, true);
    window.addEventListener('mouseup', function(e) { if (marquee && e.button === 0) finishMarquee(e); }, true);
    function finishMarquee(e) {
      var active = marquee.active;
      marquee = null;
      if (!active) return;
      swallowClick = true;
      postMarquee('end', e);
    }
    // O navegador ainda dispara um clique ao soltar: ele trocaria a área pelo elemento sob o cursor.
    function marqueeClick() { var ended = swallowClick; swallowClick = false; return ended; }

    function overlapOf(r, area) {
      var w = Math.min(r.right, area.left + area.width) - Math.max(r.left, area.left);
      var h = Math.min(r.bottom, area.top + area.height) - Math.max(r.top, area.top);
      return w > 0 && h > 0 ? w * h : 0;
    }
    function hasOwnText(el) {
      return Array.prototype.some.call(el.childNodes, function(n) { return n.nodeType === 3 && n.nodeValue.trim(); });
    }
    function distanceTo(r, area) {
      var dx = Math.max(area.left - r.right, r.left - (area.left + area.width), 0);
      var dy = Math.max(area.top - r.bottom, r.top - (area.top + area.height), 0);
      return Math.hypot(dx, dy);
    }
    // Quem cabe quase todo na área entra inteiro; do que ela só corta, entram as peças tocadas, não o bloco em volta.
    function hitsIn(area) {
      var inside = [], touched = [], missed = [];
      function visit(el) {
        var r = el.getBoundingClientRect(), size = r.width * r.height, overlap = overlapOf(r, area);
        var visible = size > 0 && getComputedStyle(el).visibility !== 'hidden';
        if (visible && overlap / size >= MOSTLY_INSIDE) { inside.push({ el: el, share: overlap / size }); return true; }
        var children = WHOLE_TAGS[el.tagName.toUpperCase()] ? [] : contentChildren(el);
        var reached = children.map(visit).some(Boolean);
        if (reached || !visible) return reached;
        if (children.length && !hasOwnText(el)) return false;
        if (overlap > 0) { touched.push({ el: el, share: overlap / size }); return true; }
        missed.push({ el: el, distance: distanceTo(r, area) });
        return false;
      }
      contentChildren(document.body).forEach(visit);
      touched.sort(function(a, b) { return b.share - a.share; });
      missed.sort(function(a, b) { return a.distance - b.distance; });
      return { hit: inside.concat(touched), missed: missed.map(function(m) { return m.el; }) };
    }
    function containerOf(area) {
      function holds(el) {
        var r = el.getBoundingClientRect();
        return r.left <= area.left && r.top <= area.top && r.right >= area.left + area.width && r.bottom >= area.top + area.height;
      }
      var node = document.body;
      for (var next = node; next; next = contentChildren(node).filter(holds).pop()) node = next;
      return node;
    }
    function describeArea(area) {
      var hits = hitsIn(area);
      var picked = hits.hit.slice(0, MAX_AREA_ELEMENTS);
      return {
        scroll: { x: Math.round(window.scrollX), y: Math.round(window.scrollY) },
        covered: picked.map(function(hit) { return Object.assign(describe(hit.el), { share: hit.share }); }),
        more: hits.hit.length - picked.length,
        container: describe(containerOf(area)),
        near: picked.length ? [] : hits.missed.slice(0, MAX_NEAR_ELEMENTS).map(function(el) { return describe(el); })
      };
    }
`
