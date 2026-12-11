// Cooperativo: cambio de anfitrión (bloque 8, 11-12-2026). Si el anfitrión se va (o se le corta del todo), sigue el
// siguiente de la sala: sus copias de enemigos pasan a ser de verdad, crea la sala nueva y los demás se pasan a ella.
// Dentro de la grieta o en la Sentencia no se puede: acaba como antes.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

const MEMBERS = [{ uid: 'host', name: 'Hosty', dex: 25 }, { uid: 'ana', name: 'Ana', dex: 25 }, { uid: 'bob', name: 'Bob', dex: 25 }];

/** Un coop.js con red de juguete: `wire` reparte los mensajes entre todos al momento. */
function peer(uid, wire, clock, world) {
  const log = { said: [], opened: [], synced: null, promoted: null, adopted: null, lost: null, over: null };
  const G = {};
  let peerFn = null;
  G.Net = {
    uid, hostUid: 'host', slow: () => false, mode: () => 'direct',
    onPeer(fn) { peerFn = fn; },
    on(fn) { wire.recv[uid] = fn; },
    send(to, msg) { wire.q.push([uid, to, msg]); },
    toHost(msg) { wire.q.push([uid, G.Net.hostUid, msg]); },
    open(id, isHost, h) { log.opened.push([id, isHost, h]); G.Net.hostUid = h; },
    syncMembers(u, keep) { log.synced = [u, keep]; }
  };
  G.Player = class { constructor() { this.maxHp = 300; } };
  G.DEX_BY = { 25: { dex: 25 } }; G.baseStartOf = () => 'thundershock';
  G.Sprites = { preload() {} }; G.U = { dist2: () => 0, clamp: (v, a, b) => Math.min(b, Math.max(a, v)) };
  G.EnemyMgr = { all: () => [], get: () => null, promoteRemote(t, n) { log.promoted = [t, n]; } };
  G.Judgment = { netState: () => null, netApply() {}, get active() { return world.judgment; } };
  G.Rift = { get inArena() { return world.arena; } };
  G.Spawner = { say: t => log.said.push(t), adopt(t) { log.adopted = t; } };
  G.Projectiles = { clearOrbs() {} };
  G.Social = {
    me: { name: uid }, room: { id: 'r1', host: 'host' },
    async hostRoom(list) { G.Social.room = { id: 'r1-' + uid, host: uid, isHost: true }; log.hostList = list.map(x => x.uid); return G.Social.room.id; },
    async followRoom(h) { G.Social.room = { id: 'r1-' + h, host: h }; return true; },
    async roomAlive() { return world.roomAlive; },
    dropMember() {}
  };
  G.Flow = {};
  new Function('G', 'document', 'performance', source('js/net/coop.js'))(G, { addEventListener() {} }, { now: () => clock.t });
  const api = {
    team: () => ({ time: 300, level: 7, xp: 0, xpNext: 10, kills: 0, bosses: 0, coins: 0, t1: 0, t10: 0 }),
    choosing: () => false, inLevelUp: () => false,
    levelStart() {}, waiting() {}, resume() {}, syncTeam() {}, hold() {}, away() {},
    lost(m) { log.lost = m; }, over(d) { log.over = d; }, summary: () => ({ time: 300 })
  };
  const local = { x: 0, y: 0, moveAngle: 0, walking: false, hp: 1, maxHp: 1, magnet: 1, aim: 0, xpMul: 1, reviveT: 0, activeGroup: () => [] };
  G.Coop.begin({ host: 'host', members: MEMBERS }, local, api);
  return { C: G.Coop, G, log, local, peer: (u, mode) => peerFn(u, mode) };
}

function trio(world = { arena: false, judgment: false, roomAlive: true }) {
  const clock = { t: 1000 }, wire = { recv: {}, q: [] };
  const p = {};
  for (const m of MEMBERS) p[m.uid] = peer(m.uid, wire, clock, world);
  const flush = () => { while (wire.q.length) { const [from, to, msg] = wire.q.shift(); if (wire.recv[to]) wire.recv[to](from, JSON.parse(JSON.stringify(msg))); } };
  const run = (ms) => { for (let t = 0; t < ms; t += 70) { clock.t += 70; for (const u in p) p[u].C.tick(0.07); flush(); } };
  const settle = () => new Promise(r => setTimeout(r, 0));
  return { p, run, flush, settle, world, wire };
}

