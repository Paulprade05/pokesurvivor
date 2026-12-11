# Cuestionario de ideas — PokéSurvivor

> **Estado:** archivado (ya no se mantiene) · **Archivado:** 2026-12-10. Cuestionario respondido por el dueño el 10-12-2026; resumen en el vault («Respuestas del cuestionario»).

Este documento es para ti, Paul. Sirve para decirme cómo quieres que funcione tu juego.
Escribe tu respuesta debajo de cada **Respuesta:**. En las ideas propuestas marca `[x]` si te gusta y deja `[ ]` si no (o escribe un comentario).
No hace falta contestar todo: lo que dejes en blanco se queda como está.
Con tus respuestas reescribiré `GDD.md` y haré los cambios en el juego.

Reglas que se mantienen: todo gratis (nada de servidores de pago, Firebase Spark), sólo español e inglés y ninguna librería nueva.

Los apartados "Cómo está ahora" salen de leer el código. Si algo no es como lo ves jugando, corrígelo en tu respuesta.

---

## 0. Lo que dicen tus partidas

**Datos:** tu historial exportado el 09-12-2026. Son 21 partidas en el PC, del 21-11 al 09-12, de 10 versiones distintas. Hay 17 en solitario y 1 en grupo; 3 son tan cortas (menos de 30 s) que no cuentan. Todas tienen mejoras. Has jugado sobre todo con Garchomp (11), luego Darkrai (5), Golisopod (4) y Dialga (1). De la versión de hoy (8d38fb247d) sólo hay 1 partida, así que esto son pistas, no conclusiones.

**Lo que se ve:**
- **Duración.** La media es 14:48 y la mediana 12:50.
  - Con Garchomp en Normal llegaste a la Sentencia 2 veces (30:24 y 30:33), y otra vez al 29:12.
  - Las 2 partidas en Difícil acabaron pronto: 10:06 y 12:24.
  - Muchas partidas terminan por salida (4) o caen antes del 15.
- **Qué te hace daño.** La horda hace el 78 % (84 % en las 3 más nuevas), los legendarios el 10 %, los jefes el 9 % y la Sentencia el 1 %.
  - Lo que más vida te quita son enemigos normales de tramo alto: Meowscarada, Colagrito, Talonflame, Steelix.
  - Te tumban cosas muy distintas. Phione (Danza Lluvia) y Dragapult van 2 veces cada uno. Varias muertes son por **toque** (Arctibax, Glalie, Staraptor, Arcanine).
- **Jefes.** Casi todos caen siempre en 20-60 s. Los que más cuestan:
  - Dragapult: lo ganas 1 de cada 3.
  - Kommo-o: 71 %.
  - Koraidon y Deoxys: 67 %.
- **Curación.** Viene casi toda de la comida (unos 2.400 por partida; 4.900 en las nuevas) y de la regeneración. Las cartas de curar casi no cuentan.
- **Ataques que llevan la partida.**
  - Enfado: 49 % del daño, evoluciona en el 9,4.
  - Magnitud: 24 %.
  - Terratemblor: 40 % cuando lo llevas.
  - Psíquico e Infortunio: 46 % cada uno, en las de Darkrai.
  - Contra jefes, todos pegan poco (2-7 % de su daño). Sólo el Movimiento Z llega al 15 %.
- **Cartas.** Coges siempre las evoluciones, Danza Dragón y la pasiva Monedas (sale 21 veces y la coges siempre). Nunca coges:
  - Púas, Bomba Fango, Ciclón, Ataque Rápido, Golpe Cuerpo, Furia Dragón, Pulso Umbrío, Paliza (salen 5-17 veces cada una).
  - Coraza (15 veces) y la mejora de Fiebre Dorada.
- **Encuentros.** Aceptas todas las maldiciones (2,4 por partida, nivel mediano 2). En la tienda de partida gastas unas 2.500 monedas, sobre todo en vitaminas y suerte. Smeargle y la máquina salen poco.
- **Rendimiento.** 59 FPS de media en el PC (el peor 10 %, 57), con calidad máxima.

