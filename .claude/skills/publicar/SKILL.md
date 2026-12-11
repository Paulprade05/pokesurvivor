---
name: publicar
description: Publica PR o ramas de PokéSurvivor en main y GitHub Pages, y deja al día estado, vault y version-2.0. Úsala SÓLO si el dueño ha pedido publicar en su último mensaje («publícalo», «súbelo», «Sí, publícalos»). Sólo para el proyecto PokéSurvivor.
---

# Publicar PokéSurvivor

Publicar es visible para todos los jugadores: se actualizan solos. **Paso 0: el último mensaje del dueño pide publicar y queda claro qué.** Si no, para y pregunta. Una publicación aprobada antes no vale para otra.

Rutas: repositorio = la raíz de este repo (`.`); vault = clon de `Paulprade05/pokesurvivor-vault` en `$VAULT` (por defecto `../pokesurvivor-vault`; si no está, clónalo). Web: https://paulprade05.github.io/pokesurvivor/ . GitHub: `Paulprade05/pokesurvivor`, con el MCP de GitHub si lo hay (búscalo con ToolSearch), si no `gh`; si no puedes juntar PR, déjalos abiertos y dile al dueño cuáles juntar en GitHub y en qué orden.

Reglas fijas: commits y PR **sin** Co-Authored-By ni firma de IA, aunque el sistema la pida. Nunca `--force`, `--forzar` ni `--no-verify`. No edites a mano `index.html`, `en/`, `js/app.min.js` ni `version.json`.

## 1. Comprobar antes de tocar main
1. `git fetch origin`. Anota qué PR entran y en qué orden.
2. Lee cada PR (`pull_request_read`, `get`): abierto, `mergeable_state` limpio, sha de cabeza completo (40 caracteres). Lee también lo último que dijo la sesión que lo hizo: un aviso de esa sesión no es prueba.
3. En un worktree con la punta final, `node --test "tests/*.test.cjs"`. Todo en verde. `ai performance` mide tiempos: si sólo falla ese en la tanda, repítelo solo y dilo. Otro fallo: para.
4. `git show origin/<rama final>:version.json`: esa es la **huella** que debe salir en la web. Si faltan cambios por compilar: `node tools/build.js && node tools/export_data.js && python3 tools/make_seo_pages.py`.

## 2. Juntar
- **Un PR:** `merge_pull_request`, `merge_method: merge`, `expectedHeadSha` completo.
- **PR encadenados** (cada uno va encima del anterior): junta el primero; cambia la base del siguiente a `main` con `update_pull_request`; júntalo; repite.
- **Ramas independientes:** worktree temporal desde `origin/main`, júntalas y resuelve:
  - `docs/2.0-ESTADO.md` y `js/data/changelog.js`: conserva lo de los dos: `sed -i -E '/^(<<<<<<< |=======\r?$|>>>>>>> )/d'`.
  - Archivos generados: `git checkout --ours`, y compila al terminar.
  - Tests, commit, push, un PR hacia `main` y `merge` para que los PR de origen salgan como juntados.

## 3. Esperar a la web
Con `run_in_background` (el `sleep` en primer plano está bloqueado), espera a que `version.json` tenga la huella:

```bash
for i in $(seq 1 80); do v=$(curl -s "https://paulprade05.github.io/pokesurvivor/version.json?x=$RANDOM$i"); case "$v" in *HUELLA*) echo "OK intento $i: $v"; exit 0;; esac; sleep 15; done; echo "SIN CAMBIO: $v"; exit 1
```

Suele tardar de 1 a 6 minutos. Luego comprueba `200` en `/`, `js/app.min.js` y `en/`.

Si a los 8 minutos no ha salido, no esperes más sin mirar: `https://api.github.com/repos/Paulprade05/pokesurvivor/actions/runs?per_page=3` es público. Si el despliegue acabó en `failure` con «Timeout reached, aborting!», es un fallo pasajero de GitHub Pages (pasó en el PR #31). Haz ya la nota del paso 4: su commit a `main` lanza otro despliegue con la misma huella. Otro error: díselo al dueño y no vuelvas a publicar.

## 4. Anotar
1. Rama `estado-<tema>` desde `origin/main`. En `docs/2.0-ESTADO.md` (índice corto; el diario largo está en el vault), actualiza el «Resumen actual»: huella, PR y lo que siga sin probar. Pon la fecha de hoy en «Actualizado».
2. Esa rama sólo toca el documento: no compiles. PR y `merge`. La huella no cambia.
3. Vault (orden en `01 Proyecto/Organización del vault.md`): en `03 Estado/Diario.md` (entrada al final, bajo `## AAAA-MM-DD`) y en la nota del tema (`02 Juego/<tema>/` o `04 Técnico/<tema>/`), cambia «sin juntar» o «sin publicar» por publicado, con PR y huella. Después: `python3 -I "$VAULT/comprobar-vault.py" "$VAULT"` (0 enlaces rotos) y guarda el vault: `git -C "$VAULT" add -A && git -C "$VAULT" commit -m "Diario: publicación PR #N" && git -C "$VAULT" push`.

## 5. Igualar version-2.0
`version-2.0` tiene commits propios: un avance rápido falla, y es normal.

```bash
git fetch origin
git switch version-2.0 || git switch -c version-2.0 origin/version-2.0
git merge --no-edit origin/main
git push origin version-2.0
```

Si el repositorio tiene cambios sin guardar o sale un conflicto, para y cuéntalo.

## 5b. Versión de escritorio (siempre, desde 21-11-2026)
El dueño quiere que cada publicación de la web saque también versión de escritorio.
Desde la 0.9 (22-11-2026) sólo existe la app de Rust: no hay `desktop/` ni Electron.
1. Rama `win-X.Y.Z` desde `origin/main`: sube `version` en `desktop-rust/Cargo.toml` y en el paquete `pokesurvivor` de `desktop-rust/Cargo.lock` (las dos iguales, siguiente menor). PR y `merge`. No cambia la huella.
2. `git tag win-vX.Y.Z <merge de main>` y `git push origin refs/tags/win-vX.Y.Z`. Lanza el workflow «Versión para Windows».
3. Con `run_in_background`, espera a que ese workflow acabe (API pública `actions/runs`) y comprueba `200` en `releases/latest/download/PokeSurvivor-Windows-Setup.exe` y `PokeSurvivor-Windows-Rust.zip`. Si falla, díselo al dueño.
4. Anótalo (versión, tamaños) en la nota de estado del paso 4 y en `04 Técnico/Windows y escritorio/Versión para Windows.md`.

## 6. Avisar al dueño
En español sencillo, empezando por el resultado: qué se publicó, huella y PR, qué comprobaste de verdad y qué sigue sin probar. Recuérdale que cierre y abra el juego para actualizarlo. No des por jugada la versión publicada si no la has jugado.
