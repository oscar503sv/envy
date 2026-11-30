# Auditoría de secretos del núcleo — ENV-T070

**Fecha:** 2026-11-29  
**Alcance:** núcleo dotenv, servicios de sesión, monitor de archivos y almacenamiento local GIO. PRD §8.2, diseño técnico §13 y decisión D-36.

La prueba de integración introduce el centinela `ENVY_TEST_SENTINEL_9F2C` en claves, valores y rutas. Recorre asignaciones sin comillas, con comillas simples y dobles, multilínea, líneas crudas y UTF-8 inválido. Ejercita edición aceptada y rechazada, deshacer y rehacer, pegado con duplicados y líneas inválidas, conflictos, archivos reales, el monitor de archivos y URIs no locales o mal formadas. El detector de fugas busca el centinela como texto, como lista decimal de bytes, como hex contiguo en minúsculas y mayúsculas, y como lista hex con separadores y prefijo `0x`. Las aserciones identifican el caso sin volcar los datos.

## Captura en subproceso

La prueba principal no captura diagnósticos en su propio proceso. Lanza el mismo binario de pruebas con `--exact secrets_audit_child --ignored` y una variable de entorno con la ruta de una marca de finalización. El hijo hereda `G_MESSAGES_DEBUG=all` y `RUST_BACKTRACE=0`. El padre recoge la totalidad de `stdout` y `stderr` del hijo y busca el centinela en ambos. Si el hijo falla, el padre solo imprime un mensaje fijo: la salida del hijo nunca se muestra, porque podría contener material sensible en un caso futuro.

Dentro del hijo se instalan, en este orden:

1. Un hook de pánicos que guarda solo el mensaje del payload. Los flujos se ejecutan bajo `catch_unwind` y el hook anterior se restaura al terminar.
2. El manejador por defecto de GLib (`log_set_default_handler`), con una sonda `g_message!`, y después se desinstala. GLib ignora el manejador por defecto mientras hay un writer instalado, por eso se comprueba antes y por separado.
3. Un writer estructurado (`log_set_writer_func`, una sola vez por proceso). Registra todos los campos de cada mensaje y reenvía a `log_writer_default`, de modo que el mensaje sigue llegando al `stderr` real del hijo. Se comprueba con `g_message!` y con `log_structured!`.
4. Los manejadores de `g_print` (`set_print_handler`) y `g_printerr` (`set_printerr_handler`), cada uno con su sonda.

Cada canal tiene una sonda de control con texto fijo y la prueba falla si la sonda no aparece. El padre comprueba además que el mensaje estructurado reenviado aparece en la salida cruda, lo que demuestra que la captura de `stdout`/`stderr` funciona. Todos los buffers y la salida cruda pasan por el mismo detector.

### Canales cubiertos

| Canal | Cómo se comprueba |
|---|---|
| Pánicos del proceso hijo | Hook de pánicos + `catch_unwind`; sonda de pánico. |
| `g_log` clásico (`g_message!` y equivalentes) | `log_set_default_handler`; sonda antes de instalar el writer. |
| `g_log` con writer instalado y `log_structured!` | `log_set_writer_func`; sondas de mensaje y estructurada. |
| `g_print` | `set_print_handler`; sonda. |
| `g_printerr` | `set_printerr_handler`; sonda. |
| `stdout`/`stderr` crudo del hijo | El padre captura ambos flujos completos, incluido lo que el writer reenvía. |

### Canales no cubiertos

- GTK y libadwaita: la auditoría no inicializa la interfaz; queda para ENV-T075.
- Otros procesos (GVfs, portales, gestores de ventanas) y sus propios archivos de log.
- Volcados de memoria, `coredump` y depuradores.
- Destinos alternativos del writer de GLib (journald) distintos del `stderr` del hijo. En este entorno el writer predeterminado escribe en `stderr`.

## Inventario de superficies revisadas