**Lo que supongo (sin confirmar):**
- Normal con todo al máximo ya se puede acabar con un buen Pokémon (Garchomp). Difícil castiga mucho: tus 2 partidas no pasan del 12:30.
- El peligro es la horda de tramo alto y sus balas, no los jefes. Por eso los jefes duran poco y no asustan.
- Hay muchas cartas de ataque que nunca te sirven. Coraza no te compensa frente a Monedas o Potencia.
- Con 1 sola partida de la versión de hoy no se puede juzgar aún lo de los topes ×2.

1. Con Garchomp llegas a la Sentencia en Normal. ¿Normal debería poder pasarse así, o te parece demasiado fácil o demasiado difícil? ¿Y con Pokémon más flojos?

   **Respuesta:** si deberia ser asi

2. En Difícil caes hacia el 10-12. ¿Hasta qué minuto debería llegar alguien bueno en Difícil?

   **Respuesta:** dejalo como esta por ahora

3. Los jefes caen en menos de un minuto y casi nunca te matan. ¿Quieres que sean más peligrosos (A), que duren más (B) o así está bien (C)?

   **Respuesta:** quiero que sean mas peligrosos, pero que los ataques dificiles de esquivar tipo surf que son un pulso de 3 no esten tan rotos, que sigan como ahora

4. Casi toda tu curación viene de la comida. ¿Te parece bien, o quieres más formas de curarte (cartas, habilidades, objetos)?

   **Respuesta:** me parece bien asi

5. Hay ataques que nunca coges (Púas, Golpe Cuerpo, Paliza, Pulso Umbrío…). ¿Prefieres A) mejorarlos, B) que salgan menos o C) que con 4 ataques llenos esas cartas se cambien por otra cosa?

   **Respuesta:** dejalo como estan

6. Coges siempre Monedas y nunca Coraza. ¿Coraza debería ser más fuerte, o te da igual?

   **Respuesta:** me da igual

### Ideas propuestas

- [ ] Con 4 ataques llenos, cambiar las cartas de ataque nuevo por algo útil (monedas, curar, reroll). Ahora son cartas perdidas.
- [x] Repasar los ataques que nadie coge (Púas, Golpe Cuerpo, Paliza, Pulso Umbrío, Bomba Fango, Ciclón) con `/medir-equilibrio`.
- [x] Revisar Coraza: hoy pierde siempre contra Monedas y Potencia.
- [x] Jefes con más «momento de peligro» (más fases o ataques firma), sin subir el daño de la horda.
- [x] Revisar Dragapult y Phione (Danza Lluvia): son los que más te tumban.
- [x] Jugar 5-10 partidas con la versión de hoy (Normal y Difícil) y volver a exportar, para juzgar los topes ×2 con datos.

---

## 1. UI y menús

**Cómo está ahora:** el menú es una aldea 3D por la que caminas, y se entra a la partida por el Altar Portal. El menú clásico (`menu.js`) sigue existiendo. Jugar abre una ventana con dificultad (Fácil, Normal, Difícil) y modo. La pausa tiene páginas (Ataques, Mapa, Compendio) y al morir hay un "Repaso". Hay mando completo, modo daltónico y ajustes por secciones.
Hay muchas pantallas: Mochila, MT, Pulsera y Cristal Z, megapiedras, Mejoras, builds, misiones, logros, gacha, Pokédex, ranking, amigos y novedades.

**Cómo se ve ahora:**

![Aldea (menú)](cuestionario/01-aldea-menu.jpg)

![Ventana Jugar](cuestionario/02-ventana-jugar.jpg)

![Ajustes](cuestionario/03-ajustes.jpg)

![Pausa](cuestionario/06-pausa.jpg)

![Resumen al acabar](cuestionario/08-resumen.jpg)

1. Hoy hay dos entradas: la aldea 3D y el menú clásico. ¿Qué hacemos?
   - A) Dejar sólo la aldea.
   - B) Dejar las dos y que cada uno elija.
   - C) Volver al menú clásico.

   **Respuesta:** B

2. ¿Crees que un jugador nuevo se pierde con tantas pantallas? ¿Cuáles ocultarías al principio?

   **Respuesta:** No

3. La interfaz es dibujo vectorial (Grenze y Alegreya Sans) y el mundo es pixel art. ¿Te gusta la mezcla o prefieres unificar?
   - A) Mantener la mezcla.
   - B) Interfaz más pixel art.
   - C) Tú decides, enséñame pruebas.

   **Respuesta:** A

