// Trecho da ponte que mede o frame e tira a captura; roda no mesmo escopo de bridgeScript (pathOf).
export const INSPECT_SCRIPT = `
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
`
