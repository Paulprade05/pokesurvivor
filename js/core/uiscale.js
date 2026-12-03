/* ============ uiscale.js — tamaño de la interfaz (1.5, bloque H) ============
 * Los menús se diseñaron para 1280×720 con letras y paneles en píxeles fijos: en
 * 1080p, 1440p o 4K todo quedaba pequeño y sobraba pantalla. Ahora la interfaz
 * (todo lo que cuelga de <body> menos el lienzo del juego) lleva `zoom: var(--uiz)`
 * (css/style.css, «Tamaño de la interfaz»): crece entera, letras, márgenes e iconos.
 *
 * Ajuste «Tamaño de la interfaz» (settings.js, uiScale):
 *   'auto'    crece con la pantalla: lo que cabe de 1280×720 (1080p → ×1,5; 1440p → ×2), de 1 a 3.
 *   'normal'  como antes (×1).
 *   'big'     un 20 % más que Automático, sin dejar menos de 1000×560 de sitio.
 * En el móvil (modo compacto: menos de 600 de ancho o 520 de alto) siempre ×1: no hay sitio para crecer.
 *
 * Con zoom, getBoundingClientRect() da píxeles de la pantalla y left/top/width se
 * multiplican por --uiz: lo que se coloca a mano con medidas de la pantalla las
 * divide por G.UIScale.k (dropdown.js...). Los vw / vh del CSS van por --vw / --vh.
 */
G.UIScale = (() => {
  const BASE_W = 1280, BASE_H = 720, MAX = 3, BIG = 1.2, MIN_W = 1000, MIN_H = 560;
  const compact = (w, h) => w < 600 || h <= 520;
  const step = k => Math.floor(k * 20 + 1e-6) / 20;   // de 0,05 en 0,05 (letras sin saltos raros)

  /** Escala para una ventana de w×h con el ajuste `mode` ('auto' | 'normal' | 'big'). */
  function pick(w, h, mode) {
    if (!(w > 0 && h > 0) || compact(w, h) || mode === 'normal') return 1;
    const auto = Math.min(MAX, Math.max(1, Math.min(w / BASE_W, h / BASE_H)));
    if (mode !== 'big') return step(auto);
    return step(Math.min(MAX, auto * BIG, Math.max(1, Math.min(w / MIN_W, h / MIN_H))));
  }

  /**
   * Una condición @media dicha en píxeles de la interfaz, pasada a píxeles de la pantalla: con ×1,5,
   * «(min-width: 1200px)» es «(min-width: 1800px)». Así cada regla mira el sitio que de verdad tiene
   * la interfaz (en 1080p con ×1,5, el de 1280×720, para el que se diseñó).
   */
  const scaleMedia = (q, s) => s === 1 ? q
    : q.replace(/((?:min|max)-(?:device-)?(?:width|height)\s*:\s*)(\d+(?:\.\d+)?)px/g, (m, p, n) => p + Math.round(n * s * 100) / 100 + 'px');

  let rules = null;
  /** Las @media del CSS con medidas (una vez; se guarda el texto original). */
  function scan() {
    rules = [];
    const walk = list => {
      for (const r of list) {
        try {
          if (r.type === 4 && r.media && /(width|height)\s*:\s*\d/.test(r.media.mediaText)) rules.push({ r, a: r.media.mediaText });
          if (r.cssRules) walk(r.cssRules);
        } catch (e) { /* una regla rara: se queda como está */ }
      }
    };
    for (const sh of document.styleSheets) {
      let list = null;
      try { list = sh.cssRules; } catch (e) { continue; }   // (de otro sitio: no se puede leer)
      if (list) walk(list);
    }
  }
  function restyle() {
    if (!rules) { if (k === 1) return; scan(); }
    for (const m of rules) { try { m.r.media.mediaText = scaleMedia(m.a, k); } catch (e) { /* nada */ } }
  }

  let k = 1;
  function apply() {
    if (typeof document === 'undefined') return k;
    const mode = (G.Settings && G.Settings.get('uiScale')) || 'auto';
    const nk = pick(window.innerWidth, window.innerHeight, mode);
    if (nk === k && document.documentElement.style.getPropertyValue('--uiz')) return k;
    k = nk;
    const r = document.documentElement;
    r.style.setProperty('--uiz', String(k));
    r.classList.toggle('uiz', k !== 1);
    restyle();
    return k;
  }

  if (typeof window !== 'undefined' && typeof document !== 'undefined') {
    apply();
    window.addEventListener('resize', apply);
    if (G.Settings && G.Settings.on) G.Settings.on(key => { if (key === 'uiScale') apply(); });
  }

  return {
    pick, apply, scaleMedia,
    /** El zoom de la interfaz ahora (1 = como antes). */
    get k() { return k; },
    /** matchMedia(q) con q en píxeles de la interfaz (como las @media de style.css). */
    media: q => (window.matchMedia ? matchMedia(scaleMedia(q, k)) : { matches: false })
  };
})();