4. Las cartas de subir de nivel están muy llenas de datos. ¿Las quieres más simples o te gustan así?

   **Respuesta:** Mas simples

5. ¿Quieres una primera partida guiada para quien entra por primera vez?

   **Respuesta:** No

### Ideas propuestas

- [ ] Primera partida guiada con pistas cortas — el jugador nuevo aprende sin leer nada.
- [ ] Desbloquear pantallas por progreso (gacha, Z y megas tras X partidas) — menos agobio al empezar.
- [x] Ajuste "cartas simples / detalladas" — cada uno elige cuánta información ve.
- [x] Tablón de la aldea con atajos "Ir a..." — llegar a cualquier pantalla sin recorrer la aldea.
- [ ] Indicador de novedades sin leer en el menú — se ve qué cambió.

Comentario: 

---

## 2. Partida

**Cómo está ahora:** una partida normal dura 30 minutos. En el minuto 30 llega la "Sentencia de Arceus": Arceus invencible y un legendario cada 5 s con el doble de vida y daño que el anterior, así que siempre acabas muriendo. Hay 13 jefes (cada 2:30), 5 grietas legendarias, mapa de 200x200 con 3 biomas, clima y encuentros. Un director de dificultad ajusta vida y daño según tu DPS y nivel. Modos: Normal, Sin fin y Desafío del día.

**Cómo se ve ahora:**

![Partida al empezar](cuestionario/04-partida.jpg)

![Mapa grande (M)](cuestionario/07-mapa.jpg)

1. El director sube a los enemigos según tu poder, así que las Mejoras y las rarezas pueden no notarse. ¿Cuánto quieres que se note la progresión?
   - A) Mucho: que al mejorar la partida se vuelva más fácil.
   - B) Algo: como ahora.
   - C) Casi nada: siempre el mismo reto.

   **Respuesta:** B

2. La Sentencia siempre mata. ¿Debe poder ganarse?
   - A) No, es el final por diseño.
   - B) Sí, sobreviviendo un tiempo (por ejemplo 60 s) con premio y logro.
   - C) Sí, derrotando a Arceus.

   **Respuesta:** A

3. La curva de dificultad ha ido y venido (pediste más difícil y luego "no paso del 22"). ¿Cuál es hoy tu objetivo: a qué minuto debería morir un jugador medio?

   **Respuesta:** Un jugador con el pokemon a la mitad de mejoras deberia poder llegar facil a los 15 minutos, un jugador con un pokemon al maximo de todo deberia llegar facil al minuto 23, el resto deberia depender de la build que se hace, que tenga sintonia toda la build entre si y que debe moverse milimetricamente para esquivar proyectiles enemigos, es decir simplemente moviendote por el mapa con todo al maximo con ataques sin pensar en la build debesria llegar hasta los 23 de alli mas o menos deberia ponerse complciado sobrevivir sin una build planeada, aunque es posible tambien morir mucho mas antes

4. Un bot con todas las Mejoras cae en la mediana a los 8,9 minutos. ¿Te parece bien, muy difícil o muy fácil?

   **Respuesta:** un bot teniendo en cuenta que no ve lo que pasa lo veo bien estando al maximo, aunque yo bajaria a unos 6 minutos, no es normal que un bot que no puede jugar casi al juego dure tanto tiempo

5. ¿El director debe tener un tope por dificultad (por ejemplo, Fácil sin director o con director suave)?

   **Respuesta:** no

6. ¿Quieres modos con reglas fijas y semilla diaria (por ejemplo "sólo un ataque" o "sin curas")?

   **Respuesta:** 

### Ideas propuestas

- [ ] Indicador visible de amenaza del director — se entiende por qué los enemigos suben.
- [ ] Tope del director por dificultad, suave o ninguno en Fácil — Fácil se siente fácil de verdad.
- [ ] Victoria por sobrevivir X segundos de Sentencia con premio y logro — da una meta de final.
- [ ] Modos diarios con regla fija ("sólo un ataque", "sin curas") — variedad y razón para volver.
- [x] Mostrar la dureza real al elegir dificultad (vida y daño) — se elige con información.

Comentario: 

---

## 3. Comportamiento y controles

