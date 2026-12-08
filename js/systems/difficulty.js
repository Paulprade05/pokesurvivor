/* ============ difficulty.js — dificultad elegida antes de cada partida (v15, bloque Z, 08-12-2026) ============
 * Lo pidió el dueño: elegir fácil, normal o difícil antes de cada partida, con premios acordes. Normal es el juego de
 *   siempre (todo ×1): el bot y las medidas de antes siguen valiendo.
 *
 * Se elige al pulsar Jugar (el portal de la aldea o el botón del menú clásico) en una ventanita (pick); la última elegida
 *   se recuerda en este dispositivo (G.Settings 'diff') y sale marcada. «Jugar otra vez» del resumen repite la misma.
 *   G.Flow.play() no pregunta: usa la guardada (el bot la pone con --dificultad).
 *
 * Lo que hace (LV): a los enemigos normales vida (hp), daño (dmg) y aparición (rate, el goteo; el tope a la vez no
 *   cambia); a los jefes vida (bossHp, encima de su techo por tu fuerza) y daño. Como la maldición, va aparte del
 *   director: e.curseK la incluye, así que el director no la compensa bajando o subiendo su vida.
 * Premios: monedas de la partida (coin, pl.coinMul: también las de Kecleon y las que te llevas) y experiencia (xp, pl.xpMul).
 * Ranking: en fácil no se sube la marca (sería injusto con los demás). Normal y difícil, igual que siempre.
 *
 * Cooperativo: la elige el anfitrión al pulsar Empezar y viaja en el arranque (cfg.diff). Los enemigos los crea él, así
 *   que su vida y daño ya viajan ('ne'); los premios, cada uno los suyos en su ordenador.
 * Registro: G.Reg guarda diff en cada partida.
 */
G.Difficulty = (() => {
  const LV = {
    easy:   { hp: 0.7,  dmg: 0.6,  rate: 0.85, bossHp: 0.75, coin: 0.6, xp: 1,    col: '#5fd36a', name: 'Fácil',
              d: 'Enemigos con menos vida y daño, y salen menos.', r: '×0,6 monedas · No cuenta para el ranking' },
    normal: { hp: 1,    dmg: 1,    rate: 1,    bossHp: 1,    coin: 1,   xp: 1,    col: '#ffd23f', name: 'Normal',
              d: 'El juego de siempre.', r: 'Monedas normales · Cuenta para el ranking' },
    hard:   { hp: 1.35, dmg: 1.3,  rate: 1.15, bossHp: 1.3,  coin: 1.6, xp: 1.1,  col: '#ff5a4f', name: 'Difícil',
              d: 'Enemigos con más vida y daño, y salen más.', r: '×1,6 monedas · +10 % de experiencia · Cuenta para el ranking' }
  };
  const IDS = ['easy', 'normal', 'hard'];
  let cur = 'normal', armed = false;

  const valid = id => IDS.includes(id) ? id : 'normal';
  /** La guardada en este dispositivo (la que sale marcada y la que usa G.Flow.play). */
  const saved = () => valid(G.Settings.get('diff'));
  const L = () => LV[cur];

  /** Al empezar la partida (game.js startRun): la del grupo (cfg.diff) o la guardada; los premios a tu jugador. */
  function begin(pl, coopDiff) {
    cur = coopDiff !== undefined && coopDiff !== null ? valid(coopDiff) : saved();
    if (!pl) return;
    pl.coinMul = (pl.coinMul || 1) * L().coin;
    pl.xpMul = (pl.xpMul || 1) * L().xp;
    pl.diff = cur;
  }

  /**
   * La ventana de elegir: tres botones (el último elegido, con el foco). → Promise<id | null> (null: cancelada).
   * Guarda la elegida en los ajustes de este dispositivo.
   */
  function pick() {
    return new Promise(done => {
      if (document.getElementById('scr-diff')) { done(null); return; }
      const now = saved();
      const el = document.createElement('section');
      el.id = 'scr-diff';
      el.className = 'scr dim modal ask-scr diff-scr';
      el.setAttribute('role', 'dialog');
      el.setAttribute('aria-modal', 'true');
      el.setAttribute('aria-labelledby', 'diff-title');
      el.innerHTML = `<div class="box mcard" data-nav data-nav-cols="1">
        <h3 id="diff-title" class="mcard-txt"></h3>
        <div class="mcard-acts diff-list">${IDS.map(id => `<button class="btn block diff-opt${id === now ? ' on' : ''}" type="button" data-d="${id}"
          style="--dc:${LV[id].col}"><b></b><span class="diff-d"></span><small class="diff-r"></small></button>`).join('')}
          <button class="btn ghost block" type="button" data-a="no" data-back></button>
        </div><footer class="fs-bar" data-auto aria-hidden="true"></footer></div>`;
      el.querySelector('#diff-title').textContent = G.T('Elige la dificultad');
      for (const b of el.querySelectorAll('[data-d]')) {
        const v = LV[b.dataset.d];
        b.querySelector('b').textContent = G.T(v.name);
        b.querySelector('.diff-d').textContent = G.T(v.d);
        b.querySelector('.diff-r').textContent = G.T(v.r);
        b.dataset.sfx = 'confirm';
        b.onclick = () => { G.Settings.set('diff', b.dataset.d); end(b.dataset.d); };
      }
      el.querySelector('[data-a=no]').textContent = G.T('Cancelar');
      document.body.appendChild(el);
      const onKey = e => { if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); end(null); } };
      const end = v => { removeEventListener('keydown', onKey, true); el.remove(); done(v); };
      addEventListener('keydown', onKey, true);
      el.querySelector('[data-a=no]').onclick = () => end(null);
      el.addEventListener('click', e => { if (e.target === el) end(null); });
      setTimeout(() => { const b = el.querySelector('.diff-opt.on'); if (b) b.focus({ preventScroll: true }); }, 50);
    });
  }

  /** Jugar (menú y aldea): pregunta y luego go(). Si ya se eligió en la aldea antes del portal (arm), no repite. */
  function play(go) {
    if (armed) { armed = false; go(); return; }
    pick().then(d => { if (d) go(); });
  }

  return {
    LV, IDS, begin, pick, saved, play,
    arm: () => { armed = true; },
    id: () => cur,
    name: () => G.T(L().name),
    col: () => L().col,
    hp: () => L().hp,
    dmg: () => L().dmg,
    rate: () => L().rate,
    bossHp: () => L().bossHp,
    /** ¿Sube al ranking? (en fácil, no) */
    ranked: () => cur !== 'easy'
  };
})();