| Superficie pública | Protección de la salida |
|---|---|
| `Redacted<T>` | `Debug` manual con marcador fijo. |
| `EnvDocument`, `EnvNode`, `NodeOrigin`, `NodeKind`, `AssignmentSyntax` | `Debug` derivado sobre bytes o claves en `Redacted`, directamente o a través de los tipos anidados. Los rangos y etiquetas son metadatos. |
| `EditRequest`, `EditCommand`, `TerminatorChange`, `SetValueOutcome`, `EditHistory` | `Debug` derivado sobre campos redactados, documentos y comandos. |
| `PastePlan`, `PasteEntry`, `StagedPaste` | `Debug` derivado sobre claves y asignaciones redactadas, documentos y comandos. |
| `DuplicateKey`, `KeyPresence`, `KeyComparison`, `KeyChange`, `ConflictSummary` | `Debug` derivado sobre claves redactadas o estructuras que las contienen. Los valores se usan para comparar y el resumen guarda estados y conteos. |
| `ResourceRef`, `ReadSnapshot`, `FileIdentity` | `Debug` derivado sobre URI, bytes o etiqueta SELinux redactados. |
| `DiskVersion` | `Debug` manual. Hash y ETag redactados. La identidad aplica su propia redacción. |
| `DocumentSession` | `Debug` manual con el nombre del tipo. Omite recurso, contenido, historial y snapshots. |
| `DomainError`, `InvariantViolation`, `EditError`, `NeedsConversion`, `ConversionReason`, `PasteError` | `Debug` derivado y `Display` de `thiserror`. Mensajes fijos, metadatos numéricos, enum de sintaxis o errores anidados con la misma política. |
| `StorageError`, `SessionError`, `MonitorUnavailable` | `Debug` derivado y `Display` de `thiserror`. El error de E/S conserva solo su categoría y el de verificación conserva solo el motivo. |
| `NodeKindTag`, `LineNumber` | `Debug` derivado y `Display` manual. Etiqueta fija o número de línea. |
| `NodeId`, `QuoteStyle`, `LineTerminator`, `PhysicalLine`, `ConversionPolicy`, `EncodeContext`, `EnvironmentLabel`, `PasteDecision`, `KeyChangeStatus`, `ParentDirectory`, `StorageCapabilities`, `PostWriteFailure`, `SaveAsTarget`, `ExternalChange`, `SaveOutcome`, `CheckTrigger`, `GioStorage`, `FakeSettings` | `Debug` derivado. Identificadores, metadatos, estados o diagnósticos sin contenido. |
| `FileMonitor`, `FakeStorage` | Tipos con estado interno sin `Debug` ni `Display`. |

La prueba aplica `Debug` normal, alternativo y hexadecimal (`{value:x?}`) a las estructuras y `Display` donde existe. Los accesores que devuelven datos deliberadamente, como `serialize`, `source`, `uri`, `expose` y el resultado del codec, requieren el mismo cuidado que la entrada original.

`FileMonitor::new` se ejecuta sobre un archivo real con nombre de centinela dentro de un `glib::MainContext`: se arma el monitor, se escribe desde fuera, se espera un disparo con un límite de cinco segundos en pasos de 10 ms, se llama a `poll_now()` y se destruye el monitor. También se pasan URIs no locales o mal formadas al monitor, al almacenamiento y a la sesión (ver P-2).

## Guardia contra registro futuro

- `clippy.toml` declara `disallowed-macros` para `std::print`, `std::println`, `std::eprint`, `std::eprintln`, `std::dbg`, `glib::g_debug`, `glib::g_info`, `glib::g_message`, `glib::g_warning`, `glib::g_critical`, `glib::g_error`, `glib::g_log`, `glib::g_print`, `glib::g_printerr` y `glib::log_structured`. Las rutas de GLib existen en `glib` 0.22 y se compilaron en esta verificación.
- `clippy.toml` declara `disallowed-methods` para `std::io::stderr`, `std::io::stdout`, `glib::log_set_default_handler`, `glib::log_set_writer_func`, `glib::set_print_handler` y `glib::set_printerr_handler`. Cada motivo cita D-36. Las pruebas que instalan los capturadores llevan `#[allow(..., reason = …)]`; el ejemplo `roundtrip` conserva el `stdout` que el usuario pidió explícitamente.
- `Cargo.toml` activa `disallowed_macros` y `disallowed_methods` como `deny`, además de `-D warnings` en CI.
- La prueba del manifiesto lee `Cargo.lock` y falla si aparece un paquete llamado `log`, con prefijo `tracing` o `slog`, o llamado `env_logger`, `fern`, `log4rs`, `flexi_logger` o `simplelog`. Del `Cargo.toml` acepta cualquier sección que termine en `dependencies]` (incluidas `[dev-dependencies]`, `[build-dependencies]` y las de `[target.'cfg(..)'.dependencies]`), las claves `name.workspace = true`, los renombrados con `package = …` y las listas `features` con `log` o `log_macros`. Los mensajes de fallo son fijos y citan D-36.

Prueba de la guardia: se añadió temporalmente `glib::g_warning!("envy", "x")` en `poll_now` de `src/infrastructure/file_monitor.rs`. Clippy falló con `use of a disallowed macro 'glib::g_warning'` (y también con `glib::g_log`, que expande la macro). Tras retirarlo, `git diff src/` quedó vacío.

## Decisiones de política