**Cómo está ahora:** hay 6 niveles de enemigo según sus estadísticas base (7 Pokémon por nivel, sorteados cada partida) y 8 personalidades (curandero, escudo, invocador, kamikaze, rayo, zonas, abanico, saltador). La IA depende del tipo: Agua nada, Tierra excava, Volador salta, Fantasma atraviesa muros. Los jefes tienen fases. Controles: teclado, mando remapeable y joystick móvil fijo o flotante. El apuntado manual existe como ajuste.

**Cómo se ve ahora:**

![Partida en móvil con joystick](cuestionario/16-movil-partida.jpg)

1. Tus datos dicen que el daño que recibes viene sobre todo de disparos de enemigos normales (30-84%). ¿Quieres un juego de esquivar balas o de aguantar hordas?
   - A) Esquivar balas (más precisión).
   - B) Hordas (menos disparos, más cuerpo a cuerpo).
   - C) Mezcla, como ahora.

   **Respuesta:** C pero menos a distancia que ahora

2. ¿Qué tan lista debe ser la IA enemiga (rodear, buscar camino, evitar obstáculos)? ¿Algo te parece tonto o injusto?

   **Respuesta:** que cada personalidad tenga en cuenta su habilidad, que los curanderos se pongan detras de los tanques y los curen, los que disparan que se pongan a distancia tuya e intenen huir si te acercas o que los de tipo agua y fantasma aprovechen el terreno

3. El ataque automático elige objetivo por prioridades. ¿El apuntado manual debe ser una opción de primera clase (con ventajas) o sólo un extra?

   **Respuesta:** solo un extra

4. ¿Quieres una acción activa del jugador (dash o esquive corto con enfriamiento)?

   **Respuesta:** no

5. Todavía no se ha probado en iPhone real ni con mando en Windows. ¿Puedes probarlo tú o prefieres que prepare una lista de pasos?

   **Respuesta:** lo pruebo yo

### Ideas propuestas

- [ ] Ajuste de densidad de balas enemigas, separado de la dificultad — accesibilidad sin cambiar el reto.
- [ ] Dash o esquive corto con enfriamiento — más control sobre el daño recibido.
- [x] Opción para resaltar avisos del suelo (contraste y tamaño) — se ven mejor los ataques.
- [ ] Lista manual de pruebas para iPhone y mando de Windows — se cierra lo que falta por probar.
- [ ] Auto-apuntado con prioridades elegibles (cercano, débil, jefe) — más decisiones.

Comentario: 

---

## 4. Pokémon

**Cómo está ahora:** 966 Pokémon (SpriteCollab) y 29 starters, elegidos con un test de personalidad. En partida evolucionan por su método real (nivel, piedra en el suelo, intercambio, pasos). Hay 62 megas, 25 naturalezas, habilidades legendarias, movimientos Z y shinies (salvaje 1/4096, gacha 1%). El gacha tiene 9 banners con probabilidades 45/30/17/6,5/1,5 y garantía a las 70 tiradas. Faltan 59 sprites y 8 shinies. Galar sólo tiene 4 Pokémon "Poco comunes".

**Cómo se ve ahora:**

![Pokédex](cuestionario/09-pokedex.jpg)

![Gacha](cuestionario/12-gacha.jpg)

1. Hay regiones con rarezas casi vacías (Galar). ¿Rellenamos con más Pokémon, reequilibramos las rarezas o lo dejamos?

   **Respuesta:** reequlibra las rarezas

2. Faltan 59 sprites y 8 shinies. ¿Pueden aparecer sin imagen (como silueta) o prefieres que no salgan hasta tener arte?

   **Respuesta:** esperar hasta tener el arte

3. Entre naturalezas, megas, habilidades, Z y objetos, cuesta saber qué hace fuerte a un Pokémon. ¿Quieres algo que lo explique o recortar sistemas?

   **Respuesta:** algo que lo explique

4. Las Mejoras son por Pokémon. ¿Debe compensar cambiar de Pokémon o está bien que haya que invertir en cada uno?

   **Respuesta:** esta bien tener que invertir en cada uno

5. ¿Quieres otra forma de conseguir shinies además de la suerte y el gacha (garantía o tienda con monedas)?

   **Respuesta:** no

### Ideas propuestas

