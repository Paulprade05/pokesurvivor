// Lista de archivos de la app para «actualizar sólo lo que cambia» (src/parche.rs, 28-11-2026).
// Va en cada release como PokeSurvivor-Archivos.json: todos los archivos de dist/PokeSurvivor/
// (PokeSurvivor.exe y www/…) con su SHA-256 y su tamaño, y el commit del que sale el juego. La app baja
// el programa de la release y el juego del repositorio en ese commit (raw.githubusercontent.com), así que
// aquí se comprueba que cada archivo de www/ es idéntico al de git en ese commit (si no, p. ej. por los
// finales de línea al sacar el repositorio, la app no podría actualizarse y se para la release).
//
//   node manifiesto.cjs                     → dist/PokeSurvivor-Archivos.json (después de empaquetar.cjs)
//   node manifiesto.cjs <carpeta> <salida> --version=X.Y.Z --commit=<40 hex> --sin-git   (sólo pruebas)
'use strict';
const { execFileSync } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const RAIZ = path.resolve(__dirname, '..');
const args = process.argv.slice(2);
const opcion = k => (args.find(a => a.startsWith(k + '=')) || '').slice(k.length + 1);
const [CARPETA = path.join(__dirname, 'dist', 'PokeSurvivor'), SALIDA = path.join(__dirname, 'dist', 'PokeSurvivor-Archivos.json')] =
  args.filter(a => !a.startsWith('--')).map(a => path.resolve(a));
const SIN_GIT = args.includes('--sin-git');
const git = (...a) => execFileSync('git', a, { cwd: RAIZ, maxBuffer: 256 << 20 });

const version = opcion('--version') || fs.readFileSync(path.join(__dirname, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
const commit = opcion('--commit') || git('rev-parse', 'HEAD').toString().trim();
if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error('commit no válido: ' + commit);
if (process.env.GITHUB_SHA && !opcion('--commit') && process.env.GITHUB_SHA !== commit) throw new Error(`HEAD ${commit} no es GITHUB_SHA ${process.env.GITHUB_SHA}`);

const archivos = [];
(function recorrer(dir, rel) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const r = rel ? rel + '/' + e.name : e.name;
    if (e.isDirectory()) recorrer(path.join(dir, e.name), r);
    else archivos.push(r);
  }
})(CARPETA, '');
archivos.sort();
if (!archivos.includes('PokeSurvivor.exe') || !archivos.includes('www/index.html')) throw new Error('falta PokeSurvivor.exe o www/index.html en ' + CARPETA);
const raros = archivos.filter(r => r !== 'PokeSurvivor.exe' && !r.startsWith('www/'));
if (raros.length) throw new Error('archivos fuera de www/: ' + raros.join(', '));

// Los blobs de git en ese commit (SHA-1 de «blob <tamaño>\0<contenido>»).
const enGit = new Map();
if (!SIN_GIT) {
  for (const l of git('ls-tree', '-r', '-z', commit).toString('utf8').split('\0').filter(Boolean)) {
    const [info, ruta] = l.split('\t');
    enGit.set(ruta, info.split(' ')[2]);
  }
}
const blob = d => crypto.createHash('sha1').update(`blob ${d.length}\0`).update(d).digest('hex');

const malos = [];
const lista = archivos.map(r => {
  const d = fs.readFileSync(path.join(CARPETA, ...r.split('/')));
  if (!SIN_GIT && r.startsWith('www/') && !r.startsWith('www/firebasejs/')) {
    const g = enGit.get(r.slice(4));
    if (g !== blob(d)) malos.push(r + (g ? ' (distinto de git)' : ' (no está en git)'));
  }
  return [r, crypto.createHash('sha256').update(d).digest('hex'), d.length];
});
if (malos.length) {
  console.error(`${malos.length} archivos de www/ no son los de git en ${commit} (¿core.autocrlf?):\n  ` + malos.slice(0, 20).join('\n  '));
  process.exit(1);
}
let juego = '';
try { juego = JSON.parse(fs.readFileSync(path.join(CARPETA, 'www', 'version.json'), 'utf8')).v || ''; } catch (e) { /* sin huella */ }
fs.writeFileSync(SALIDA, JSON.stringify({ version, commit, juego, archivos: lista }));
const mb = lista.reduce((s, a) => s + a[2], 0) / 1048576;
console.log(`Lista de archivos ${version} (juego ${juego}, commit ${commit.slice(0, 10)}): ${lista.length} archivos, ${mb.toFixed(1)} MB → ${SALIDA} (${(fs.statSync(SALIDA).size / 1048576).toFixed(2)} MB)`);