**P-1 — Metadatos en `Debug`.** `Debug` puede exponer rangos de bytes (posiciones y longitudes), marcas de tiempo de modificación, números de inodo y de dispositivo, modos y contadores. Se aceptan como metadatos, no como contenido: `src/domain/error.rs` permite offsets, longitudes, etiquetas y números. En particular, la longitud de un valor revela su tamaño, no sus bytes; se considera aceptable y coherente con el encabezado de ese módulo.

**P-2 — `gio::File::for_uri` antes de rechazar el esquema.** `GioStorage::read`, `DocumentSession::open` y `FileMonitor::new` crean el `GFile` con `for_uri` antes de comprobar que el esquema sea `file`. La prueba nueva confirma que `sftp://host/ENVY_TEST_SENTINEL_9F2C/.env` se rechaza con `StorageError::Io { kind: Unsupported }` (y la sesión con el mismo error envuelto, y el monitor con `MonitorUnavailable`), sin lectura de red. Sin embargo, `gdb` muestra que `g_file_new_for_uri` llama a `g_vfs_get_default()` y carga `/usr/lib64/gio/modules/libgvfsdbus.so` en ese mismo proceso. Es decir, la creación del `GFile` sí carga el cliente GVfs aunque el esquema se rechace después. No se cambia el código de producción: queda como riesgo residual para ENV-T075 y ENV-T082, que deben decidir si conviene comprobar el esquema antes de construir el `GFile` o asumir la carga del módulo.

Resultados de las URIs adicionales (todas dentro de la captura del subproceso):

| URI | `GioStorage::read` | `FileMonitor::new` |
|---|---|---|
| `sftp://host/ENVY_TEST_SENTINEL_9F2C/.env` | `Io { Unsupported }` | `MonitorUnavailable` |
| `file:///%ZZ` | `Io { Unsupported }` | `MonitorUnavailable` |
| `relative/ENVY_TEST_SENTINEL_9F2C/.env` | `Io { Unsupported }` | `MonitorUnavailable` |

**P-3 — Rutas en diagnósticos locales.** El encabezado de `src/domain/error.rs` permite el URI o la ruta visible en la interfaz y en diagnósticos locales, y prohíbe que lleguen a analíticas, preferencias exportables o informes de fallos. La lectura de PRD §8.2 se ha interpretado en esta auditoría como «sin contenido de valores», pero el brief de la tarea señala que §8.2 también excluye rutas. Hay una inconsistencia entre ambas formulaciones: el código y el encabezado permiten rutas locales, mientras que la lectura estricta del PRD las prohíbe en cualquier registro. Se deja constancia para resolverla en la documentación de privacidad; no se modifica el código.

## Llamadas y captura de diagnósticos

```sh
rg -n '\b(trace|debug|info|warn|error|log|event|span|trace_span|debug_span|info_span|warn_span|error_span)!' src
```

Resultado vacío, código de salida 1 de `rg`. El código de producción no registra ni imprime. El manifiesto no declara `log`, `tracing` ni `tracing-subscriber`; la prueba de manifiesto y Clippy impiden añadirlos sin revisión.

## Riesgos residuales y seguimiento

Repetir la captura con GTK al abrir, editar, pegar, guardar, guardar como y resolver conflictos (ENV-T075). Comprobar el monitor de archivos activo en la aplicación, el portapapeles, los diálogos, el entorno Flatpak y las notificaciones. GTK y los proveedores de archivos pueden mantener copias internas del contenido. La suite no inspecciona volcados de memoria ni rutas de log ajenas a los capturadores instalados. La carga del cliente GVfs descrita en P-2 queda pendiente de decisión en ENV-T075/ENV-T082.

Verificar en la aplicación completa que rutas absolutas y contenido quedan fuera de preferencias exportadas e informes de fallos, y que no se incorpora telemetría. Cualquier integración futura de logging deberá revisar sus campos, destinos y comportamiento en la UI.

## Verificación

- `cargo fmt --check` finalizó correctamente.
- `cargo clippy --all-targets --all-features --locked -- -D warnings` finalizó correctamente.
- `ENVY_REQUIRE_FIXTURES=acl cargo test --locked --test secrets_leak` pasó tres veces consecutivas: dos pruebas correctas y una ignorada (el punto de entrada al subproceso) en cada ejecución.
- `cargo test --locked --all-targets` pasó con 320 pruebas correctas, ninguna fallida y siete puntos de entrada a subprocesos ignorados por el ejecutor principal.
- `cargo test --locked --doc` pasó con dos pruebas correctas.
- La guardia se comprobó añadiendo `glib::g_warning!` en producción: Clippy falló; retirada la línea, `git diff src/` quedó vacío.