- [x] Ficha de "poder" por Pokémon en la Pokédex — se ve de dónde sale su fuerza.
- [ ] Banner semanal rotatorio con semilla por fecha — novedad sin servidor.
- [ ] Garantía de shiny o tienda de shinies por monedas — meta para coleccionistas.
- [ ] Mostrar como silueta los Pokémon sin sprite — se completa la Pokédex sin esperar arte.
- [x] Completar rarezas vacías de las regiones — todos los banners con sentido.

Comentario: 

---

## 5. Ataques y pasivas

**Cómo está ahora:** unos 98 ataques en 7 familias (proyectil, cuerpo a cuerpo, rayo, orbes, nova, aura, potenciador), con 5 niveles. Se llevan 4 ataques distintos como máximo y fusionar no libera hueco. Hay 16 pasivas, también 4 como máximo. Rarezas de carta 55/30/12/3. Desde el 09-12 las pasivas tienen tope x2 (en Sin fin no). Hay descartes, rerrolls y Veto. La Sobrefusión da +8% hasta x8.

**Cómo se ve ahora:**

![Cartas al subir de nivel](cuestionario/05-cartas-nivel.jpg)

1. Los topes x2 de pasivas se publicaron sin medir el equilibrio. ¿Quieres que los mida ya y te enseñe el resultado?

   **Respuesta:** si

2. Réplica no tiene tope en Sin fin y puede llenar la pantalla de proyectiles. ¿Ponemos un límite o fusión visual de proyectiles?
   - A) Límite de proyectiles.
   - B) Fusionar visualmente, mismo daño.
   - C) Dejarlo y medir antes el rendimiento.

   **Respuesta:** A limite de 6 proyectiles

3. El texto de Réplica dice "máximo 3 más" pero el código permite 8. ¿Cuál es lo correcto?

   **Respuesta:** maximo 4 en partidas normales y maximo 6 en partidas infinitas

4. ¿Son pocas 4 pasivas distintas? ¿Y 4 ataques?
   - A) Subir a 5 en pasivas.
   - B) Dejar 4 y 4.
   - C) Otra idea.

   **Respuesta:** B

5. ¿Quieres que la carta avise de sinergias ("evoluciona el ataque X") para planificar mejor?

   **Respuesta:** Si

### Ideas propuestas

- [x] Medir otra vez el equilibrio tras los topes x2 — se confirma que no se rompió nada.
- [x] Tope o fusión visual de proyectiles en Sin fin — protege el rendimiento.
- [x] Mostrar en la carta qué ataque evoluciona o con qué sinergia — decisiones más claras.
- [ ] Carta maldita opcional con riesgo y premio usando la maldición — más apuestas.
- [x] Corregir el texto de Réplica para que coincida con el código — evita confusión.

Comentario: 

---

## 6. Progresión y economía

**Cómo está ahora:** al terminar la partida ganas monedas: tiempo/5 + muertes/4 + 80 por jefe + recogidas, por Fortuna. Las cuentas nuevas empiezan con 500. Hay 23 Mejoras permanentes por Pokémon (por ejemplo, Réplica cuesta 2500 de base). La tienda de Kecleon vende 8 MT diarias, Mentas, Cápsulas, Cristales y Pulseras Z. Hay 46 logros, 16 misiones (3 diarias, 2 semanales), títulos, perfil público y 31 objetos.

**Cómo se ve ahora:**

![Mejoras](cuestionario/10-mejoras.jpg)

![Tienda Kecleon](cuestionario/11-tienda.jpg)

![Mochila](cuestionario/13-mochila.jpg)

![Logros y misiones](cuestionario/14-logros-misiones.jpg)

1. Las entradas del gacha se cambiaron por monedas (25 por entrada) pero no se ha medido contra los precios. ¿Quieres una tabla de ingresos contra precios hecha con el bot?

   **Respuesta:** deja que solo sean por tickets

2. Las Mejoras por Pokémon multiplican el trabajo de subir. ¿Es lo que quieres?
   - A) Sí, cada Pokémon es una inversión.
   - B) Compartir parte de las Mejoras en toda la cuenta.
   - C) Descuento en el segundo Pokémon.

   **Respuesta:** A

3. El Kecleon dentro de la partida cuesta lo que te llevarías a casa. ¿Te resulta confuso? ¿Lo cambiamos?

   **Respuesta:** No me parece bien asi

