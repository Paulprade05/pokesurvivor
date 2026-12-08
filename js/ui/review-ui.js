/* ============ review-ui.js — «Repaso» de una partida terminada (08-12-2026) ============
 * Lo pidió el dueño: ver otra vez la run con estadísticas de daño por minuto. Sale en el resumen final (página
 * «Repaso») y en el Historial de partidas (al abrir una). Todo con lo que guarda core/registro.js:
 *   - daño por minuto, en barras apiladas por ataque (los 5 que más pegaron y «Otros»); al tocar una barra, su detalle
 *   - nivel y vida a lo largo de la partida (la línea de tiempo, cada 10 s)
 *   - momentos clave: ataques aprendidos, evoluciones, fusiones, jefes, caídas, grietas y Sentencia
 * Sin librerías: barras con HTML y CSS, las líneas con un SVG que se estira (el texto va fuera, en HTML).
 * Las partidas de antes de esto no tienen el daño de cada ataque por minuto (r.dpm): sale sólo el total, sacado de la
 * línea de tiempo.
 */
G.Review = (() => {
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const num = n => Math.round(n || 0).toLocaleString(G.I18n.locale);
  const short = n => {
    if (Math.abs(n || 0) < 10000) return num(n);
    try { return new Intl.NumberFormat(G.I18n.locale, { notation: 'compact', maximumFractionDigits: 1 }).format(n); } catch (e) { return num(n); }
  };
  const mmss = t => G.U.mmss(Math.max(0, Math.round(t || 0)));
  // Colores que se distinguen también con daltonismo (Okabe-Ito); «Otros», gris.
  const COLORS = ['#E69F00', '#56B4E9', '#009E73', '#F0E442', '#CC79A7'], OTHER = '#8a8f98', TOP = COLORS.length;
  const moveName = (id, fb) => { const m = G.Moves && G.Moves.BY_ID && G.Moves.BY_ID[id]; return G.T((m && m.name) || fb || id); };
  const monName = (d, nm) => (G.DEX_BY && G.DEX_BY[d] && G.DEX_BY[d].name) || (nm && nm[d]) || '#' + d;

  /** El daño de cada minuto: { n, tot[], parts: [{ id, name, color, v[], sum }], approx }. */
  function series(r) {
    const dur = Math.max(1, r.dur || 0), n = Math.max(1, Math.ceil(dur / 60));
    let tot = new Array(n).fill(0), mv = {}, approx = false;
    if (r.dpm && r.dpm.tot) {
      r.dpm.tot.slice(0, n).forEach((v, i) => { tot[i] = v || 0; });
      mv = r.dpm.mv || {};
    } else {
      // (Antes del repaso) Con la línea de tiempo: cada línea, su daño/s por los s que cubre.
      const k = r.tlKeys || G.Reg.TL_KEYS, it = k.indexOf('t'), id = k.indexOf('dps');
      let prev = 0;
      for (const l of r.tl || []) {
        const t = l[it], i = Math.min(n - 1, Math.max(0, Math.ceil(t / 60) - 1));
        tot[i] += (l[id] || 0) * Math.max(0, t - prev); prev = t;
      }
      approx = true;
    }
    const ranked = Object.entries(r.moves || {}).filter(([id, m]) => id !== '(otros)' && mv[id] && (m.dealt || 0) > 0)
      .sort((a, b) => (b[1].dealt || 0) - (a[1].dealt || 0)).slice(0, TOP);
    const parts = ranked.map(([id, m], i) => {
      const v = new Array(n).fill(0);
      mv[id].slice(0, n).forEach((x, j) => { v[j] = x || 0; });
      return { id, name: id === '(otros)' ? G.T('Otros') : moveName(id, m.name), color: COLORS[i], v, sum: v.reduce((a, b) => a + b, 0) };
    });
    const rest = tot.map((t, i) => Math.max(0, t - parts.reduce((a, p) => a + p.v[i], 0)));
    if (rest.some(v => v >= 1)) parts.push({ id: '', name: G.T(parts.length ? 'Otros' : 'Daño'), color: parts.length ? OTHER : COLORS[1], v: rest, sum: rest.reduce((a, b) => a + b, 0) });
    return { n, dur, parts, cols: tot.map((_, i) => parts.reduce((a, p) => a + p.v[i], 0)), approx };
  }

  /** Un tope redondo para el eje (1, 2 o 5 por 10^k). */
  function nice(v) {
    if (!(v > 0)) return 1;
    const p = Math.pow(10, Math.floor(Math.log10(v))), f = v / p;
    return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10) * p;
  }
  /** Marcas del eje de tiempo: como mucho 7, cada 1, 2, 5, 10... minutos. */
  function minuteTicks(n) {
    const step = [1, 2, 5, 10, 15, 20, 30, 60].find(s => n / s <= 7) || 60;
    const out = [];
    for (let m = 0; m <= n; m += step) out.push(m);
    return out;
  }

  /** Los momentos que importan: [{ t, k, txt }]. k: move | evo | boss | win | down | zone. */
  function moments(r) {
    const out = [], nm = r.nm || {};
    for (const [id, m] of Object.entries(r.moves || {})) {
      if (id === '(otros)') continue;
      const name = moveName(id, m.name);
      if (m.got > 1) out.push({ t: m.got, k: 'move', txt: G.I18n.f('Aprendes {x}', name) });
      if (m.evo != null) out.push({ t: m.evo, k: 'evo', txt: G.I18n.f('{x} evoluciona', name) });
    }
    // Fusiones: una línea por grupo (cada ataque del grupo apunta el mismo segundo).
    const fuse = {};
    for (const [id, m] of Object.entries(r.moves || {})) if (m.fuse != null) (fuse[m.fuse] = fuse[m.fuse] || []).push(moveName(id, m.name));
    for (const t in fuse) out.push({ t: +t, k: 'evo', txt: G.I18n.f('Fusión: {x}', fuse[t].join(' + ')) });
    for (const e of r.ev || []) {
      if (e[1] === 'evo') out.push({ t: e[0], k: 'evo', txt: G.I18n.f('Evolucionas a {x}', monName(e[2], nm)) });
      else if (e[1] === 'grieta') out.push({ t: e[0], k: 'zone', txt: G.T('Entras en una grieta') });
      else if (e[1] === 'sentencia') out.push({ t: e[0], k: 'zone', txt: G.T('Empieza la Sentencia') });
      else if (e[1] === 'objeto-evo') out.push({ t: e[0], k: 'evo', txt: G.T('Tu objeto evoluciona') });
    }
    for (const b of r.bosses || []) {
      const d = /^[blah]:(\d+)/.exec(b.k || ''), name = b.n ? G.T(b.n) : d ? monName(+d[1], nm) : G.T('Jefe');
      out.push({ t: b.t, k: 'boss', txt: G.I18n.f('Aparece {x}', name) });
      if (b.kt != null) out.push({ t: b.kt, k: 'win', txt: G.I18n.f('Vences a {x}', name) + (b.fight ? ' (' + mmss(b.fight) + ')' : '') });
    }
    for (const d of r.downs || []) out.push({ t: d.t, k: 'down', txt: G.T('Caes') });
    return out.filter(m => m.t != null).sort((a, b) => a.t - b.t);
  }

  /** Barras: daño por minuto, apiladas por ataque. */
  function bars(s, ms) {
    const top = nice(Math.max(1, ...s.cols)), ticks = [top, top / 2, 0];
    const cols = s.cols.map((c, i) => {
      const segs = s.parts.filter(p => p.v[i] > 0).map(p => `<i style="height:${(p.v[i] / top * 100).toFixed(2)}%;background:${p.color}"></i>`).join('');
      const last = i === s.n - 1 && s.dur % 60 ? ' rv-part' : '';
      const tip = `${G.I18n.f('Minuto {x}', i + 1)} · ${num(c)}` + s.parts.filter(p => p.v[i] >= 1)
        .sort((a, b) => b.v[i] - a.v[i]).map(p => `\n${p.name}: ${num(p.v[i])} (${Math.round(p.v[i] / (c || 1) * 100)} %)`).join('');
      return `<button type="button" class="rv-col${last}" data-tip="${esc(tip)}" aria-label="${esc(tip)}">${segs}</button>`;
    }).join('');
    const span = s.n * 60;
    const marks = ms.filter(m => m.k !== 'move').map(m =>
      `<span class="rv-mk k-${m.k}" style="left:${Math.min(100, m.t / span * 100).toFixed(2)}%" title="${esc(mmss(m.t) + ' · ' + m.txt)}"></span>`).join('');
    const xt = minuteTicks(s.n).map(m => `<span style="left:${(m / s.n * 100).toFixed(2)}%">${m}′</span>`).join('');
    return `<div class="rv-chart">
        <div class="rv-y">${ticks.map(v => `<span>${short(v)}</span>`).join('')}</div>
        <div class="rv-plot"><div class="rv-grid"><i></i><i></i><i></i></div><div class="rv-cols">${cols}</div></div>
        <div class="rv-marks" aria-hidden="true">${marks}</div>
        <div class="rv-x" aria-hidden="true">${xt}</div>
      </div>
      <p class="rv-pick" aria-live="polite">${esc(G.T(matchMedia('(hover: hover)').matches ? 'Pasa por una barra para ver su minuto.' : 'Toca una barra para ver su minuto.'))}</p>`;
  }

  /** Nivel (línea) y vida (área, en % de la máxima) a lo largo de la partida. */
  function lines(r, ms, dur) {
    const k = r.tlKeys || G.Reg.TL_KEYS, it = k.indexOf('t'), ih = k.indexOf('hp'), im = k.indexOf('maxHp'), il = k.indexOf('lv');
    const tl = (r.tl || []).filter(l => l[it] > 0);
    if (tl.length < 2) return '';
    const maxLv = Math.max(...tl.map(l => l[il] || 1), r.lvl || 1), X = t => (t / dur * 1000).toFixed(1);
    const lv0 = tl[0][il] || 1;
    const lvPts = [[0, lv0], ...tl.map(l => [l[it], l[il]]), [dur, r.lvl || tl[tl.length - 1][il]]];
    const lvPath = lvPts.map(([t, v], i) => (i ? 'L' : 'M') + X(t) + ' ' + (100 - v / maxLv * 96).toFixed(1)).join(' ');
    const hp = [[0, 1], ...tl.map(l => [l[it], Math.max(0, Math.min(1, (l[ih] || 0) / (l[im] || 1)))])];
    const hpPath = 'M0 100 ' + hp.map(([t, v]) => 'L' + X(t) + ' ' + (100 - v * 100).toFixed(1)).join(' ') + ` L${X(hp[hp.length - 1][0])} 100 Z`;
    const downs = ms.filter(m => m.k === 'down').map(m => `<line x1="${X(m.t)}" x2="${X(m.t)}" y1="0" y2="100" class="rv-dl"/>`).join('');
    const xt = minuteTicks(Math.ceil(dur / 60)).filter(m => m * 60 <= dur).map(m => `<span style="left:${(m * 60 / dur * 100).toFixed(2)}%">${m}′</span>`).join('');
    return `<div class="rv-chart rv-lines">
        <div class="rv-y"><span>${esc(G.T('Nv.'))} ${num(maxLv)}</span><span></span><span>0</span></div>
        <div class="rv-plot"><div class="rv-grid"><i></i><i></i><i></i></div>
          <svg viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden="true">
            <path d="${hpPath}" class="rv-hp"/>${downs}<path d="${lvPath}" class="rv-lv"/>
          </svg></div>
        <div class="rv-x" aria-hidden="true">${xt}</div>
      </div>
      <div class="rv-legend"><span><i class="rv-sw" style="background:var(--rv-lv)"></i>${esc(G.T('Nivel'))}</span>
        <span><i class="rv-sw" style="background:var(--rv-hp)"></i>${esc(G.T('Vida'))} (%)</span>
        ${downs ? `<span><i class="rv-sw" style="background:var(--rv-down)"></i>${esc(G.T('Caídas'))}</span>` : ''}</div>`;
  }

  /** Todo el repaso de una partida (r: el registro entero de core/registro.js), en HTML. */
  function html(r) {
    if (!r) return `<p class="muted">${esc(G.T('No hay datos de esta partida.'))}</p>`;
    const s = series(r), ms = moments(r);
    const total = s.cols.reduce((a, b) => a + b, 0) || 1;
    let best = 0;
    s.cols.forEach((c, i) => { if (c > s.cols[best]) best = i; });
    const star = s.parts.find(p => p.id);
    const legend = s.parts.map(p => `<span><i class="rv-sw" style="background:${p.color}"></i>${esc(p.name)} <b>${short(p.sum)}</b> <small>${Math.round(p.sum / total * 100)} %</small></span>`).join('');
    const list = ms.map(m => `<li class="k-${m.k}"><span class="rv-dot"></span><time>${mmss(m.t)}</time><span>${esc(m.txt)}</span></li>`).join('');
    return `<div class="rv">
      <div class="rv-figs">
        <div><span>${esc(G.T('Mejor minuto'))}</span><b>${G.I18n.f('Minuto {x}', best + 1)} · ${short(s.cols[best])}</b></div>
        <div><span>${esc(G.T('Daño medio por minuto'))}</span><b>${short(total / Math.max(1, s.dur / 60))}</b></div>
        ${star ? `<div><span>${esc(G.T('Ataque que más pegó'))}</span><b>${esc(star.name)}</b></div>` : ''}
      </div>
      <h4>${esc(G.T('Daño por minuto'))}</h4>
      ${bars(s, ms)}
      <div class="rv-legend">${legend}</div>
      ${s.approx ? `<p class="rv-note">${esc(G.T('Partida de antes del repaso: sólo el daño total, sin separar por ataque.'))}</p>` : ''}
      ${lines(r, ms, s.dur) ? `<h4>${esc(G.T('Nivel y vida'))}</h4>${lines(r, ms, s.dur)}` : ''}
      <h4>${esc(G.T('Momentos clave'))}</h4>
      ${list ? `<ol class="rv-moments">${list}</ol>` : '<p class="muted">—</p>'}
    </div>`;
  }

  // Tocar (o pasar por) una barra: su minuto, debajo.
  function pick(col) {
    const box = col.closest('.rv'), p = box && box.querySelector('.rv-pick');
    if (!p) return;
    box.querySelectorAll('.rv-col.on').forEach(c => c.classList.remove('on'));
    col.classList.add('on');
    p.textContent = col.dataset.tip.replace(/\n/g, ' · ');
  }
  if (typeof document !== 'undefined') {
    document.addEventListener('click', e => { const c = e.target.closest && e.target.closest('.rv-col'); if (c) pick(c); }, true);
    document.addEventListener('pointerover', e => { const c = e.target.closest && e.target.closest('.rv-col'); if (c && e.pointerType === 'mouse') pick(c); });
    document.addEventListener('focusin', e => { const c = e.target.closest && e.target.closest('.rv-col'); if (c) pick(c); }, true);
  }

  return { html, series, moments };
})();
