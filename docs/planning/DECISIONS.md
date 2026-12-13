# Envy v0.1.0 — Registro de decisiones

> **Estado (plan v2, actualizado 2026-12-12):** resueltas **D-01**, **D-02**, **D-03**, **D-05**, **D-06**, **D-08**, **D-09**, **D-11**, **D-12**, **D-19**, **D-23**, **D-24**, **D-25**, **D-27**, **D-32**, **D-34**, **D-36**, **D-07**, **D-15**, **D-28**, **D-33**, **D-13**, **D-14**, **D-37**, **D-38**, **D-39**, **D-40**, **D-16**, **D-17**, **D-41**, **D-42**, **D-43**, **D-44**, **D-10**, **D-29**, **D-45**, **D-46**, **D-47**, **D-48**, **D-49**, **D-50**, **D-18**, **D-51**, **D-52**, **D-20**, **D-21**, **D-53**, **D-54**, **D-55**, **D-56**, **D-57**, **D-58**, **D-59**, **D-60**, **D-22** y **D-61** (aprobadas por el usuario; D-12, D-19, D-23, D-24, D-25, D-27 y D-34 el 2026-11-22; D-36 el 2026-11-29; D-07, D-15, D-28 y D-33 el 2026-12-05; D-13, D-14, D-16, D-17 y D-37 a D-44, D-10 y D-29 el 2026-12-06; D-45 a D-47 el 2026-12-07; D-48 a D-52 y D-18 el 2026-12-11; D-20, D-21, D-53 a D-60, la confirmación de D-09, D-22 y D-61 el 2026-12-12). D-12 tiene dos revisiones del usuario del 2026-11-22 (escritura propia por descriptores con `libc`; ancestros symlink de root y limpieza de temporales) y D-19 amplía su condición 7 (exención SELinux en todo el portal). Todas las demás decisiones siguen **pendientes** o **propuestas**; no se atribuyen aprobaciones inexistentes.  
> **Regla:** este documento no modifica [`docs/PRD.md`](../PRD.md) ni [`docs/TECHNICAL_DESIGN.md`](../TECHNICAL_DESIGN.md). Los cambios que esos documentos necesiten se registran como propuestas en la §3 para que el usuario los apruebe y los aplique.  
> **Relacionados:** [BACKLOG](BACKLOG.md) · [SPRINT_PLAN](SPRINT_PLAN.md) · [RISKS](RISKS.md) · [MILESTONES](MILESTONES.md)

## 1. Base arquitectónica tomada del diseño técnico

Los ADR-001…ADR-010 de TD §2 (crate único modular, núcleo sin GTK, edición por fragmentos/rangos, comandos tipados, `DocumentSession` por archivo, Gio para URI/monitor/guardado, configuración sin secretos, acceso explícito a carpetas, sin parser universal, backend con capacidades) se usan como **base de planificación**. El TD declara su estado como *diseño objetivo* y el PRD como *especificación propuesta*: el plan no los trata como aprobados formalmente, pero tampoco los cambia. Cualquier desviación se registra aquí antes de aplicarse.

### Decisiones de planificación propuestas (P-ADR)

| ID | Decisión propuesta | Justificación | Estado |
|---|---|---|---|
| P-ADR-01 | Scrumban ligero con WIP = 1 tarea de implementación y una tarea de QA/revisión en paralelo como máximo | Un único desarrollador: el paralelismo solo crea trabajo a medias | Propuesto |
| P-ADR-02 | Núcleo puro (motor + persistencia + conflictos) antes de la UI | Secuencia recomendada en TD §15 y PRD §11; los P0 se prueban sin GTK | Propuesto |
| P-ADR-03 | Spikes de riesgo adelantados: guardado Gio (ENV-T025, S02) y Flatpak (ENV-T054, S03) | Sus resultados pueden cambiar el diseño de guardado y de Workspace; descubrirlo tarde es caro | Propuesto |
| P-ADR-04 | Lógica pura de duplicados y comparación de claves en la fase de motor; su UI en la fase Workspace | La reutilizan pegado (P1) y revisión de conflicto (P0); ver D-26 | Propuesto |
| P-ADR-05 | El backlog se genera y verifica desde una única fuente de datos para que BACKLOG.md y SPRINT_PLAN.md no diverjan | Consistencia de totales | Propuesto |
| P-ADR-06 | Puertas de aprobación: toda tarea que dependa de una propuesta pendiente de aprobación (ENV-T001, ENV-T006, ENV-T025, ENV-T039, ENV-T054) se planifica en un sprint posterior al de la tarea que la produce | Con 41 h/semana un sprint contiene muchas tareas; sin esta regla el código se escribiría antes de que el usuario decida | Propuesto (plan v2) |

## 2. Decisiones pendientes

Cada decisión indica: contexto, opciones, recomendación, impacto si se retrasa y fecha límite derivada del plan. **Fecha límite** = inicio del sprint de la primera tarea afectada. Los IDs son estables; D-30 y D-31 no se usan (descartados durante el análisis por estar cubiertos por D-20 y por ENV-T015).

### 2.1 Conflictos y ambigüedades entre documentos

<a id="d-01"></a>
#### D-01 — Prefijo de los IDs de tarea (conflicto con IDs de requisitos) — **RESUELTA**
- **Resolución (2026-11-20):** aprobada la opción (a), `ENV-T###` para tareas. En Orbit se mantiene la equivalencia ENVY-n = ENV-T(n−9).
- **Contexto:** el encargo pide IDs `ENV-001`, pero el PRD §5 ya usa `ENV-001…ENV-020` para **requisitos**. Reutilizar el formato haría que `ENV-010` significara dos cosas.
- **Opciones:** (a) `ENV-T###` para tareas; (b) `ENVY-###`; (c) renumerar requisitos del PRD (no recomendado: modifica el PRD).
- **Recomendación:** (a), ya aplicada de forma provisional en el backlog. Cambiarla es un renombrado mecánico.
- **Fecha límite:** antes de crear tareas en cualquier herramienta de seguimiento (S01).

