/* ============ mode-ui.js — elegir el modo al pulsar Jugar (1.5, bloque W, 08-12-2026) ============
 * Ventana pequeña (.mcard, como la de recuperar la cuenta) con tres botones: Normal, Sin fin y Desafío del día
 * (ver systems/modes.js). Con mando: ↑ ↓ y A; B o Esc, «Volver». Sale al pulsar Jugar en el menú clásico y antes de
 * la entrada por el portal de la aldea (village.js); al elegir, sigue lo que tocaba (go). El modo se queda para
 * «Jugar otra vez» y «Reiniciar run».
 * (Bloque Z, al juntarlo) Arriba, la dificultad (systems/difficulty.js) en la misma ventana: tres botones en fila que sólo
 * la marcan (se guarda en G.Settings 'diff'); el desafío del día va siempre en normal (game.js).
 */
G.ModeUI = (() => {
  const $ = id => document.getElementById(id);
  let go = null, armedAt = 0, ready = false;

  function init() {
    if (ready) return;
    ready = true;
    $('mode-back').onclick = close;
    $('mode-list').addEventListener('click', e => {
      const d = e.target.closest('[data-d]');
      if (d) {
        G.Settings.set('diff', d.dataset.d);
        render();
        const f = $('mode-list').querySelector(`[data-d="${d.dataset.d}"]`);
        if (f) try { f.focus({ preventScroll: true }); } catch (er) { /* nada */ }
        return;
      }
      const b = e.target.closest('[data-mode]');
      if (!b) return;
      G.Mode.next = b.dataset.mode;
      const cb = go;
      armedAt = performance.now();
      close();
      if (cb) cb();
    });
    addEventListener('keydown', e => {
      if (e.key !== 'Escape' || !isOpen()) return;
      e.stopPropagation(); e.preventDefault(); close();
    }, true);
  }

  const isOpen = () => !$('scr-mode').classList.contains('hidden');
  const esc = v => String(v).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

  function row(mode, icon, tile, title, lines) {
    const on = G.Mode.next === mode;
    return `<button class="btn mode-opt${on ? ' on' : ''}" type="button" data-mode="${mode}" data-nav-row>
      <span class="ico-tile s round ${tile}" aria-hidden="true">${G.Icons.html(icon, 30)}</span>
      <span class="mode-txt"><b>${title}</b>${lines.map(l => (l.opt ? `<small class="opt">${l.opt}</small>` : `<small>${l}</small>`)).join('')}</span></button>`;
  }

  /*
   * (Bloque 5 del cuestionario, 11-12-2026) La dureza real de la dificultad elegida, con sus números de systems/difficulty.js:
   * vida, daño y aparición de los enemigos y vida de los jefes (×1 en Normal). Más que Normal, en rojo; menos, en verde.
   */
  function hardness(lv) {
    const x = v => '×' + v.toLocaleString(G.I18n.locale, { maximumFractionDigits: 2 });
    const chip = (k, v) => `<span class="dh-c${v > 1.001 ? ' up' : v < 0.999 ? ' down' : ''}"><span>${esc(G.T(k))}</span> <b translate="no">${x(v)}</b></span>`;
    return `<div class="mode-diff-h">${chip('Vida enemigos', lv.hp)}${chip('Daño enemigos', lv.dmg)}${chip('Aparición', lv.rate)}${chip('Vida jefes', lv.bossHp)}</div>`;
  }

  function render() {
    const R = G.Mode.best, day = G.Mode.daily(), mine = G.Mode.dailyRec(day.date);
    const p = G.DEX_BY[day.dex], name = p ? `<span translate="no">${esc(p.name)}</span>` : '?';
    const prize = mine.paid ? G.T('Premio de hoy conseguido')
      : G.I18n.f('Premio: +{x} monedas si aguantas 10 min', G.Mode.PRIZE);
    const D = G.Difficulty, dn = D ? D.saved() : 'normal';
    const diff = D ? `<div class="mode-diff" role="radiogroup" aria-label="${esc(G.T('Elige la dificultad'))}">
      <div class="mode-diff-row" data-nav-row data-nav-cols="3">${D.IDS.map(id => `<button class="btn diff-opt${id === dn ? ' on' : ''}" type="button" role="radio"
        aria-checked="${id === dn}" data-d="${id}" data-sfx="click" style="--dc:${D.LV[id].col}"><b>${esc(G.T(D.LV[id].name))}</b></button>`).join('')}</div>
      <small class="mode-diff-d">${esc(G.T(D.LV[dn].d))} · ${esc(G.T(D.LV[dn].r))}</small>${hardness(D.LV[dn])}</div>` : '';
    $('mode-list').innerHTML = diff + [
      row('normal', 'ball', 't-blue', G.T('Normal'), [G.T('Tu compañero y tus Mejoras. A los 30 min llega Arceus.')]),
      row('endless', 'clock', 't-purple', G.T('Sin fin'), [G.T('Sin Sentencia ni topes: la dificultad no deja de subir y tus pasivas, tampoco. ¿Cuánto aguantas?'),
        R.endless && R.endless.t ? G.I18n.f('Tu récord: {x}', G.U.mmss(R.endless.t)) : G.T('Aún sin récord')]),
      row('daily', 'medal3', 't-gold', G.T('Desafío del día'), [
        G.I18n.f('Hoy, para todos: {x}', name) + ' · ' + esc(G.T(day.twist.name)) + ' (' + esc(G.T(day.twist.desc)) + ')',
        { opt: G.T('Mismo mapa y misma suerte. Sin Mejoras, siempre en Normal.') },     // (en pantallas bajas no sale: ver style.css)
        (mine.t ? G.I18n.f('Tu mejor marca de hoy: {x}', G.U.mmss(mine.t)) + ' · ' : '') + prize])
    ].join('');
  }

  /** Abre la ventana; al elegir, then(). */
  function open(then) {
    init();
    go = then || (() => G.Flow.play());
    render();
    $('scr-mode').classList.remove('hidden');
    G.Audio.sfx('click');
    // (Con mando o teclado, el cursor en el modo que elegiste la última vez.)
    const b = $('mode-list').querySelector('.mode-opt.on') || $('mode-list').querySelector('.mode-opt');
    if (b) requestAnimationFrame(() => { try { b.focus({ preventScroll: true }); } catch (e) { /* nada */ } });
  }
  function close() { $('scr-mode').classList.add('hidden'); go = null; }

  /** ¿Se acaba de elegir el modo (y ahora toca el botón de Jugar de siempre)? Una vez: luego se vuelve a preguntar. */
  function take() { const ok = armedAt && performance.now() - armedAt < 20000; armedAt = 0; return !!ok; }

  return { open, close, take, get isOpen() { return isOpen(); } };
})();
