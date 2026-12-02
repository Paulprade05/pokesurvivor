// Prueba de punta a punta de «actualizar sólo lo que cambia» (src/parche.rs) sin publicar nada y sin tocar el
// juego del jugador:
//   1. Instala la versión A (instalador de prueba, otro AppId) en una carpeta temporal, con %APPDATA% y perfil de prueba.
//   2. Hace la B a partir de la A: otro PokeSurvivor.exe (otra versión), js/app.min.js y version.json cambiados,
//      un archivo nuevo, uno que sobra en la A y css/style.css con finales de línea LF (como en git) que no debe bajarse.
//   3. Un servidor en 127.0.0.1 hace de GitHub: la release B con su PokeSurvivor-Archivos.json (manifiesto.cjs), el
//      programa suelto y un instalador que no se debe usar; y el «repositorio» con los archivos de la B.
//   4. Primero con un archivo estropeado en el servidor: avisa, no cambia nada y el juego sigue.
//   5. Luego bien: «Actualizar ahora» → baja sólo lo que cambia, se cierra, lo pone en su sitio y se vuelve a abrir
//      ya en la B, con la partida, la versión nueva en «Aplicaciones instaladas» y sin restos. Al final desinstala.
//
//   node probar-parche.cjs <instalador A> <PokeSurvivor.exe B> <versión B>
//
// El instalador de prueba se hace con prueba-instalador.cjs. playwright-core: PLAYWRIGHT_CORE=<carpeta node_modules>.
'use strict';
const path = require('path');
const PW = process.env.PLAYWRIGHT_CORE;
const { chromium } = require(PW ? path.resolve(/playwright-core$/.test(PW) ? PW : path.join(PW, 'playwright-core')) : 'playwright-core');
const { spawn, execFileSync } = require('child_process');
const http = require('http');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');

const [SETUP_A, EXE_B, VERSION_B] = process.argv.slice(2);
if (!SETUP_A || !EXE_B || !/^\d+\.\d+\.\d+$/.test(VERSION_B || '')) {
  console.error('Uso: node probar-parche.cjs <instalador A> <PokeSurvivor.exe B> <versión B>');
  process.exit(2);
}
const CAPTURAS = path.join(__dirname, 'target', 'capturas-parche');
const espera = ms => new Promise(r => setTimeout(r, ms));
const resultados = [];
const ok = (nombre, bien, detalle = '') => { resultados.push({ nombre, bien: !!bien, detalle }); console.log(`${bien ? 'OK  ' : 'MAL '} ${nombre}${detalle ? ' — ' + detalle : ''}`); };
const ps = cmd => execFileSync('powershell', ['-NoProfile', '-Command', cmd], { encoding: 'utf8' }).trim();
const versionDe = exe => ps(`(Get-Item '${exe}').VersionInfo.ProductVersion`);
const procesosEn = exe => ps(`@(Get-Process PokeSurvivor -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq '${exe}' } | ForEach-Object Id) -join ','`).split(',').filter(Boolean).map(Number);
const sha = d => crypto.createHash('sha256').update(d).digest('hex');
const COMMIT = 'c0ffee0000000000000000000000000000000b0b';
const ETIQUETA = 'win-v' + VERSION_B;

