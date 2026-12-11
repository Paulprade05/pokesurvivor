// La curva de la horda del nativo (tools/export_nativo.cjs) copia fórmulas privadas de js/systems/spawner.js.
// Si alguien cambia esas líneas en spawner.js, este test avisa de que hay que cambiarlas también en el exportador.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs'), path = require('path');
const ROOT = path.join(__dirname, '..');
const spawner = fs.readFileSync(path.join(ROOT, 'js/systems/spawner.js'), 'utf8');
const exporter = fs.readFileSync(path.join(ROOT, 'tools/export_nativo.cjs'), 'utf8');

test('nativo: las fórmulas copiadas de spawner.js siguen iguales', () => {
  for (const s of [
    'const CAP = 64, CAP_LATE = 78',
    'const CAP_EARLY = 50;',
    'const CAP_START = 28;',
    'const DENSITY = 0.24, DMG_K = 2.4;',
    'const hpK = t => 3.3 + Math.min(1.7, eff(t) / 210);',
    'const lateHp = t => 1 + 0.8 * lateR(t);',
    'const LATE_KNEE = 1200, LATE_DMG2 = 0.15;',
    'return (1.6 + t * 0.028 + Math.pow(t / 60, 1.6) * 0.5) * DENSITY;',
    "scaled(G.Enemies.scale(t), n * hpK(t) * lateHp(t) * G.Enemies.earlyHp(t) *",
    'e.dmg *= DMG_K * lateDmg(t) * G.Enemies.earlyK(t)',
  ]) assert.ok(spawner.includes(s), 'spawner.js ya no tiene: ' + s + ' (cambia también tools/export_nativo.cjs)');
  assert.ok(exporter.includes('DENSITY = 0.24, DMG_K = 2.4'));
});

// nativo/src/director.rs copia las tablas y constantes de js/systems/director.js.
test('nativo: el director copiado sigue igual que director.js', () => {
  const dir = fs.readFileSync(path.join(ROOT, 'js/systems/director.js'), 'utf8');
  for (const s of [
    'const TTK_T = [[0, 0.5], [300, 0.9], [600, 1.3], [1200, 1.9], [1800, 2.4]];',
    'const HP_MAX = [[0, 1], [180, 1], [300, 1.2], [600, 1.8], [1200, 2.6], [1800, 3.5]];',
    'const LV_REF = [[0, 1], [300, 10], [600, 20], [900, 30], [1200, 38], [1800, 57]];',
    'const LV_HP = 0.03, LV_DMG = 0.02, LV_DMG_MAX = 1.15;',
    'const DMG_MAX = [[180, 1], [600, 1.1], [1200, 1.2], [1800, 1.2]];',
    'const HP_UP = 1.03;',
    'const DMG_UP = 1.02, TAU = 20, STEP = 2, MIN_KILLS = 8, DANGER_HP = 0.3, FALL_T = 25, COMFY = 0.8, DMG_FROM = 180;',
    'hpPart: () => Math.pow(H(), 0.6),',
    'defK: () => Math.pow(H(), -0.4),',
  ]) assert.ok(dir.includes(s), 'director.js ya no tiene: ' + s + ' (cambia también nativo/src/director.rs)');
});

// nativo/src/sim.rs copia los estados de js/entities/enemy.js.
test('nativo: los estados copiados siguen igual que enemy.js', () => {
  const en = fs.readFileSync(path.join(ROOT, 'js/entities/enemy.js'), 'utf8');
  for (const s of [
    'this.burn = Math.min(8, this.burn + stacks); this.burnT = 3;',
    'this.poison = Math.min(8, this.poison + stacks); this.poisonT = 4;',
    "this.burnTick = 0.5; this.hurt(1.6 * this.burn * (1 + pl.level * 0.06)",
    'const PCT_REF = 60000, PSN_BOSS = 0.25;',
  ]) assert.ok(en.includes(s), 'enemy.js ya no tiene: ' + s + ' (cambia también nativo/src/sim.rs)');
});