<a id="d-05"></a>
#### D-05 — Versión mínima de libadwaita (incoherencia interna del TD) — **RESUELTA**
- **Contexto:** TD §3 y §10.2 fijan **1.4** como mínimo, pero el mismo TD sugiere `AdwAlertDialog` y `AdwPreferencesDialog`, que se introdujeron en **libadwaita 1.5**. El TD ya prevé "subirla explícitamente si algún otro widget lo requiere".
- **Opciones:** (a) mínimo 1.5 o el que traiga el runtime GNOME elegido (D-06); (b) mantener 1.4 y usar `AdwMessageDialog` (obsoleto desde 1.6).
- **Recomendación:** (a); se confirma con ENV-T001. Para Flatpak manda el runtime; para instalación nativa, la distribución de prueba oficial.
- **Resolución (2026-11-21):** el usuario aprueba la propuesta de ENV-T001: API mínima **libadwaita 1.5**, fijada con la feature `v1_5` de `libadwaita-rs`. Es el primer nivel que incluye `AdwAlertDialog`/`AdwPreferencesDialog`; `AdwNavigationSplitView`, `AdwToolbarView` y `AdwBreakpoint` son de 1.4. Compilar contra 1.5 y no contra la versión del runtime evita depender por accidente de API nueva y mantiene la app ejecutable en distribuciones con libadwaita ≥ 1.5. Evidencia: el prototipo con `features = ["v1_5"]` compila y muestra los cuatro widgets en libadwaita 1.9.4 (nativo) y 1.10.0 (Flatpak GNOME 51); ver [evidencia ENV-T001](#ev-t001).
- **Fecha límite:** S07 (ENV-T033), 2027-01-04. Propuesta de cambio al TD en §3.

<a id="d-10"></a>
#### D-10 — Almacenamiento de configuración: TOML y/o GSettings — **RESUELTA**
- **Contexto:** TD §3 dice "`serde` + `toml` **o** GSettings" y TD §4 incluye un `gschema.xml`; TD §11.2 recomienda TOML para el catálogo y GSettings para preferencias simples.
- **Opciones:** (a) TOML para catálogo y última vista, GSettings solo para estado de ventana; (b) solo TOML (sin gschema); (c) solo GSettings.
- **Recomendación:** (b) si no hay preferencias reales en v0.1 (ver D-28); (a) si se quiere recordar el tamaño de ventana. Menos piezas = menos riesgo en Flatpak.
- **Fecha límite:** S10 (ENV-T055), 2027-01-25; afecta a ENV-T078 (S13).
- **Resolución (2026-12-06, usuario):** (b) solo TOML. El catálogo y la última vista van en un archivo TOML bajo el directorio de configuración XDG; no hay `gschema.xml`.

<a id="d-14"></a>
#### D-14 — ¿Se ofrece "Sobrescribir disco" en un conflicto? — **RESUELTA**
- **Resolución (2026-12-06, usuario):** opción (a). En v0.1 un conflicto ofrece solo Recargar y descartar, Guardar como y Revisar; no hay «Sobrescribir disco» en la UI. `DocumentSession::overwrite_confirmed` existe en el servicio pero no se expone.
- **Contexto:** PRD US-05 dice "la opción de sobrescribir el disco, **si se ofrece**, requiere confirmación… y una nueva comprobación"; TD §7.2 no la incluye.
- **Opciones:** (a) no ofrecerla en v0.1 (solo Recargar y descartar, Guardar como, Revisar); (b) ofrecerla con doble confirmación y nueva comprobación (+4–6 h estimadas, más pruebas).
- **Recomendación:** (a). Reduce superficie de pérdida de datos; Guardar como cubre el caso.
- **Fecha límite:** S08 (ENV-T042), 2027-01-11.

<a id="d-15"></a>
#### D-15 — Modelo de múltiples documentos abiertos — **RESUELTA**
- **Resolución (2026-12-05, usuario):** opción (a), una ventana por documento; abrir otro archivo nunca reemplaza una sesión existente. Sin pestañas en v0.1.
- **Contexto:** PRD US-01: si hay otro archivo con cambios, "abre el nuevo documento en una sesión/vista independiente **o** pide una decisión apropiada". TD §9: una instancia primaria; no se reemplazan sesiones.
- **Opciones:** (a) una ventana por documento en Quick Edit; la ventana Workspace mantiene varias sesiones en memoria; (b) pestañas (`AdwTabView`) en una ventana; (c) preguntar al usuario.
- **Recomendación:** (a): la más simple con `GApplication::open` y sin pérdida. (b) añade alcance de UI no pedido.
- **Fecha límite:** S07 (ENV-T035), 2027-01-04.

<a id="d-16"></a>
#### D-16 — Diálogo al cerrar con cambios sin guardar (requisito derivado) — **RESUELTA**
- **Contexto:** el PRD no lo lista en §5, pero PRD §10 exige "ningún test permite descartar ediciones locales… sin una acción expresa". Cerrar la ventana sin aviso violaría esa métrica.
- **Recomendación:** incluirlo (ENV-T044, 4 h) como requisito derivado de PRD §10 y añadirlo explícitamente al PRD (§3).
- **Fecha límite:** S09 (ENV-T044), 2027-01-18.
- **RESUELTA (2026-12-06):** se incluye en v0.1 como requisito derivado de PRD §10. ENV-T044 implementa el diálogo al cerrar con cambios sin guardar; la propuesta de añadirlo al PRD §3 queda para que el usuario la aplique.

<a id="d-17"></a>
#### D-17 — Alcance del revelado/ocultado manual por fila — **RESUELTA**
- **Contexto:** PRD ENV-012 y §8.3 hablan de heurística "configurable por fila". No se especifica si la elección persiste. ADR-007 prohíbe valores en configuración; persistir nombres de clave por archivo no viola ADR-007, pero amplía el catálogo.
- **Opciones:** (a) solo durante la sesión (en memoria); (b) persistir en el catálogo por URI + clave.
- **Recomendación:** (a) para v0.1; (b) como propuesta futura.
- **Fecha límite:** S09 (ENV-T048), 2027-01-18.
- **RESUELTA (2026-12-06):** opción (a). El revelado u ocultado manual vive solo en memoria durante la sesión; persistirlo por URI y clave queda como propuesta futura.

<a id="d-18"></a>
#### D-18 — Comparación con `.env.example` en Quick Edit
- **Contexto:** PRD ENV-018 la describe sin limitarla a Workspace; en Flatpak, abrir un solo archivo por portal **no** da acceso a sus hermanos (PRD §9, TD §12).
- **Recomendación:** disponible cuando el `.env.example` de la misma carpeta sea legible (nativo y proyectos de Workspace); en Quick Edit Flatpak sin acceso a la carpeta, mostrar por qué no está disponible.
- **Fecha límite:** S12 (ENV-T065), 2027-02-08.
- **RESUELTA (2026-12-11, usuario):** según la recomendación. La comparación está disponible cuando el `.env.example` de la misma carpeta es legible: en nativo (Workspace y Quick Edit) y en los proyectos del Workspace también en Flatpak. En Quick Edit dentro de Flatpak sin acceso a la carpeta, el panel indica por qué no está disponible.

<a id="d-26"></a>
#### D-26 — Orden de construcción de duplicados y comparación (PRD §11 vs TD §15)
- **Contexto:** PRD §11 sitúa duplicados y comparación en el hito Workspace; TD §15 Hito 1 incluye "deduplicación diagnóstica y comparación de claves" en el núcleo.
- **Resolución propuesta:** no hay contradicción de alcance: la lógica pura (ENV-T020, ENV-T023) se construye en la fase de motor porque la necesitan el pegado y la revisión de conflictos; la UI (ENV-T065, ENV-T066) se construye en la fase Workspace. Requiere solo conformidad del usuario.

<a id="d-27"></a>
#### D-27 — Semántica de "Guardar como…" — **RESUELTA**
- **Contexto:** TD §7.2 dice "guardar copia independiente sin alterar destino conflictivo"; no indica si la sesión pasa a editar el archivo nuevo.
- **Opciones:** (a) la sesión pasa a apuntar al archivo nuevo (comportamiento habitual en GNOME); (b) la sesión sigue en el original y la copia es un volcado.
- **Recomendación:** (a), con el original intacto y su conflicto cerrado para esa sesión.
- **Fecha límite:** S05 (ENV-T030), 2026-12-21 (semana festiva).
- **RESUELTA (2026-11-22):** opción (a). Tras Guardar como, la sesión pasa a editar el archivo nuevo; el original queda intacto y su conflicto se cierra para esa sesión. La creación del archivo nuevo se añade al puerto `DocumentStorage` como `create_new`, que comparte el `lstat` y el pre-vuelo de ENV-T028 (D-12.3) y se prueba con `FakeStorage`.

<a id="d-28"></a>
#### D-28 — Diálogo de preferencias — **RESUELTA**
- **Resolución (2026-12-05, usuario):** sin diálogo de preferencias en v0.1. Si se necesita alguno, entra por el PRD.
- **Contexto:** TD §10.2 lista `AdwPreferencesDialog` ("configuración mínima"); el PRD no define ninguna preferencia en §5.
- **Recomendación:** no incluir diálogo de preferencias en v0.1 (no está en el alcance del PRD). Si el usuario lo quiere, se añade vía PRD.
- **Fecha límite:** S07, 2027-01-04.

<a id="d-29"></a>
#### D-29 — Patrón `.env.*` frente a la exclusión de `.env.example.txt` (contradicción interna del PRD) — **RESUELTA**
- **Contexto:** PRD US-06 admite "exactamente `.env`, `.env.*`, `*.env`" y a la vez dice que no se confunde `.env.example.txt`, que **sí** coincide literalmente con `.env.*`. (`.envrc` no coincide, sin conflicto.)
- **Opciones:** (a) `.env.*` excepto nombres cuya última extensión esté en una lista corta documentada (p. ej. `.txt`, `.md`, `.bak`, `.orig`, `.swp`); (b) `.env.*` sin excepciones y retirar el ejemplo del PRD; (c) limitar `.env.*` a sufijos sin punto adicional (rompe `.env.production.local`).
- **Recomendación:** (a), con la lista registrada en el PRD.
- **Fecha límite:** S10 (ENV-T057), 2027-01-25.
- **Resolución (2026-12-06, usuario):** (a). `.env.*` coincide salvo cuando la última extensión está en una lista corta documentada (`.txt`, `.md`, `.bak`, `.orig`, `.swp`); la lista se propone para el PRD en C-01.

### 2.2 Decisiones pendientes declaradas en PRD §13 / TD §16

<a id="d-06"></a>
#### D-06 — Runtime GNOME/SDK y distribución de pruebas oficial — **RESUELTA**
- **Contexto:** PRD §13, §9. Determina libadwaita disponible (D-05) y el entorno de regresión (ENV-T075).
- **Recomendación:** runtime GNOME estable vigente en Flathub en el momento de ENV-T001 y una distribución de referencia (p. ej. Fedora Workstation actual) para pruebas nativas. Se propone con evidencia en ENV-T001.
- **Resolución (2026-11-21):** el usuario aprueba la propuesta de ENV-T001: runtime **`org.gnome.Platform//51`** (gtk 4.24.1, libadwaita 1.10.0) con `org.freedesktop.Sdk.Extension.rust-stable//26.08`, y **Fedora 44 Workstation** (gtk 4.22.5, libadwaita 1.9.4) como distribución de referencia nativa. Se descarta GNOME 50 como objetivo porque la v0.1.0 (estimada 2027-03-05) coincide con la publicación prevista de GNOME 52, tras la cual GNOME 50 dejaría de recibir soporte; esa fecha es una estimación, no un dato verificado. Revisar en ENV-T077 si conviene subir a GNOME 52.
- **Fecha límite:** S07 (ENV-T033), 2027-01-04; obligatoria en S12 (ENV-T077), 2027-02-08.

<a id="ev-t001"></a>
##### Evidencia ENV-T001 (2026-11-21)

Prototipo desechable fuera del repositorio (`AdwApplicationWindow` + `AdwToolbarView` + `AdwNavigationSplitView` + `AdwBreakpoint` + `AdwAlertDialog`), no integrado en `main`.

| Componente | Valor | Fuente |
|---|---|---|
| Rust (host) | 1.95.0, edición 2024 | `rustc --version` en Fedora 44 |
| Rust (Flatpak) | 1.98.0 (rust-stable 26.08) | `rustc --version` dentro del build de `flatpak-builder` |
| `gtk4` (crate) | 0.11.5, `rust-version = 1.92` | `cargo info gtk4` (crates.io) |
| `libadwaita` (crate) | 0.9.2, features `v1_1`…`v1_10` | `cargo info libadwaita` (crates.io) |
| `glib`/`gio` (crates) | 0.22.11, `rust-version = 1.92` | `cargo info glib`, `cargo info gio` |
| `glib-build-tools` | 0.22.8 | `cargo search glib-build-tools` |
| GTK / libadwaita nativos | 4.22.5 / 1.9.4 | `pkg-config --modversion gtk4 libadwaita-1` |
| GNOME Sdk 50 | gtk 4.22.5, libadwaita 1.9.4, GLib 2.88.4 | `flatpak run --command=pkg-config org.gnome.Sdk//50 …` |
| GNOME Sdk 51 | gtk 4.24.1, libadwaita 1.10.0, GLib 2.90.1 | `flatpak run --command=pkg-config org.gnome.Sdk//51 …` |

Resultados:

- **Nativo:** `cargo build` correcto; `ENVY_SPIKE_AUTOQUIT=1 ./target/debug/envy-spike` imprime `runtime gtk 4.22.5 | libadwaita 1.9.4` y `window mapped=true dialog type=AdwAlertDialog`, con salida 0.
- **Flatpak (GNOME 51):** `flatpak-builder` compila en release con rustc 1.98.0; ejecutado en el sandbox imprime `runtime gtk 4.24.1 | libadwaita 1.10.0` y `window mapped=true dialog type=AdwAlertDialog`.
- **Observaciones:** (1) el build del spike usó red (`--share=network`); Flathub exige fuentes Cargo offline, que ENV-T077 resolverá con `flatpak-cargo-generator`. (2) Bajo `flatpak-builder --run` GTK avisa de que no encuentra el bus de accesibilidad; es propio de ese modo de ejecución y debe comprobarse con `flatpak run` en ENV-T054/ENV-T073. (3) No se probó compilar con Rust 1.92 (requeriría instalar otro toolchain).

<a id="d-07"></a>
#### D-07 — App ID, propietario e identidad del proyecto — **RESUELTA**
- **Resolución (2026-12-05, usuario):** app ID `io.github.oscar503sv.Envy` (propietario del repositorio en GitHub). Se usa desde ENV-T033 en GApplication, GResource, desktop, metainfo, icono y manifiesto Flatpak.
- **Contexto:** PRD §13: `io.github.<owner>.Envy` es provisional; hay que verificar el nombre en tiendas/repositorios.
- **Impacto:** el app ID aparece en GApplication, GResource, desktop, metainfo, gschema, icono y manifiesto. Cambiarlo tarde implica renombrados en muchos archivos y en la ruta de configuración del sandbox.
- **Fecha límite recomendada:** S07 (ENV-T033), 2027-01-04; **obligatoria:** S12 (ENV-T077), 2027-02-08 (ENV-T078 en S13).

<a id="d-08"></a>
#### D-08 — Confirmar licencia GPL-3.0-or-later — **RESUELTA**
- **Resolución (2026-11-20):** el usuario confirma GPL-3.0-or-later. Se añade el texto oficial de la GPL v3 en `LICENSE` y la licencia se declara en README y CONTRIBUTING.
- **Fecha límite:** antes de publicar cualquier repositorio público; como muy tarde S14 (ENV-T083), 2027-02-22.

<a id="d-11"></a>
#### D-11 — Subconjunto de sintaxis dotenv v0.1 — **RESUELTA**
- **Resolución (2026-11-20):** el usuario aprueba la propuesta siguiente. ENV-T006 la desarrolla en docs/SYNTAX.md con un fixture por regla; ENV-T010 la implementa.
  1. **Comillas dobles:** escapes reconocidos `\\`, `\"`, `\n`, `\r`, `\t`; cualquier otro `\X` se muestra literal. Los saltos de línea reales dentro de comillas se conservan como saltos reales. `$VAR`, `${VAR}` y `$(cmd)` son texto literal (nunca se expanden) y la UI avisa de que otras herramientas sí expanden `${…}`.
  2. **Comillas simples:** literales, sin escapes; un valor nuevo con `'` produce `NeedsConversion` hacia comillas dobles, solo con confirmación.
  3. **Sin comillas:** el valor termina en fin de línea o en ` #`; espacios finales no forman parte del valor (sufijo preservado); espacios internos sí. Valores nuevos con saltos de línea o espacios al inicio/final producen `NeedsConversion` hacia comillas dobles.
  4. **Tras la comilla de cierre** solo se aceptan espacios y un comentario opcional; cualquier otra cosa convierte la línea en `Raw`.
  5. **Comentarios:** `#` como primer carácter no blanco = línea de comentario. Comentario final solo si `#` va precedido de al menos un espacio o tabulador (`PASS=ab#cd` y `URL=…/#frag` conservan el `#` en el valor). Dentro de comillas, `#` es siempre contenido.
  6. **Comillas sin cerrar:** desde la línea que abre hasta EOF todo queda `Raw`, con diagnóstico visible ("Comillas sin cerrar en la línea N; el resto del archivo no es editable hasta corregirlo"). Bytes preservados.
  7. **BOM:** atributo del documento (`bom: bool`), fuera de cualquier nodo; se serializa primero; nunca se añade ni se quita.
  8. **Salto de línea de contenido nuevo:** estilo dominante por recuento (`LF`/`CRLF`/`CR`); empate → estilo del último terminador; sin terminadores → `LF`. El texto pegado se normaliza al estilo dominante, incluidos los saltos dentro de valores multilínea.
  9. **Newline final:** al insertar al final, si el archivo acababa en newline la línea nueva termina en newline; si no, se añade el terminador a la antigua última línea y la nueva queda sin newline final; archivo vacío → la línea nueva termina en `LF`. Al eliminar la última línea de un archivo sin newline final, se quita el terminador de la nueva última línea.
  10. **Otras reglas:** `export` + espacio(s)/tab + clave válida, preservado como prefijo (`export KEY` sin `=` → `Raw`); espacios alrededor de `=` y antes de la clave permitidos y preservados; `KEY=` es valor vacío editable; clave fuera de `^[A-Za-z_][A-Za-z0-9_]*$` o línea sin `=` → `Raw`; líneas vacías o solo con espacios → `Empty`.
- **Contexto:** PRD §13 deja abiertos `export`, escapes, comentarios finales y otros dialectos. ENV-T006 redacta la propuesta (docs/SYNTAX.md) con preguntas concretas, entre ellas:
  - Escapes admitidos en comillas dobles y si las simples son literales.
  - Cuándo un `#` sin comillas inicia comentario (¿exige espacio previo?).
  - Tratamiento de comillas sin cerrar (¿Raw solo de esa línea o hasta EOF?).
  - Representación del BOM en el modelo de nodos.
  - Salto de línea de contenido insertado o pegado (estilo dominante) y regla de newline final al añadir/eliminar la última línea.
- **Fecha límite:** S02 (ENV-T010), **2026-11-30**. ENV-T006 se entrega en S01 y ENV-T010 es la tercera tarea de S02, lo que deja 1–2 días de margen. Si no se aprueba a tiempo, se implementa la propuesta y se asume el riesgo de retrabajo (R-08).

- **Preguntas derivadas de ENV-T006 — RESUELTAS (2026-11-21):** el usuario aprueba los 16 valores por defecto tal como están. `docs/SYNTAX.md` §12 desarrolla cada una con opciones; el documento ya implementa el valor por defecto indicado.
  | # | Pregunta | Defecto propuesto |
  |---|---|---|
  | Q-01 | Nombre del tipo de nodo vacío: `Blank` (TD §5.1) o `Empty` (regla 10) | `Blank`; es el mismo tipo, solo cambia el texto de la regla 10 |
  | Q-02 | Qué cuenta como blanco | Solo espacio y tabulador; una línea con otros blancos Unicode es `Raw` |
  | Q-03 | `#` pegado a la comilla de cierre (`K="a"#c`) | `Raw`; se exige al menos un espacio o tabulador antes del `#` |
  | Q-04 | `CR` solitario dentro de un valor multilínea entre comillas | Cuenta como terminador (necesario para archivos solo-CR) |
  | Q-05 | Cómo se muestran los terminadores internos de un valor | Siempre como LF; al editar se escriben con el estilo dominante |
  | Q-06 | Cómo se escribe un LF en `Double` | `\n` en nodos de una línea, terminador real en nodos multilínea; un `\X` desconocido se reescribe `\\X` al editar |
  | Q-07 | Disparadores extra de `NeedsConversion` en `Unquoted` | Guarda de ida y vuelta: si la línea codificada no se relee igual, convertir a `Double` |
  | Q-08 | Comilla huérfana cerrada por accidente más adelante | Reglas literales sin heurística, con aviso de multilínea en la UI |
  | Q-09 | Qué terminadores cuentan para el estilo dominante | Todos los del archivo |
  | Q-10 | Insertar al final si la última región es `Raw` por comillas sin cerrar | Bloquearlo; solo se permite insertar antes de esa región |
  | Q-11 | En qué estilos se avisa de `${…}` | En los tres |
  | Q-12 | A dónde van los espacios tras `=` en un valor vacío | Al prefijo, salvo que haya comentario final (entonces al sufijo) |
  | Q-13 | Granularidad de una región `Raw` multilínea | Un solo nodo |
  | Q-14 | BOM fuera del offset 0 / archivo con solo BOM | Contenido ordinario / cuenta como vacío |
  | Q-15 | Líneas con U+0000 | `Raw` |
  | Q-16 | Barra invertida final en `Unquoted` | Literal, sin continuación de línea |

<a id="d-12"></a>
#### D-12 — Política de guardado cuando faltan garantías — **RESUELTA**
- **Contexto:** PRD §13 y TD §8.2/§16. Puntos a decidir tras ENV-T025:
  1. **Ventana de carrera residual:** en sistemas POSIX locales no hay reemplazo condicional atómico general; comprobación + reemplazo deja una ventana TOCTOU mínima (TD §8.2 ya lo reconoce). Además, en backends locales el etag de Gio suele derivarse del mtime (a verificar). Propuesta: hash + etag inmediatamente antes, reemplazo con etag, verificación posterior y **documentar la limitación** sin prometer atomicidad concurrente.
  2. **Permisos no conservados** (p. ej. 0600 → 0644): propuesta: tratarlo como error visible y no declarar éxito; restaurar el modo si es posible y verificable.
  3. **Sin reemplazo atómico** (p. ej. caída a escritura en el sitio): propuesta: bloquear el guardado normal y ofrecer Guardar como.
- **Fecha límite:** S05 (ENV-T028), **2026-12-21** (semana festiva). El spike ENV-T025 termina en S02 (2026-12-04).
- **Evidencia del spike ENV-T025 (2026-11-22, GLib 2.88.4, btrfs y tmpfs; [informe](spikes/ENV-T025-gio-save.md)):**
  1. *Ventana TOCTOU:* confirmada. Gio compara el etag una sola vez, al abrir el stream; un cambio externo entre esa comprobación y el `rename` se pierde sin error (en la ruta en el sitio, el contenido se mezcla). El etag local es `sec:usec:nsec` del mtime: no detecta contenido cambiado con mtime restaurado ni cambios de permisos, así que el hash es obligatorio. La propuesta (hash + etag antes, replace con etag, verificación posterior, limitación documentada como "detección best-effort, no exclusión mutua") es viable.
  2. *Permisos:* con `FileCreateFlags::NONE` y ruta rename se conservan 0600/0640/0644/0755 y el grupo propio; `REPLACE_DESTINATION` los pierde (0600 → 0644). La propuesta (verificar, restaurar o error visible) se mantiene como red de seguridad.
  3. *Sin reemplazo atómico:* riesgo P0 confirmado. Con directorio padre sin escritura, enlace duro, symlink o `fchown` imposible, Gio hace `ftruncate` y escribe en el mismo inodo sin señal en la API (el archivo queda a 0 bytes desde el open). Solo se puede evitar con un pre-vuelo antes de guardar: bloquear y ofrecer Guardar como.
  - Recomendación del spike: aceptar 1–3 tal como se proponen, tratar los enlaces duros como los symlinks (D-34) y decidir si se documenta o se copia la pérdida de xattr/ACL/etiqueta SELinux en la ruta rename. Pendiente de aprobación del usuario.
  - **Revisión de seguridad de la recomendación (2026-11-22):** bloquea su aprobación tal como está. Cambios necesarios, ya trasladados a ENV-T027/T028/T067: no usar `replace_contents` (ante un error de escritura renombra el temporal truncado sobre el original), sino `replace` + cancelación antes de `close`; `FileCreateFlags::PRIVATE` siempre (el temporal nace legible por otros con `NONE`); pre-vuelo con uid **y** gid; archivo borrado ⇒ conflicto; sin `chmod` hacia modos más permisivos. Queda una decisión abierta: mitigar la carrera tras el pre-vuelo en directorios escribibles por terceros con un pre-vuelo de "directorio seguro" o con un backend local basado en descriptores (`rustix`), ver la nota de ENV-T028.
  - **Resuelto (2026-11-22, usuario):** para v0.1 se usa el pre-vuelo de "directorio seguro": el directorio padre debe pertenecer al euid o a root y no ser escribible por grupo u otros, salvo que tenga sticky; si no se cumple, se bloquea Guardar y se ofrece Guardar como. El backend local con descriptores (`rustix`) queda como mejora posterior, solo si hace falta. 
- **Resolución (2026-11-22, usuario):** se aprueba D-12 con las correcciones de la revisión de seguridad:
  1. *Cambios externos:* detección best-effort, no exclusión mutua. Hash + etag justo antes (cambio o archivo inexistente ⇒ conflicto, sin escribir); `File::replace(Some(etag), make_backup = false, FileCreateFlags::PRIVATE)` + `write_all`; ante cualquier error, cancelar y cerrar con el `Cancellable` (original intacto, sin temporal). No se usa `replace_contents` ni `REPLACE_DESTINATION`. La ventana residual se documenta en la ayuda.
  2. *Permisos:* verificación posterior de contenido, inodo, modo, uid y gid contra el `lstat` del pre-vuelo; cualquier diferencia ⇒ error visible, nunca éxito. Solo se corrige automáticamente un permiso hacia uno más restrictivo, nunca más permisivo.
  3. *Sin reemplazo atómico:* pre-vuelo obligatorio (archivo regular no symlink, `nlink == 1`, archivo y directorio escribibles, uid propio **y** gid en los grupos del proceso, directorio seguro); si falla, se bloquea Guardar y se ofrece Guardar como. Guardar como pasa por el mismo `lstat` y pre-vuelo.
  - *xattr/ACL/SELinux:* se comparan en la verificación posterior (ACL de acceso y etiqueta SELinux); si cambian, error visible. No se copian en v0.1.
- **Revisión (2026-11-22, usuario), tras la revisión de seguridad de ENV-T028:** se sustituye la escritura con `gio::File::replace` por una escritura local propia basada en descriptores con `libc` (sin dependencias nuevas). Motivo (hallazgo H-1): si GIO no puede crear su temporal (EMFILE, inodos agotados, cuota, LSM), cae en silencio a truncar el original y escribir en el sitio; un fallo posterior deja el `.env` vacío o parcial sin recuperación, y el pre-vuelo no puede evitarlo. La nueva ruta crea el temporal en el mismo directorio (anclado por descriptor), copia uid/gid/modo, escribe, hace `fsync` y renombra de forma atómica (`renameat`); si algo falla, el original nunca se toca. Se mantienen el pre-vuelo, la comparación de la versión completa y la verificación posterior de 1–3. Gio se sigue usando para lectura, metadatos, monitor y URIs.

- **Revisión (2026-11-22, usuario), tras la re-revisión de ENV-T028; se implementa en ENV-T030:** (a) un ancestro que sea symlink se acepta solo si pertenece a root y está en un directorio de root no escribible por otros (caso de Fedora Atomic, `/home` → `var/home`); cualquier otro ancestro symlink sigue bloqueando el guardado. (b) Al abrir un archivo se borran los temporales propios y antiguos de su carpeta (`^\.envy-[0-9a-f]{16}\.tmp$`, mismo dueño, sin otros enlaces) que dejó una caída o una pérdida de permisos; `O_TMPFILE` + `linkat` queda como mejora a evaluar en ENV-T067 (requiere validar el FUSE del portal).
- **Revisión (2026-12-12, usuario), durante ENV-T082:** se amplía (a). Un ancestro symlink también se acepta si pertenece al mismo usuario que la carpeta que lo contiene, esa carpeta es del usuario y nadie más puede escribir en ella (sin bits de escritura de grupo u otros; las carpetas con sticky, como `/tmp`, siguen excluidas). Motivo: dentro del sandbox de Flatpak, `/run/user/<uid>/doc` es un enlace del usuario hacia el montaje del document portal, y la regla de solo root bloqueaba todo guardado por el portal. Solo el dueño de la carpeta (o root) puede crear o cambiar ese enlace, así que vale lo mismo que la carpeta, en la que `safe_directory` ya confiaba; las carpetas detrás del enlace se siguen validando. También afecta al nativo: guardar a través de un enlace propio (por ejemplo, `~/proyectos` → otro disco) deja de pedir Guardar como. La revisión de seguridad no encontró ataques nuevos; la detección de alias de Guardar como no cambia porque compara dispositivo e inodo.

<a id="d-19"></a>
#### D-19 — Política de acceso a carpetas en Flatpak — **RESUELTA**
- **Contexto:** PRD §13, §8.9; TD §12. Depende del spike ENV-T054.
- **Opciones:** (a) solo portales (selección de carpeta + persistencia del document portal); (b) portales + permiso ampliado documentado y justificado (p. ej. `--filesystem=home`), nunca silencioso; (c) Workspace limitado en Flatpak con limitaciones comunicadas.
- **Recomendación:** (a) si el spike lo valida; si no, presentar (b)/(c) al usuario con trade-offs. Bloquea el release Flatpak con Workspace (TD §16).
- **Fecha límite:** S10 (ENV-T055), **2027-01-25**. El spike ENV-T054 termina en S03 (2026-12-11).
- **Evidencia ENV-T054 (2026-11-22):** [informe del spike](spikes/ENV-T054-flatpak-portals.md). Con finish-args sin ningún `--filesystem`, funcionan: elegir carpeta por el portal, enumerarla recursivamente, escribir con la estrategia de D-12 y reabrirla sin diálogo tras reiniciar la app y los portales. Limitaciones: (1) dentro del sandbox no llega ningún evento de `GFileMonitor` por ediciones hechas desde el host; (2) la concesión está ligada al inodo y se pierde si la carpeta se borra y se recrea; (3) abrir un archivo suelto no da acceso a sus hermanos.
- **Resolución (2026-11-22):** el usuario aprueba la opción **(a)**, solo portales, con estas condiciones:
  1. finish-args: `--share=ipc --socket=wayland --socket=fallback-x11 --device=dri`, sin `--filesystem`.
  2. Referencia persistente = ruta del document portal; se muestra la ruta del host leída del xattr `document-portal.host-path`.
  3. Si la referencia falla al arrancar (`NotFound`), estado «acceso retirado» con la acción «Volver a elegir la carpeta».
  4. En Flatpak, la detección de cambios externos combina `GFileMonitor` con sondeo por etag/hash al recuperar el foco y con un temporizador mientras hay documentos abiertos (afecta a ENV-T031).
  5. Comparar con `.env.example` o descubrir hermanos exige haber elegido la carpeta; con un archivo suelto se ofrece elegirla.
  6. El sondeo nunca actualiza la línea base de D-12: solo marca «cambiado externamente». La base solo cambia al recargar, al fusionar o tras un guardado propio verificado; nunca se recarga sola con cambios sin guardar, y el sondeo se pausa durante un guardado propio.
  7. El pre-vuelo de D-12/D-34 se aplica igual dentro del sandbox. Un gid no mapeado (65534) cuenta como no conservable. Limitaciones documentadas del modo Flatpak: la etiqueta SELinux y el directorio padre de un archivo suelto no son verificables, y un symlink abierto como archivo suelto llega ya resuelto por el portal.
  8. El xattr `document-portal.host-path` solo se lee en rutas bajo `/run/user/<uid>/doc/`, se relee en cada apertura (no se persiste) y se muestra con caracteres de control y bidi escapados; si falta, se muestra el nombre base.
  9. Mensajes distintos para «la carpeta cambió o se recreó» y «acceso retirado», ambos con «Volver a elegir la carpeta». Aviso antes de guardar como Workspace una carpeta que sea `$HOME` o la raíz de un montaje. «Olvidar carpeta» no promete revocar el acceso del sandbox.
  10. Los URIs recibidos por CLI se rechazan si su esquema no es `file`.
- **Ampliación de la condición 7 (2026-11-22, usuario), tras la re-revisión de ENV-T028:** la etiqueta SELinux no es observable dentro del sandbox en ninguna ruta del document portal, así que la exención se aplica a todo archivo bajo el portal, también dentro de carpetas compartidas, no solo a archivos sueltos. Limitación documentada: un `.env` de una carpeta compartida con etiqueta propia (p. ej. `container_file_t` con categorías MCS) puede quedar con la etiqueta por defecto del directorio tras guardar desde Flatpak; en el host se sigue rechazando.
- **Revisión de seguridad (2026-11-22):** veredicto REVIEW, sin hallazgos críticos ni altos. finish-args aprobables tal cual. F2 (caché del FUSE) se descartó con medición; F1 se midió y da las condiciones 6–7; el resto queda recogido en las condiciones 8–10. Detalle en el §4 del [informe](spikes/ENV-T054-flatpak-portals.md).

<a id="d-20"></a>
#### D-20 — Asociación de archivos (MIME) y CLI en Flatpak — **RESUELTA**
- **Resolución (2026-12-12, usuario):** tipo MIME propio. GNOME clasifica `.env`, `.env.local` y `prod.env` como `text/plain` (comprobado con shared-mime-info 2.4), así que Envy instala `application/x-dotenv` con los patrones `.env`, `.env.*` y `*.env`, y el `.desktop` declara solo ese tipo. Envy nunca declara `text/plain`. El `.desktop` del Flatpak usa `@@u %U @@` (evidencia de ENV-T054). El flujo CLI en Flatpak se documenta aparte (ENV-T081).
- **Contexto:** PRD §7.1, TD §9: no reclamar `text/plain` genérico. Puede requerir definir un tipo MIME propio por patrón de nombre o limitarse a "Abrir con".
- **Recomendación:** decidir con la evidencia de ENV-T054 y validar en ENV-T081; documentar el flujo CLI Flatpak (`flatpak run` con reenvío de archivos) como experiencia separada (PRD US-01).
- **Evidencia ENV-T054 (2026-11-22):** `flatpak run --file-forwarding <app> @@ <ruta> @@` entrega archivos y carpetas como rutas del document portal, con la ruta del host disponible en el xattr. Una ruta plana sin reenvío falla con `NotFound`. El `.desktop` debe usar `@@u %U @@` ([informe](spikes/ENV-T054-flatpak-portals.md), casos 9–10).
- **Fecha límite:** S13 (ENV-T081), 2027-02-15.

### 2.3 Decisiones de planificación y de implementación

<a id="d-02"></a>
#### D-02 — Capacidad semanal real — **RESUELTA**
- **Resolución:** **41 h/semana brutas**, confirmadas por el usuario (comunicado por el coordinador el 2026-11-20). Con la reserva del 20 % (D-35) quedan 32,8 h netas por semana (26,24 h en las semanas festivas).
- **Efecto:** plan v2 de 15 sprints con v0.1.0 estimada el 2027-03-05 (plan v1 con 15 h supuestas: 38 sprints, 2027-08-13). Las estimaciones por tarea no cambian (88 tareas / 417 h).
- **Seguimiento:** la sostenibilidad de este ritmo se vigila como riesgo R-17; si la capacidad real observada difiere, se replanifica con el valor real.

<a id="d-03"></a>
#### D-03 — Festivos y ausencias — **RESUELTA**
- **Resolución (2026-11-20):** el usuario confirma el supuesto: solo se descuentan el 2026-12-25 y el 2027-01-01. El calendario de SPRINT_PLAN no cambia.
- **Supuesto:** solo se descuentan el 2026-12-25 y el 2027-01-01 (1 día cada uno, es decir 8,2 h brutas por semana festiva). El plan v2 termina el 2027-03-05, antes de Semana Santa 2027; no se han considerado festivos regionales ni ausencias. Con 41 h/semana es probable que el usuario quiera más días libres en Navidad: confirmar el calendario personal (afecta a S05–S06 y a DG-4/DG-5).

<a id="d-04"></a>
#### D-04 — Semántica de prioridades en el backlog
- **Propuesta:** usar la semántica del PRD §5 (P0 seguridad/corrección, P1 experiencia esencial, P2 Workspace; todas en el MVP). Las tareas habilitadoras heredan la prioridad más alta de lo que desbloquean.

<a id="d-09"></a>
#### D-09 — Sistema de build: Cargo + build.rs o Meson — **RESUELTA**
- **Contexto:** TD §4 muestra una estructura solo con Cargo; las apps GNOME suelen usar Meson para instalar desktop/metainfo/gschema/iconos y traducciones.
- **Opciones:** (a) Cargo + build.rs (glib-build-tools) + instalación desde el manifiesto Flatpak; (b) Meson envolviendo Cargo.
- **Recomendación:** se propone en ENV-T001 con evidencia. (a) es más simple al principio; (b) simplifica i18n e instalación nativa.
- **Resolución (2026-11-21):** el usuario aprueba la propuesta de ENV-T001: **(a) Cargo + `build.rs`**, con revisión obligatoria en ENV-T078/ENV-T080.

  | Criterio | (a) Cargo + build.rs | (b) Meson envolviendo Cargo |
  |---|---|---|
  | Arranque (S01–S06, núcleo sin UI) | `cargo build/test/clippy` directos; nada que mantener | Capa extra sin beneficio mientras no hay datos que instalar |
  | GResource / `.ui` | `glib-build-tools` en `build.rs` | `gnome.compile_resources` |
  | desktop, metainfo, gschema, iconos | Comandos `install` en el manifiesto Flatpak (y validaciones en CI) | Reglas de instalación nativas + tests `desktop-file-validate`/`appstreamcli` integrados |
  | i18n (gettext) | Catálogos de la UI vía crate `gettext-rs`; traducir desktop/metainfo exige `msgfmt` en manifiesto/CI | Módulo `i18n` estándar de GNOME: lo cubre todo |
  | Instalación nativa (`make install`-like) | No soportada (fuera del objetivo: la distribución es Flatpak) | Soportada |
  | Herramientas (rust-analyzer, CI de Rust) | Funcionan sin configuración | Funcionan, pero el build oficial pasa por `meson`/`ninja` |

  Motivo: la distribución objetivo es Flatpak (PRD §9), los primeros seis sprints son núcleo puro sin datos instalables, y el spike demuestra que el manifiesto puede compilar con `cargo` directamente. Criterio de reapertura: si ENV-T080 necesita traducir desktop/metainfo, o si se decide soportar instalación nativa, migrar a (b) antes de ENV-T078; coste estimado bajo porque el código Rust no cambia.
- **Fecha límite:** S07 (ENV-T033), 2027-01-04. Propuesta producida por ENV-T001 en S01.
- **Confirmación (2026-12-12, usuario):** D-09 no se reabre. El `.desktop` y el metainfo se traducen con `msgfmt --desktop` y `msgfmt --xml` dentro del manifiesto Flatpak; se mantiene Cargo + `build.rs` y no hay instalación nativa.

<a id="d-13"></a>
#### D-13 — Política única de undo (Ctrl+Z en campos)
- **Contexto:** TD §6.2 exige evitar dos historiales contradictorios (el del widget GTK y el de Envy). Lo resuelve el spike ENV-T039.
- **Fecha límite:** S08 (ENV-T037), 2027-01-11. El spike ENV-T039 se ejecuta en S07.
- **RESUELTA (2026-12-06), tras el spike ENV-T039:** un único historial, el de Envy.
  - Los widgets de texto (`GtkText`, el delegado de `AdwEntryRow`, `GtkTextView`) se crean con su undo local desactivado (`set_enable_undo(false)`).
  - Ctrl+Z, Ctrl+Shift+Z y Ctrl+Y son acciones de ventana (`win.undo`, `win.redo`) sobre `DocumentSession::undo/redo`, habilitadas según `can_undo/can_redo`. Con GTK 4.22.5 y libadwaita 1.9.4 los atajos llegan a la ventana aunque el foco esté en el campo; comprobado con eventos en Broadway y a mano en GNOME Wayland.
  - **Política a** para el texto sin confirmar: el primer Ctrl+Z devuelve el campo con foco a su valor confirmado sin tocar el historial; el siguiente deshace en el historial. Rehacer con un borrador en foco no cambia nada. Se descartó la política b (confirmar y deshacer) porque puede sustituir la rama de rehacer por una edición que el usuario nunca confirmó.
  - **Granularidad:** una edición de campo se confirma con Enter o con el botón de aplicar y produce un solo `SetValue`. Salir de la fila descarta el borrador; la UI final debe hacer visible ese descarte (por ejemplo, Escape para descartar y un indicador de borrador pendiente). En el editor multilínea, Guardar confirma un solo `SetValue`.
  - **Diálogos modales:** mientras hay uno abierto, las acciones de historial de la ventana se suspenden; el diálogo no tiene historial propio.
  - **Recarga externa con la sesión limpia:** el historial se conserva hasta que el usuario acepta recargar; al aceptar empieza un historial nuevo sobre la versión externa, porque los comandos anteriores se calcularon sobre otro contenido. Sustituye a la recarga automática actual (nota del QA de ENV-T029) y se implementa con el flujo de conflictos (ENV-T042).

<a id="d-21"></a>
#### D-21 — Alcance de traducciones e idioma fuente de la UI — **RESUELTA**
- **Resolución (2026-12-12, usuario):** cadenas fuente en inglés y traducción al español completa en v0.1, que también sirve como traducción de prueba de ENV-T080. Se aprueba la dependencia `gettext-rs` con la feature `gettext-system` (libintl de glibc): GTK traduce las plantillas `.ui` con el gettext de C, por lo que hacen falta `bindtextdomain` y `textdomain`.
- **Contexto:** PRD §11 hito 4 pide "traducciones preparadas"; no dice qué idiomas se entregan.
- **Recomendación:** cadenas fuente en inglés (convención GNOME), infraestructura gettext preparada; incluir traducción al español solo si hay holgura y se aprueba.
- **Fecha límite:** S13 (ENV-T080), 2027-02-15.

<a id="d-22"></a>
#### D-22 — Qué significa "v0.1.0 publicada" — **RESUELTA**
- **Contexto:** la distribución objetivo es Flathub, pero la revisión de Flathub no depende del proyecto.
- **Recomendación:** v0.1.0 = etiqueta + notas + artefactos (código fuente y bundle Flatpak) con el manifiesto validado por `flatpak-builder-lint`; el envío a Flathub se hace a continuación y su aceptación **no** forma parte de la fecha estimada.
- **Fecha límite:** S14, 2027-02-22.
- **Resolución (2026-12-12, usuario, en ENV-T084):** se aprueba la recomendación. Ver D-61 para el envío a Flathub.

<a id="d-23"></a>
#### D-23 — Plataforma de CI
- **Supuesto:** GitHub Actions (coherente con el app ID provisional `io.github.*`). Confirmar.
- **Fecha límite:** S02 (ENV-T003), 2026-11-30.
- **RESUELTA (2026-11-22):** GitHub Actions. Implementada en ENV-T003 (`.github/workflows/ci.yml` + `deny.toml` con cargo-deny).

<a id="d-24"></a>
#### D-24 — Adoptar `proptest` como dev-dependency
- **Contexto:** TD §3 la marca como opcional. El parser es la pieza P0 más crítica.
- **Recomendación:** adoptarla (solo en tests).
- **Fecha límite:** S02 (ENV-T013), 2026-11-30.
- **RESUELTA (2026-11-22):** se adopta `proptest` como dev-dependency (solo tests); se añade en ENV-T013. El usuario aprobó también añadir `gio` en la capa de infraestructura para el spike ENV-T025.

<a id="d-25"></a>
#### D-25 — Implementación del hash de versión — **RESUELTA**
- **Opciones:** (a) crate `sha2` en el núcleo (mantiene ADR-002 sin GLib en domain); (b) `glib::Checksum` en infraestructura (sin dependencia nueva, pero el hash queda fuera del núcleo puro).
- **Recomendación:** decidir en ENV-T026 revisando qué hay ya en el árbol de dependencias.
- **Fecha límite:** S04 (ENV-T026), 2026-12-14.
- **RESUELTA (2026-11-22):** opción (a). Se añade `sha2 = "0.11"` (MIT OR Apache-2.0, MSRV 1.88) como dependencia del núcleo en ENV-T026, de modo que `FakeStorage` y el dominio calculan el hash sin GLib (ADR-002). El usuario confirmó también `gio` como dependencia de producto en la capa de infraestructura (ENV-T027).

<a id="d-32"></a>
#### D-32 — Edición de Rust y MSRV — **RESUELTA**
- **Resolución (2026-11-20):** aprobada la edición 2024 sobre Rust estable. ENV-T001 fija el MSRV concreto y verifica que la extensión rust-stable del SDK Flatpak la soporta; si no la soporta, se vuelve a consultar.
- **Contexto:** TD §3: edición 2024 "si el toolchain objetivo la soporta". Se confirma en ENV-T001 junto con la extensión rust-stable del SDK Flatpak.
- **Verificación ENV-T001 (2026-11-21):** la edición 2024 compila en el host (rustc 1.95.0) y en el SDK Flatpak (rust-stable 26.08, rustc 1.98.0). **MSRV propuesto: 1.95** (`rust-version = "1.95"`), la versión más baja probada; el suelo impuesto por `gtk4`/`glib` 0.22 es 1.92, pero no se ha compilado con ella. **MSRV 1.95 aprobado por el usuario (2026-11-21).**
- **Fecha límite:** S01.

<a id="d-35"></a>
#### D-35 — Mantener la reserva del 20 % con 41 h/semana
- **Contexto:** al pasar a 41 h/semana se revisa si el 20 % de reserva (8,2 h/semana) sigue siendo adecuado.
- **Propuesta:** mantenerla. La revisión humana de la salida de los agentes, la planificación semanal y la coordinación crecen con el volumen de trabajo; además, a este ritmo la fatiga reduce la calidad de la revisión (R-17). No se reduce para "ganar" calendario.
- **Estado:** propuesto (aplicado en el plan v2).

<a id="d-33"></a>
#### D-33 — Presentación de archivos con UTF-8 no válido — **RESUELTA**
- **Resolución (2026-12-05, usuario):** página de estado explicativa sin mostrar contenido; el archivo no se modifica.
- **Contexto:** PRD US-02: se rechaza la edición estructurada indicando la razón.
- **Recomendación:** página de estado explicativa sin mostrar contenido (evita una visualización con pérdida); el archivo no se toca.
- **Fecha límite:** S07 (ENV-T041), 2027-01-04.

<a id="d-34"></a>
#### D-34 — Enlaces duros — **RESUELTA**
- **Contexto:** el PRD no menciona enlaces duros. Si el spike confirma que el reemplazo por renombrado los rompe, hay que decidir entre documentarlo como limitación o tratarlos como los enlaces simbólicos (aviso). No se planifica trabajo hasta conocer el resultado.
- **Fecha límite:** S05, 2026-12-21.
- **Evidencia (ENV-T025):** con `NONE` Gio no rompe el enlace pero escribe en el sitio tras `ftruncate` (no atómico); con `REPLACE_DESTINATION` lo rompe y pierde modo y grupo.
- **Resolución (2026-11-22, usuario):** los enlaces duros (`nlink > 1`) se tratan como los symlinks: aviso, bloqueo del guardado normal y Guardar como (coherente con D-12.3). El trabajo cae en el pre-vuelo de ENV-T028.

<a id="d-36"></a>
#### D-36 — Alcance de la auditoría de secretos sin `tracing` — **RESUELTA**
- **Contexto:** ENV-T070 pide capturar los logs de `tracing` a nivel TRACE, pero al llegar a S06 el núcleo no usa `tracing` ni ningún sistema de logs: no es dependencia y no hay llamadas.
- **Opciones:** (a) auditar sin `tracing`, con las salidas que sí existen y un candado contra logs nuevos; (b) introducir `tracing` ahora e instrumentar el núcleo; (c) posponer ENV-T070 hasta T075.
- **Resolución (2026-11-29, usuario):** (a). ENV-T070 prueba con el centinela el `Display`/`Debug` de todos los errores y tipos públicos, los mensajes de panic y los logs de GLib/GIO capturados con un escritor de logs. Añade un candado: `disallowed-macros` de Clippy contra `print!`, `eprintln!`, `dbg!` y similares en `src/`, y una prueba que falla si aparece `tracing` o `log` como dependencia sin revisar esta auditoría. `tracing` se introducirá más adelante con su propia revisión de privacidad.

<a id="d-37"></a>
#### D-37 — Recarga externa con la sesión limpia — **RESUELTA**
- **Contexto:** PRD §7.3 pide recargar solo y avisar con «Recargado»; D-13 pide conservar el historial hasta que el usuario acepte recargar (ENV-T042).
- **Resolución (2026-12-06, usuario):** según el historial. Sin historial (no hay nada que deshacer ni rehacer desde que se abrió o recargó): recarga automática y toast «Recargado». Con historial: banner «El archivo cambió en disco» con el botón Recargar; al aceptar empieza un historial nuevo.

- **Aclaración (2026-12-06, revisión de ENV-T042):** la recarga automática solo se aplica a eventos del monitor; el sondeo (foco o temporizador del portal) muestra el banner, por D-19.6. Un borrador sin confirmar cuenta como historial: con un borrador abierto tampoco se recarga sola.

<a id="d-38"></a>
#### D-38 — Cambio externo solo de metadatos con cambios sin guardar — **RESUELTA**
- **Contexto:** con ediciones sin guardar, un `touch` o `chmod` deja el contenido idéntico pero cambia la versión del disco, y el siguiente guardado acaba en conflicto. D-14 no ofrece sobrescribir.
- **Resolución (2026-12-06, usuario):** banner «El archivo cambió en disco sin diferencias de contenido» con el botón Continuar. Al pulsarlo se vuelve a leer el archivo, se comprueba que el hash sigue igual que la línea base y se adopta esa versión como nueva base. Es una aceptación explícita del usuario, así que no contradice D-19.6, y nunca se escribe sobre contenido que el usuario no ha visto. Si el contenido cambió entretanto, se trata como un conflicto normal.

<a id="d-39"></a>
#### D-39 — Clave repetida al agregar una variable — **RESUELTA**
- **Resolución (2026-12-06, usuario):** se permite. La variable se agrega al final y el diálogo muestra un aviso no bloqueante «Esta clave ya existe» (ENV-T045).

<a id="d-40"></a>
#### D-40 — Confirmación al eliminar una variable — **RESUELTA**
- **Resolución (2026-12-06, usuario):** sin diálogo. Se elimina y aparece un toast «Variable eliminada» con el botón Deshacer, que usa el historial único de D-13 (ENV-T045). Ctrl+Z en la ventana llega con ENV-T046.


<a id="d-41"></a>
#### D-41 — Contenido mostrado al abrir un enlace simbólico — **RESUELTA**
- **Contexto:** la primera versión de ENV-T043 abría el enlace en solo lectura con el contenido de su destino. La revisión de seguridad lo marcó como MEDIUM: un `.env` descargado puede apuntar a otro archivo de secretos legible por el usuario y mostrarlo sin que lo haya elegido, en contra de PRD §8.5 («una nueva selección autorizada») y TD §8.2 («no se sigue inadvertidamente»).
- **Opciones:** (a) solo aviso, sin leer el destino; (b) vista previa en solo lectura.
- **Resolución (2026-12-06, usuario):** (a). Abrir un enlace muestra una ventana de aviso sin contenido, con «Elegir destino…»; el destino solo se lee cuando el usuario lo elige en el selector, y entonces sigue el flujo normal de apertura.

<a id="d-42"></a>
#### D-42 — Borradores sin confirmar al guardar y al cerrar — **RESUELTA**
- **Contexto:** QA de ENV-T038: Ctrl+S con un borrador en una fila guardaba sin él y mostraba «Saved»; al cerrar, un borrador podía perderse sin aviso.
- **Resolución (2026-12-06, usuario):** un borrador cuenta como cambio sin guardar. Al cerrar, «Guardar» lo confirma y guarda, y «Descartar» lo tira. Ctrl+S confirma primero el borrador y después guarda; si el borrador no es válido (o exige la conversión de comillas), no se guarda y se avisa.

<a id="d-43"></a>
#### D-43 — Cerrar durante un guardado y salir con varias ventanas — **RESUELTA**
- **Resolución (2026-12-06, usuario):** mientras se guarda, cerrar no hace nada salvo un toast que pide esperar; no hay tiempo límite, para no abandonar una escritura a medias. Ctrl+Q recorre las ventanas con cambios y muestra el diálogo Guardar / Descartar / Cancelar en cada una; cancelar en cualquiera aborta la salida.
<a id="d-44"></a>
#### D-44 — Acceso al pegado de variables y valores en la vista previa — **RESUELTA**
- **Contexto:** ENV-T050. El PRD no asigna atajo al pegado de asignaciones, y Ctrl+V ya pega texto dentro de los campos; el criterio de la tarea exige que la vista previa no muestre valores en claro por defecto.
- **Resolución (2026-12-06, usuario):** «Paste Variables…» en el menú del documento con el acelerador Ctrl+Shift+V; Ctrl+V sigue siendo el pegado de texto de los campos. La vista previa oculta los valores y ofrece un interruptor «Mostrar valores», desactivado al abrir el diálogo y sin persistir (como D-17).
<a id="d-45"></a>
#### D-45 — Doble confirmación al sobrescribir con Guardar como — **RESUELTA**
- **Contexto:** QA de ENV-T040. Al elegir un archivo existente en Guardar como, el selector de GTK o el portal ya pide confirmar el reemplazo, y Envy vuelve a preguntar cuando su creación exclusiva falla.
- **Resolución (2026-12-07, usuario):** una sola confirmación. Si el usuario aceptó el reemplazo en el selector, Envy no vuelve a preguntar, pero sigue con el guardado seguro de D-12 y la comprobación de conflictos.

<a id="d-46"></a>
#### D-46 — Secretos dentro de comentarios y líneas no interpretadas — **RESUELTA**
- **Contexto:** QA y seguridad de ENV-T048. La máscara solo se aplica a las asignaciones; un `#DATABASE_PASSWORD=…` comentado o una línea `Raw` se ven en claro.
- **Resolución (2026-12-07, usuario):** se documenta como límite conocido, en las limitaciones y en la ayuda. Un comentario no es una variable y no hay forma fiable de saber qué parte es secreta.

<a id="d-47"></a>
#### D-47 — Identidad de un archivo abierto en el registro de ventanas — **RESUELTA**
- **Contexto:** QA y seguridad de ENV-T052. El registro identifica cada archivo por su URI sin canonizar, así que `/home` frente a `/var/home`, carpetas enlazadas o enlaces duros podían abrir el mismo archivo en dos ventanas.
- **Resolución (2026-12-07, usuario):** la identidad es (dispositivo, inodo), leída con NOFOLLOW al abrir. Si el archivo no existe o la identidad no se puede leer, se usa la URI como hasta ahora.

#### D-48 — Un archivo abierto a la vez en Workspace y Quick Edit — **RESUELTA**
- **Contexto:** ENV-T060. El Workspace mantiene en memoria varias sesiones (las modificadas sobreviven al cambiar de archivo) y TD §9 prohíbe dos sesiones divergentes del mismo archivo.
- **Resolución (2026-12-11, usuario):**
  1. Cada archivo vive en una sola ventana, identificado como en D-47. Si se elige en el Workspace un archivo abierto en una ventana de Quick Edit, el panel de contenido muestra «Abierto en otra ventana» con el botón «Mostrar ventana». Si Quick Edit pide un archivo que tiene el Workspace, se trae al frente el Workspace con ese archivo seleccionado.
  2. Al cerrar el Workspace con varios archivos modificados, un solo diálogo indica cuántos son, los lista por nombre y ofrece Guardar todo, Descartar todo y Cancelar.

#### D-49 — Persistencia y restauración de la última vista del Workspace — **RESUELTA**
- **Contexto:** ENV-T061. Sin argumentos, Envy debe restaurar la última vista accesible. El catálogo tiene `last_view` por proyecto, pero no dice cuál fue el último proyecto, y reescribir `projects.toml` en cada cambio de archivo mezcla estado volátil con configuración del usuario.
- **Resolución (2026-12-11, usuario):**
  1. La última vista se guarda en un archivo de estado aparte, `$XDG_STATE_HOME/envy/state.toml`, con la URI del último archivo abierto en el Workspace. `projects.toml` no se reescribe al cambiar de archivo. Un archivo de estado ilegible o corrupto se ignora sin afectar al catálogo.
  2. Al iniciar sin argumentos con proyectos, el último archivo se abre en el editor del Workspace si sigue siendo accesible. Si no existe, no hay permiso o ya no pertenece a ningún proyecto, se muestra el Workspace sin selección y sin mensaje de error.

#### D-50 — Cabeceras y punto de colapso del Workspace en ventana estrecha — **RESUELTA**
- **Contexto:** ENV-T062. La ventana tiene una sola `AdwHeaderBar` (Guardar y menú) sobre todo el contenido. Las páginas del `AdwNavigationSplitView` del Workspace no tienen cabecera, así que al colapsar no hay forma de volver del editor a la lista.
- **Resolución (2026-12-11, usuario):**
  1. Cabecera por panel, según el patrón de GNOME. Con el Workspace visible, la barra lateral tiene su propia cabecera (Agregar proyecto, Refrescar) y el editor la suya (nombre del archivo, Guardar, menú del documento y el botón Volver automático de `AdwNavigationSplitView`). La cabecera única de la ventana se queda para la bienvenida y Quick Edit, que no cambian.
  2. El split view se colapsa en una sola columna con un `AdwBreakpoint` `max-width: 600sp`.

#### D-51 — Sesiones limpias del Workspace — **RESUELTA**
- **Contexto:** ENV-T063, hallazgo de seguridad F2 de ENV-T060. Cada archivo abierto en el Workspace conserva su sesión (con los valores en memoria), su monitor y su entrada del registro hasta cerrar la ventana, y cada activación vuelve a leer todos los documentos.
- **Resolución (2026-12-11, usuario):** al cambiar de archivo, la sesión anterior se libera si no tiene cambios sin guardar (y no está guardándose ni en conflicto). Solo quedan la sesión activa y las modificadas, y solo esas se sondean o se vuelven a leer. Reabrir un archivo liberado lo vuelve a leer del disco.

#### D-52 — Listado del Workspace por carpeta con plazo — **RESUELTA**
- **Contexto:** ENV-T063, heredado de ENV-T059. Todo el catálogo se lista en un único `spawn_blocking`, así que una carpeta en un montaje colgado (NFS, FUSE) deja la barra lateral entera en «Loading…».
- **Resolución (2026-12-11, usuario):** cada carpeta (raíz y servicios) se lista por separado, con un plazo. Las que terminan se pintan en cuanto llegan; la que no responde a tiempo muestra un aviso recuperable con «Try Again», sin bloquear al resto.

#### D-53 — Varios fallos al abrir archivos desde la CLI — **RESUELTA**
- **Contexto:** ENV-T081, heredado de QA de ENV-T034. Con `envy a.env b.env`, cada archivo que falla abre su propio diálogo, todos iguales, y ninguno dice cuál falló porque el mensaje no puede llevar nombres ni rutas (PRD §8.2).
- **Resolución (2026-12-12, usuario):** los fallos de una misma apertura se agrupan en un único diálogo. El título lleva el recuento con plural (`ngettext`) y el cuerpo enumera cada motivo distinto una sola vez. No se muestran nombres ni rutas. Un único fallo conserva el diálogo actual.

#### D-54 — Opción `--version` — **RESUELTA**
- **Contexto:** ENV-T081, heredado de QA de ENV-T034. TD §9 solo pide `--help`, y `envy --version` hoy no se reconoce.
- **Resolución (2026-12-12, usuario):** se añade `--version`. Imprime «Envy» y la versión de `Cargo.toml` en la salida estándar y termina con código 0, sin abrir ventanas ni contactar con una instancia en marcha.

#### D-55 — Aviso de carpeta amplia en Flatpak — **RESUELTA**
- **Contexto:** ENV-T086, defecto D-002 de ENV-T082. En Flatpak, «Añadir proyecto» recibe la ruta del portal (`/run/user/<uid>/doc/…`) y la comparación con `$HOME` y con la raíz del montaje nunca coincide, así que D-19.9 no avisa. El sandbox expone la ruta del host en el xattr `user.document-portal.host-path`, pero no ve los montajes del host.
- **Resolución (2026-12-12, usuario):** en una ruta del portal se usa la ruta del host del xattr. Se avisa si es la carpeta personal o si es exactamente la raíz de un medio extraíble típico (`/run/media/<usuario>/<nombre>`, `/media/<usuario>/<nombre>` o `/mnt/<nombre>`). Si el xattr falta o no se puede leer, se avisa siempre. Otros montajes del host quedan como limitación documentada. Fuera del portal no cambia nada.

#### D-56 — Recuperar un proyecto o servicio sin acceso a su carpeta — **RESUELTA**
- **Contexto:** ENV-T086, defectos D-003 y D-004 de ENV-T082. Una carpeta recreada o con el acceso del portal retirado solo ofrece «Volver a intentar», que no la recupera, y el mensaje se recorta en la barra lateral.
- **Resolución (2026-12-12, usuario):** la fila de error muestra el mensaje completo en varias líneas. Si la carpeta falta, no es una carpeta o no tiene permiso, la fila ofrece «Elegir carpeta…»; «Volver a intentar» se mantiene para «no responde» y los demás errores. El menú ⋮ de proyectos y servicios añade «Cambiar carpeta…» siempre. Las dos acciones abren el selector de carpetas, aplican el aviso de D-55/D-19.9 y actualizan la URI conservando el identificador, el nombre, los servicios y las etiquetas (las URI de archivo de las etiquetas se reescriben con el prefijo nuevo). El portal no distingue «recreada» de «acceso retirado», así que basta un mensaje.

#### D-57 — Qué copia «Copy value» con un borrador abierto — **RESUELTA**
- **Contexto:** ENV-T075, defecto QE-13. PRD US-04 pide copiar el «valor editable actual», que es ambiguo cuando la fila tiene un borrador sin confirmar. Hoy se copia el valor confirmado.
- **Resolución (2026-12-12, usuario):** se copia lo que se ve. Si la fila tiene un borrador, se copia su texto tal como está en el campo; si no, el valor confirmado. Copiar no confirma ni descarta el borrador.

#### D-58 — El servicio rechaza ediciones en solo lectura — **RESUELTA**
- **Contexto:** ENV-T075, defecto QE-22. Solo la interfaz impide editar, deshacer y rehacer en una sesión de solo lectura; `DocumentSession` lo acepta.
- **Resolución (2026-12-12, usuario):** el servicio también lo rechaza con un error tipado, sin cambiar el documento ni el historial. La interfaz mantiene sus controles desactivados.

#### D-59 — Tope de líneas al abrir — **RESUELTA**
- **Contexto:** ENV-T075, heredado de seguridad de ENV-T034/T036. Un archivo de 8 MiB hecho solo de saltos de línea crea unos 8 millones de filas y la aplicación llega a ~2,5 GB de memoria.
- **Resolución (2026-12-12, usuario):** los archivos con más de 200 000 líneas no se abren. El error es tipado y el mensaje no incluye ruta ni contenido. El límite de 8 MiB se mantiene.

#### D-60 — Límite del historial y objetivos de rendimiento — **RESUELTA**
- **Contexto:** ENV-T075, heredado de ENV-T019, ENV-T046 y ENV-T074. El historial de deshacer no tiene límite: 1 000 ediciones seguidas sobre 20 000 líneas tardan 4,3 s.
- **Resolución (2026-12-12, usuario):** el historial guarda como mucho 1 000 pasos de deshacer y descarta los más antiguos. El estado «modificado» sigue siendo correcto aunque se descarten pasos. Se aprueban los objetivos de `docs/testing/PERFORMANCE_BASELINE.md` §7, salvo los marcados como objetivo de mejora (búsqueda con ~8 MiB y 1 000 ediciones con ~8 MiB), que quedan para después de v0.1.0.

<a id="d-61"></a>
#### D-61 — Envío a Flathub y política de IA — **RESUELTA**
- **Contexto:** ENV-T084. La política de IA de Flathub ([Requirements › Generative AI policy](https://docs.flathub.org/docs/for-app-authors/requirements)) prohíbe que los manifiestos de Flathub tengan contenido generado o asistido por IA, aunque se declare; exige declarar el código, la documentación y el empaquetado generados con IA (qué partes y en qué medida), y prohíbe que una herramienta o agente de IA abra o automatice el PR de envío o redacte sus textos, mensajes de commit y respuestas. Envy y `packaging/flatpak/` se escribieron con agentes de IA.
- **Resolución (2026-12-12, usuario):** se mantiene D-22. v0.1.0 = etiqueta + notas + código fuente + bundle Flatpak construido con el manifiesto del repositorio, que pasa `flatpak-builder-lint`. El envío a Flathub es un paso posterior del usuario, sin agentes: escribe él mismo el manifiesto de envío (con fuente git fijada a la etiqueta y al commit), abre el PR y declara el uso de IA en el código. Ningún agente prepara ni redacta ese PR.

## 3. Propuestas de cambio a PRD y TD (no aplicadas)

| # | Documento | Sección | Cambio propuesto | Decisión |
|---|---|---|---|---|
| C-01 | PRD | §6 US-06 | Precisar la regla de `.env.*` y la lista de exclusiones (o retirar el ejemplo `.env.example.txt`) | D-29 |
| C-02 | PRD | §5 / §6 US-01 | Añadir protección explícita al cerrar con cambios sin guardar | D-16 |
| C-03 | PRD | §6 US-05 | Fijar si existe la opción "Sobrescribir disco" en v0.1 | D-14 |
| C-04 | PRD | §13 | Registrar el subconjunto de sintaxis aprobado y enlazar docs/SYNTAX.md | D-11 |
| C-05 | PRD | §13 | Registrar la política de guardado sin garantías y la limitación TOCTOU | D-12 |
| C-06 | PRD | §6 US-07 | Precisar disponibilidad de la comparación con `.env.example` en Quick Edit/Flatpak | D-18 |
| C-07 | TD | §3, §10.2 | Subir la versión mínima de libadwaita a la que incluya `AdwAlertDialog` (≥ 1.5) o al runtime elegido | D-05 |
| C-08 | TD | §3, §11.2 | Resolver TOML vs GSettings | D-10 |
| C-09 | TD | §4 | Añadir `docs/SYNTAX.md`, `docs/testing/`, `examples/`, `po/` y el sistema de build elegido | D-09, D-11 |
| C-10 | TD | §8.2 | Documentar el resultado del spike de guardado y la garantía residual real | D-12 |
| C-11 | TD | §10.2 | Retirar o aplazar `AdwPreferencesDialog` si no hay preferencias en v0.1 | D-28 |
| C-12 | TD | §7.2 | Precisar la semántica de la sesión tras "Guardar como…" | D-27 |
| C-13 | TD | §5.1, §5.2 | Añadir `bom: bool` a `EnvDocument` y hacer que los spans de los nodos empiecen tras el BOM (lo exige D-11 regla 7; detectado en `docs/SYNTAX.md` §12.1) | D-11 |
| C-14 | TD | §5.1 | Definir el terminador de línea como parte explícita del nodo y la descomposición prefijo/valor/sufijo/terminador de `docs/SYNTAX.md` §4 (a concretar en ENV-T008) | D-11 |

<a id="4-propuestas-para-versiones-futuras-no-v010"></a>
## 4. Propuestas para versiones futuras (no v0.1.0)

Solo ideas que el propio PRD/TD sitúan fuera del MVP o que surgieron al planificar; **no** se planifican ni estiman para v0.1.0:

- Respaldos opt-in y explícitos (PRD §8.4).
- Reordenamiento de filas / drag & drop (PRD §2.2, TD §16).
- Iconos por servicio (PRD §2.2, TD §16).
- Comparación valor a valor entre entornos e histórico persistente (PRD §2.2).
- Merge asistido de conflictos (TD §7.3: v0.1 solo revisa).
- Recursos remotos/GVfs (PRD §9).
- Persistencia de la preferencia de ocultación por clave (D-17 opción b).
- Diálogo de atajos de teclado (no requerido por PRD §7.4).