function servidor(dirB, manifiesto) {
  const exe = fs.readFileSync(path.join(dirB, 'PokeSurvivor.exe'));
  const lista = fs.readFileSync(manifiesto);
  const setup = Buffer.from('no se debe bajar');
  const estado = { pedidos: [], malo: false };
  const asset = (name, d) => ({ name, size: d.length, digest: 'sha256:' + sha(d), browser_download_url: 'https://no-se-usa.example/' + name });
  const s = http.createServer((q, r) => {
    estado.pedidos.push(q.url);
    const enviar = d => { r.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': d.length }); r.end(d); };
    const dl = `/Paulprade05/pokesurvivor/releases/download/${ETIQUETA}/`;
    const raw = `/raw/Paulprade05/pokesurvivor/${COMMIT}/`;
    if (q.url === '/repos/Paulprade05/pokesurvivor/releases/latest') {
      r.writeHead(200, { 'Content-Type': 'application/json' });
      r.end(JSON.stringify({ tag_name: ETIQUETA, draft: false, prerelease: false,
        assets: [asset('PokeSurvivor-Windows-Setup.exe', setup), asset('PokeSurvivor.exe', exe), asset('PokeSurvivor-Archivos.json', lista)] }));
    } else if (q.url === dl + 'PokeSurvivor.exe') enviar(exe);
    else if (q.url === dl + 'PokeSurvivor-Archivos.json') enviar(lista);
    else if (q.url === dl + 'PokeSurvivor-Windows-Setup.exe') enviar(setup);
    else if (q.url.startsWith(raw)) {
      const rel = decodeURIComponent(q.url.slice(raw.length));
      const f = path.join(dirB, 'www', ...rel.split('/'));
      if (rel.includes('..') || !fs.existsSync(f)) { r.writeHead(404); r.end(); return; }
      let d = fs.readFileSync(f);
      if (estado.malo && rel === 'js/app.min.js') d = Buffer.concat([d.subarray(0, d.length - 1), Buffer.from('X')]);
      enviar(d);
    } else { r.writeHead(404); r.end(); }
  });
  return new Promise(res => s.listen(0, '127.0.0.1', () => res({ s, estado, url: `http://127.0.0.1:${s.address().port}` })));
}

async function conectar(puerto, ms = 40000) {
  let browser;
  for (let t0 = Date.now(); !browser && Date.now() - t0 < ms;) { await espera(250); browser = await chromium.connectOverCDP(`http://127.0.0.1:${puerto}`).catch(() => null); }
  if (!browser) throw new Error('no abrió la depuración');
  let page;
  for (let i = 0; i < 100 && !page; i++) {
    page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().startsWith('http://127.0.0.1:39017/'));
    if (!page) await espera(100);
  }
  if (!page) throw new Error('no cargó el juego');
  await page.waitForSelector('#btn-guest', { state: 'visible', timeout: 90000 });
  return { browser, page };
}

async function pregunta(page, ms = 60000) {
  return page.waitForSelector('.ask-scr .mcard-txt', { timeout: ms }).then(e => e.innerText()).catch(() => '');
}