4. Las misiones no se han revisado con los jefes nuevos. ¿Quieres que las revise y te proponga cambios?

   **Respuesta:**  Si

5. ¿Qué logros o metas largas echas de menos?

   **Respuesta:** No se me ocurre ninguna

### Ideas propuestas

- [ ] Tabla de ingresos y precios medida con el bot — se ve si la economía va bien.
- [ ] Parte de las Mejoras compartidas por cuenta o descuento al segundo Pokémon — menos grind.
- [ ] Logros por niveles, separados por modo — más metas.
- [ ] Racha semanal con premio en el Desafío del día — razón para volver.
- [x] Mostrar el coste real del Kecleon en partida ("te llevarás X menos") — menos confusión.

Comentario: 

---

## 7. Cooperativo y online

_(Sin captura: como invitado sólo sale el aviso de crear cuenta, y el cooperativo con dos personas no se puede probar en la nube.)_

**Cómo está ahora:** hasta 4 jugadores por WebRTC en estrella al anfitrión, con STUN de Google y sin TURN. El relevo por Realtime Database está apagado por coste. El anfitrión lleva enemigos, XP y reloj (15 mensajes por segundo). Revivir tarda 3 s y hay flechas a compañeros. El cooperativo siempre es Normal (sin Sin fin, Desafío ni Fácil). Firebase Spark da cuentas, ranking, amigos y estadísticas. El ranking mide tiempo (Solo y Grupo, con periodos).

1. Sin TURN ni relevo, las redes con NAT simétrico y los datos móviles no conectan. ¿Aceptas esa limitación si el juego lo explica bien?

   **Respuesta:** Si la acepto

2. El cooperativo de 2 jugadores casi no está probado. ¿Puedes probarlo con alguien o preparo una lista guiada?

   **Respuesta:** Lo voy probando de vez en cuando

3. Si el anfitrión se va, la partida acaba para todos. ¿Merece pasar el mando a otro jugador o lo dejamos?

   **Respuesta:** Si pasalo al otro jugador

4. ¿Quieres que Sin fin, Desafío del día o Fácil entren en cooperativo? ¿Cuál primero?

   **Respuesta:** No, por ahora no lo tengo pensado

5. ¿Quieres un ranking del Desafío del día (una entrada por fecha en Firestore)?

   **Respuesta:** 

### Ideas propuestas

- [x] Mensaje claro "tu red no permite conexión directa" con consejos — se entiende por qué falla.
- [ ] Ranking del Desafío del día, una entrada por fecha — competición diaria barata.
- [ ] Modo local de 2 jugadores en la misma pantalla con dos mandos — cooperativo sin red.
- [ ] Lista guiada para probar el cooperativo — se cubre lo que falta.
- [ ] Reintentar conexión sin salir de la sala — menos frustración.

Comentario: 

---

## 8. Arte, sonido y feedback

**Cómo está ahora:** sprites PMD (CC BY-NC) y tilesets de Exploradores del Cielo, con pintado de respaldo por código. El arte nuevo se hace con pxl y `docs/ESTILO-ARTE.md`. Hay animaciones de legendarios y efectos, gráficos Ultra y Máxima con three.js (muros, rocas, templos) y música sintetizada con Web Audio (aldea, biomas, jefe, grietas). Hay sonido por familia de ataque y temblor de pantalla.

1. El arte extraído de juegos es un riesgo legal y está previsto quitarlo. ¿Cuánto quieres priorizar sustituirlo?

   **Respuesta:** Por ahora no quiero quitarlo

2. ¿Te basta la música sintetizada o quieres más variedad?
   - A) Basta, como está.
   - B) Más variación dentro de la partida.
   - C) Otra idea.

   **Respuesta:** A

3. Hay tres estéticas mezcladas (pixel, interfaz vectorial y 3D). ¿Te molesta o la unificamos?

   **Respuesta:** Me gusta asi

4. Los números de daño pueden saturar la pantalla. ¿Siempre, opcionales o más discretos?

   **Respuesta:** opcionales

5. ¿Quieres un aviso (sonido y marca) cuando aparece un encuentro cerca (Kecleon, templo, altar)?

   **Respuesta:** Si, quiero una marca y un sonido comun

### Ideas propuestas