test('el anfitrión se va: el siguiente de la sala pasa a ser el anfitrión y los demás le siguen', async () => {
  const { p, run, flush, settle } = trio();
  run(300);
  p.host.C.leave();
  flush();
  await settle(); await settle();
  assert.equal(p.ana.C.isHost, true, 'Ana (la siguiente) manda');
  assert.equal(p.ana.local.coopHost, true);
  assert.deepEqual(p.ana.log.promoted, [300, 2], 'sus copias de enemigos pasan a ser de verdad, con 2 jugadores');
  assert.equal(p.ana.log.adopted, 300, 'los jefes ya pasados no vuelven a salir');
  assert.deepEqual(p.ana.log.hostList.sort(), ['ana', 'bob']);
  assert.deepEqual(p.ana.log.opened.at(-1), ['r1-ana', true, 'ana']);
  assert.deepEqual(p.ana.log.synced, [['ana', 'bob'], true]);
  assert.equal(p.bob.C.isHost, false);
  assert.deepEqual(p.bob.log.opened.at(-1), ['r1-ana', false, 'ana'], 'Bob se conecta a Ana');
  assert.equal(p.bob.log.over, null, 'a nadie se le acaba la partida');
  assert.equal(p.ana.log.over, null);
  assert.ok(p.bob.log.said.some(s => /Hosty se ha ido: Ana es el anfitrión/.test(s)));
  assert.ok(p.ana.log.said.some(s => /ahora eres el anfitrión/.test(s)));
});

test('con el nuevo anfitrión la partida sigue: Bob recibe sus envíos y Ana los de Bob', async () => {
  const { p, run, flush, settle } = trio();
  run(300);
  p.host.C.leave(); flush();
  await settle(); await settle();
  delete p.host;                                     // (el viejo ya no juega)
  run(500);
  const bob = p.ana.C.mate('bob');
  assert.equal(bob.seen, true, 'Ana oye a Bob');
  assert.equal(p.ana.C.mate('host').connected, false, 'el viejo anfitrión fuera');
});

test('se corta el anfitrión y su sala ya no existe: no se espera los 45 s, sigue el siguiente que él veía', async () => {
  const world = { arena: false, judgment: false, roomAlive: false };
  const { p, run, settle } = trio(world);
  run(300);
  const realSet = global.setTimeout;
  // El sondeo de la sala va a los 5 s: aquí, al momento.
  global.setTimeout = (fn, ms) => realSet(fn, ms >= 5000 && ms < 45000 ? 0 : ms);
  try {
    p.ana.peer('host', 'failed'); p.bob.peer('host', 'failed');
    for (let i = 0; i < 6; i++) await new Promise(r => realSet(r, 1));
  } finally { global.setTimeout = realSet; }
  assert.equal(p.ana.C.isHost, true);
  assert.deepEqual(p.bob.log.opened.at(-1), ['r1-ana', false, 'ana']);
  assert.equal(p.bob.log.lost, null);
});

test('en la grieta (o la Sentencia) no se puede: acaba para todos como antes', async () => {
  const { p, run, flush, settle, world } = trio();
  run(300);
  world.arena = true;
  p.host.C.leave(); flush();
  await settle();
  assert.equal(p.ana.log.over && p.ana.log.over.why, 'host');
  assert.equal(p.ana.C.active, false);
  assert.equal(p.bob.C.active, false);
});

test('el canal con el anfitrión se cierra de golpe: sigue el primero de la sala', async () => {
  const { p, run, settle } = trio();
  run(300);
  p.ana.peer('host', 'closed');
  await settle(); await settle();
  assert.equal(p.ana.C.isHost, true);
});

test('textos nuevos en inglés y el aviso de red para el invitado', () => {
  const en = source('js/data/lang-en.js');
  for (const k of ['{x} se ha ido: ahora eres el anfitrión', '{x} se ha ido: {x} es el anfitrión', 'Sin conexión directa (reintentando…)',
                   'Tu red (o la del anfitrión) no permite conexión directa.', 'Tu red (o la de {name}) no permite conexión directa.'])
    assert.ok(en.includes("'" + k + "'"), k);
  assert.match(source('js/ui/social-ui.js'), /meFailed = !room\.isHost && G\.Net\.mode\(room\.host\) === 'failed'/);
});
