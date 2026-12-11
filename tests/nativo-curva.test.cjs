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