(async () => {
  fs.mkdirSync(CAPTURAS, { recursive: true });
  const raiz = fs.mkdtempSync(path.join(os.tmpdir(), 'ps-parche-'));
  const inst = path.join(raiz, 'PokeSurvivor'), appdata = path.join(raiz, 'appdata'), exe = path.join(inst, 'PokeSurvivor.exe');
  const perfil = path.join(appdata, 'PokeSurvivor');
  const dirB = path.join(raiz, 'B'), manifiesto = path.join(raiz, 'PokeSurvivor-Archivos.json');
  fs.mkdirSync(perfil, { recursive: true });
  const env = { ...process.env, APPDATA: appdata };
  let srv;
  try {
    // 1. La A, como un jugador (sólo para mí).
    execFileSync(SETUP_A, ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', `/DIR=${inst}`], { stdio: 'ignore' });
    const vA = versionDe(exe);
    ok('instalada la versión A', fs.existsSync(path.join(inst, 'unins000.exe')), `${vA} en ${inst}`);
    fs.writeFileSync(path.join(inst, 'www', 'sobra-en-la-a.txt'), 'la B ya no lo trae');

    // 2. La B.
    fs.cpSync(path.join(inst, 'www'), path.join(dirB, 'www'), { recursive: true });
    fs.copyFileSync(EXE_B, path.join(dirB, 'PokeSurvivor.exe'));
    fs.rmSync(path.join(dirB, 'www', 'sobra-en-la-a.txt'));
    fs.appendFileSync(path.join(dirB, 'www', 'js', 'app.min.js'), '\n// versión B de prueba\n');
    const vj = JSON.parse(fs.readFileSync(path.join(dirB, 'www', 'version.json'), 'utf8'));
    vj.v = 'pruebab001';
    fs.writeFileSync(path.join(dirB, 'www', 'version.json'), JSON.stringify(vj));
    fs.mkdirSync(path.join(dirB, 'www', 'assets', 'nuevo'), { recursive: true });
    fs.writeFileSync(path.join(dirB, 'www', 'assets', 'nuevo', 'nuevo en la b.txt'), 'nuevo en la B');
    const css = path.join(dirB, 'www', 'css', 'style.css');
    const cssA = fs.readFileSync(path.join(inst, 'www', 'css', 'style.css'));
    fs.writeFileSync(css, cssA.toString('latin1').replace(/\r\n/g, '\n'), 'latin1');
    ok('la A lleva css/style.css con CRLF y la B con LF (como en git)', cssA.includes('\r\n') && !fs.readFileSync(css).includes('\r'));
    execFileSync(process.execPath, [path.join(__dirname, 'manifiesto.cjs'), dirB, manifiesto, `--version=${VERSION_B}`, `--commit=${COMMIT}`, '--sin-git'], { stdio: 'inherit' });

    // 3-4. Servidor y archivo estropeado.
    srv = await servidor(dirB, manifiesto);
    const app = fs.readFileSync(path.join(inst, 'www', 'js', 'app.min.js'));
    const puerto = 39300 + Math.floor(Math.random() * 500);
    const args = ['--perfil=' + perfil, '--actualizaciones=' + srv.url, '--depuracion=' + puerto];
    srv.estado.malo = true;
    let a = spawn(exe, args, { stdio: 'ignore', env, detached: true });
    let c = await conectar(puerto);
    // La primera vez mira los ~19.000 archivos (SHA-256) en segundo plano: tarda.
    let t = Date.now();
    let txt = await pregunta(c.page, 240000);
    const tPregunta = ((Date.now() - t) / 1000).toFixed(0);
    await c.page.screenshot({ path: path.join(CAPTURAS, '1-pregunta.png') });
    if (!txt) console.log('pedidos:', srv.estado.pedidos.join(' '), '· modales:', await c.page.evaluate(() => [...document.querySelectorAll('.ask-scr, .scr.modal:not(.hidden)')].map(e => e.id || e.className).join(',')));
    ok('pregunta con «sólo lo que ha cambiado» y su tamaño', txt.includes(VERSION_B) && /Sólo se descarga lo que ha cambiado \(\d+(\.\d)? MB\)/.test(txt), tPregunta + ' s tras conectar · ' + txt.slice(0, 200));
    await c.page.click('.ask-scr [data-a=yes]');
    await espera(1500);
    txt = await pregunta(c.page);
    await c.page.screenshot({ path: path.join(CAPTURAS, '2-fallo.png') });
    ok('archivo estropeado: lo dice y el juego sigue abierto', /No se pudo actualizar/.test(txt) && /SHA-256/.test(txt) && a.exitCode === null, txt.slice(0, 200));
    ok('y no ha cambiado nada', fs.readFileSync(path.join(inst, 'www', 'js', 'app.min.js')).equals(app) && !fs.existsSync(path.join(inst, '.actualizacion'))
      && fs.existsSync(path.join(inst, 'www', 'sobra-en-la-a.txt')) && versionDe(exe) === vA);
    await c.page.click('.ask-scr [data-a=no]').catch(() => {});
    await c.page.evaluate(() => localStorage.setItem('ps.prueba-parche', 'sigue-aqui'));
    await c.browser.close().catch(() => {});
    execFileSync('taskkill', ['/PID', String(a.pid)], { stdio: 'ignore' });
    for (let i = 0; i < 80 && a.exitCode === null; i++) await espera(250);
    ok('la A se cierra guardando', a.exitCode !== null);
    await espera(2500);

    // 5. Bien.
    srv.estado.malo = false;
    srv.estado.pedidos.length = 0;
    a = spawn(exe, args, { stdio: 'ignore', env, detached: true });
    c = await conectar(puerto);
    t = Date.now();
    txt = await pregunta(c.page, 240000);
    ok('vuelve a preguntar al abrirla otra vez', txt.includes(VERSION_B), ((Date.now() - t) / 1000).toFixed(0) + ' s');
    await c.page.click('.ask-scr [data-a=yes]');
    let barra = '';
    for (let i = 0; i < 60 && !barra && a.exitCode === null; i++) {
      await espera(100);
      barra = await c.page.evaluate(() => { const d = document.querySelector('div[role=status]'); return d ? d.innerText : ''; }).catch(() => '');
    }
    const t0 = Date.now();
    while (a.exitCode === null && Date.now() - t0 < 60000) await espera(200);
    await c.browser.close().catch(() => {});
    ok('baja, guarda y se cierra sola', a.exitCode !== null, `${((Date.now() - t0) / 1000).toFixed(1)} s · barra: ${barra.replace(/\s+/g, ' ').slice(0, 90)}`);
    const pedidos = srv.estado.pedidos.filter(u => !u.startsWith('/repos/'));
    const raw = pedidos.filter(u => u.startsWith('/raw/')).map(u => decodeURIComponent(u.split(COMMIT + '/')[1])).sort();
    ok('sólo baja lo que cambia (programa, lista, app.min.js, version.json y el nuevo)',
      JSON.stringify(raw) === JSON.stringify(['assets/nuevo/nuevo en la b.txt', 'js/app.min.js', 'version.json'])
      && pedidos.some(u => u.endsWith('/PokeSurvivor.exe')) && pedidos.some(u => u.endsWith('/PokeSurvivor-Archivos.json'))
      && !pedidos.some(u => u.endsWith('Setup.exe')), pedidos.join(' '));

    // Se vuelve a abrir sola, ya en la B.
    let nuevos = [];
    const t1 = Date.now();
    while (!nuevos.length && Date.now() - t1 < 30000) { await espera(500); nuevos = procesosEn(exe); }
    ok('se vuelve a abrir sola', nuevos.length > 0, `${((Date.now() - t1) / 1000).toFixed(1)} s`);
    const vB = versionDe(exe);
    ok('el programa ya es la B', vB.startsWith(VERSION_B), vB);
    c = await conectar(puerto, 60000);
    const dentro = await c.page.evaluate(() => [window.pokeEscritorio.version, window.pokeEscritorio.juego, localStorage.getItem('ps.prueba-parche')]);
    await c.page.screenshot({ path: path.join(CAPTURAS, '3-ya-en-la-b.png') });
    ok('el juego dice ser la B y la partida sigue', dentro[0] === VERSION_B && dentro[1] === 'pruebab001' && dentro[2] === 'sigue-aqui', dentro.join(' · '));
    const igual = r => fs.readFileSync(path.join(inst, ...r.split('/'))).equals(fs.readFileSync(path.join(dirB, ...r.split('/'))));
    ok('archivos: nuevos en su sitio, fuera el que sobra, style.css sin tocar',
      igual('www/js/app.min.js') && igual('www/version.json') && igual('www/assets/nuevo/nuevo en la b.txt') && igual('PokeSurvivor.exe')
      && !fs.existsSync(path.join(inst, 'www', 'sobra-en-la-a.txt')) && fs.readFileSync(path.join(inst, 'www', 'css', 'style.css')).equals(cssA));
    let restos = true;
    for (let i = 0; i < 40 && restos; i++) { restos = ['.actualizacion', '.anterior'].some(d => fs.existsSync(path.join(inst, d))); if (restos) await espera(500); }
    ok('sin restos (.actualizacion, .anterior, el programa viejo)', !restos, fs.readdirSync(inst).join(', '));
    const entrada = ps(`@(Get-ChildItem 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall' | ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.InstallLocation -like '${inst}*' } | ForEach-Object DisplayVersion) -join ','`);
    ok('«Aplicaciones instaladas» dice la B', entrada === VERSION_B, entrada);
    await c.browser.close().catch(() => {});
    for (const pid of procesosEn(exe)) { try { execFileSync('taskkill', ['/PID', String(pid)], { stdio: 'ignore' }); } catch (e) { /* */ } }
    for (let i = 0; i < 80 && procesosEn(exe).length; i++) await espera(250);
    let disco = null;
    try { disco = JSON.parse(fs.readFileSync(path.join(perfil, 'guardado', 'partida.json'), 'utf8')); } catch (e) { /* */ }
    ok('la partida sigue en disco', disco && disco.datos['ps.prueba-parche'] === 'sigue-aqui');
  } catch (e) {
    ok('sin fallos', false, e.stack || e.message);
  } finally {
    if (srv) srv.s.close();
    for (const pid of procesosEn(exe)) { try { execFileSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore' }); } catch (e) { /* */ } }
    const un = path.join(inst, 'unins000.exe');
    if (fs.existsSync(un)) { try { execFileSync(un, ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'], { stdio: 'ignore' }); } catch (e) { /* */ } }
    await espera(4000);
    const queda = fs.existsSync(inst) ? fs.readdirSync(inst) : [];
    ok('desinstalada: fuera el programa y el juego (también lo nuevo); la partida de prueba sigue',
      !fs.existsSync(exe) && !fs.existsSync(path.join(inst, 'www')) && fs.existsSync(path.join(perfil, 'guardado', 'partida.json')), queda.join(', ') || 'carpeta borrada');
  }
  const mal = resultados.filter(r => !r.bien).length;
  console.log(mal ? `${mal} pruebas MAL` : `Todo bien (${resultados.length})`, '·', raiz);
  process.exit(mal ? 1 : 0);
})();