- [ ] Variación musical cada 5 minutos o durante la Sentencia — la partida larga no cansa.
- [x] Ampliar el modo calma con intensidad de efectos ajustable — comodidad y accesibilidad.
- [ ] Aviso claro cuando sube el director o la maldición — se entiende el peligro.
- [x] Sonido y marca para encuentros cercanos — no te pierdes nada.
- [x] Números de daño con tamaño y densidad ajustables — menos saturación.

Comentario: 

---

## 9. Rendimiento y plataformas

**Cómo está ahora:** web estática en GitHub Pages, PWA y actualización automática (`updater.js` y `version.json` cada 5 minutos). Hay app de Windows en Rust (`desktop-rust`, 1.12.0) con instalador y parches. El motor es WebGL2 (`gl2d.js`) con calidad auto/baja/media/alta/ultra/máxima. Se han corregido varios fallos de pantalla negra y tirones en iPhone. Los sprites pesan unos 76 MB.

1. No se ha probado en iPhone real ni en Windows con mando. ¿Puedes probar o preparo una lista de pasos?

   **Respuesta:** Lo probare en el futuro

2. No hay app nativa de Android, sólo PWA. ¿Es suficiente?
   - A) Sí, la PWA basta.
   - B) Quiero algo más, aunque sea después.

   **Respuesta:** A

3. La primera carga en móvil es pesada. ¿Te preocupa o es aceptable?

   **Respuesta:** Es aceptable

4. El rendimiento de Sin fin con muchos proyectiles no se ha medido. ¿Lo medimos antes de tocar nada?

   **Respuesta:** Si

5. ¿La app de Windows sigue siendo una meta, la dejamos en pausa o la quitamos?

   **Respuesta:** Quiero empezar a hacerla

### Ideas propuestas

- [ ] Precarga progresiva (sólo los sprites del reparto de la partida, aldea ligera en móvil) — carga inicial más rápida.
- [x] Escena de prueba "sinfin-30min" para medir rendimiento — se detectan tirones antes de publicar.
- [x] Aviso visible "calidad bajada automáticamente" — el jugador sabe por qué cambia el aspecto.
- [ ] Contador de FPS en la pausa para informar de fallos — datos reales de los jugadores.
- [ ] Reducir el peso de sprites con carga bajo demanda — menos datos en móvil.

Comentario: 

---

## 10. Documentación y prioridades

**Cómo está ahora:** `GDD.md` está muy desfasado: dice que no hay internet, que usa Canvas 2D sin dependencias, cuentas en localStorage, 5 jefes, mapa infinito y táctil/mando pendientes. `docs/2.0-ESTADO.md` tiene 4836 líneas y es más un diario que un estado. Hay además un changelog dentro del juego y el vault de Obsidian.

1. ¿Reescribimos `GDD.md` a partir de las respuestas de este cuestionario? ¿Corto o detallado?
   - A) Corto (resumen de una o dos páginas).
   - B) Detallado, todo el juego.

   **Respuesta:** B

2. ¿Dejamos `2.0-ESTADO.md` como índice corto y movemos el diario al vault?

   **Respuesta:** Si

3. ¿Qué documentos de `docs/` sientes que están viejos o te sobran?

   **Respuesta:** Analizalos tu y haz lo que mejor pienses que es

4. **Ordena los 5 cambios que quieres primero** (del 1 al 5, puedes mezclar apartados):

   1.
   2.
   3.
   4.
   5.

   **Respuesta:** Haz tu esto teniendo en cuenta todo

5. ¿Hay algo que NO quieres que se toque nunca?

   **Respuesta:** 

### Ideas propuestas

- [x] Reescribir `GDD.md` con las respuestas de este cuestionario — la fuente de verdad vuelve a ser real.
- [x] Reducir `2.0-ESTADO.md` a un índice corto y pasar el diario al vault — se encuentra todo más rápido.
- [x] Marcar en cada documento su fecha y estado (vigente o antiguo) — se evita confusión.
- [x] Revisión periódica de `docs/` para archivar lo viejo — orden.
- [x] Lista de ideas pendientes con prioridad — no se pierde nada.

Comentario: 

---

## Ideas libres

Escribe aquí cualquier idea, queja o sueño que no cupiera arriba. Sin orden ni formato.




