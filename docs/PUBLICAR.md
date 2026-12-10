# Publicar el juego gratis en GitHub Pages

> **Estado:** vigente · **Contenido de:** 2026-12-10 · **Revisado:** 2026-12-10. Cómo publicar; la skill `publicar` manda.

> **Cómo se publica hoy (10-12-2026).** Se edita `dev.html` y `js/`; se compila con
> `node tools/build.js && node tools/export_data.js && python3 tools/make_seo_pages.py`
> (genera `index.html`, `js/app.min.js`, `en/` y **`version.json`**, la huella de la
> versión); se hace commit y push a `main` sólo cuando el dueño lo pide (skill `publicar`).
> Los jugadores pasan solos a la versión nueva (`js/core/updater.js`). Cada publicación
> saca también versión de escritorio (`win-vX.Y.Z`, ver `desktop-rust/LEEME.md`). Lo de
> abajo es la configuración inicial, que ya está hecha.

El juego es una web estática: GitHub Pages la sirve gratis en
`https://paulprade05.github.io/pokesurvivor/`.

## 1. Crear el repositorio (una vez)

1. Entra en <https://github.com/new> con la cuenta del dueño (aquí, **Paulprade05**).
2. Nombre: `pokesurvivor` · **Public** · **sin** README, .gitignore ni licencia
   (ya vienen en el proyecto).
3. Crear repositorio.

## 2. Subir el proyecto

Desde la carpeta del proyecto (el repositorio local ya está creado y con el
primer commit hecho):

```
git remote add origin https://github.com/Paulprade05/pokesurvivor.git
git push -u origin main
```

La primera vez se abre una ventana para iniciar sesión en GitHub.
Son unos 75 MB, puede tardar unos minutos.

## 3. Activar GitHub Pages

En el repositorio: **Settings → Pages** →
*Source*: **Deploy from a branch** → *Branch*: **main**, carpeta **/ (root)** → **Save**.

En uno o dos minutos estará en <https://paulprade05.github.io/pokesurvivor/>.

## 4. Conectar con Firebase

Si ya seguiste [FIREBASE.md](FIREBASE.md), añade `paulprade05.github.io` a los
**dominios autorizados** de Authentication (paso 5) y sube el
`firebase-config.js` rellenado:

```
git add js/core/firebase-config.js
git commit -m "Conectar con Firebase"
git push
```

## 5. Que salga en Google

1. <https://search.google.com/search-console> → **Añadir propiedad** →
   *Prefijo de la URL* → `https://paulprade05.github.io/pokesurvivor/`.
2. Verificación: el método **Etiqueta HTML** te da una línea `<meta ...>`;
   pégala dentro de `<head>` en `index.html`, haz `git push`, y pulsa Verificar.
3. **Inspección de URLs** → pega la dirección → **Solicitar indexación**.

Google tarda de días a semanas en mostrarlo, y al principio sólo aparece si se
busca el nombre exacto.

## Actualizar el juego más adelante

Ver el cuadro de arriba: compilar antes de subir (`index.html` y `js/app.min.js` no
se editan a mano). GitHub Pages se actualiza solo en uno o dos minutos y los jugadores
reciben el aviso de versión nueva.

## Recordatorios

- **Nada de dinero**: ni anuncios, ni donaciones a cambio de nada, ni pagos.
  Lo exige la licencia de los sprites (CC BY-NC) y es lo que más reduce el
  riesgo de que Nintendo pida retirarlo.
- Si llega una reclamación de derechos al correo del aviso legal, atiéndela
  rápido: retirar lo que pidan suele cerrar el asunto.
