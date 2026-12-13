# Envy

[English](README.md) · **Español**

> *Your environments, beautifully organized.*

Envy es un editor de archivos dotenv (`.env`) local-first y nativo de GNOME. Abre un archivo y cambia una variable en segundos, o ten a un clic los archivos de entorno de todos tus proyectos, sin abrir un IDE y sin que Envy reformatee tu archivo.

![Envy mostrando el Workspace con un proyecto, sus carpetas de servicio y un archivo .env abierto; los valores secretos aparecen ocultos](data/screenshots/editor-es.png)

> **Estado: en desarrollo, cerca de v0.1.0.** Quick Edit y el Workspace funcionan de principio a fin. `envy .env` abre un archivo en un editor estructurado con búsqueda, edición, deshacer y rehacer, enmascarado de los valores que parecen secretos, gestión de conflictos y guardado seguro. El Workspace lista los archivos dotenv de tus proyectos y carpetas de servicio, los edita en la misma ventana, muestra etiquetas de entorno, compara un archivo con su `.env.example` y avisa de claves duplicadas. La interfaz está en inglés y en español, y Envy se puede compilar e instalar como Flatpak desde el código fuente. Todavía no hay paquetes publicados. Los requisitos de producto, el diseño técnico y el plan de entrega de v0.1.0 están en [`docs/`](docs/). La primera versión, v0.1.0, está estimada para marzo de 2027.

## Capturas de pantalla

| Comparar con `.env.example` | Buscar por clave | Estilo oscuro |
| --- | --- | --- |
| ![Diálogo de comparación con las claves que faltan en el archivo actual, sin mostrar ningún valor](data/screenshots/compare.png) | ![La búsqueda de STRIPE reduce la lista a dos variables cuyos valores siguen ocultos](data/screenshots/search.png) | ![El Workspace en estilo oscuro, con los valores secretos ocultos](data/screenshots/secrets-dark.png) |

Todas las capturas usan un proyecto inventado; ninguno de los valores es real.

## Por qué Envy

Cambiar una sola variable no debería requerir un IDE. Los editores de texto generales no ofrecen una vista estructurada de las asignaciones, no protegen los secretos en pantalla, no organizan los archivos por proyecto ni avisan cuando otro proceso (un script, la herramienta de un compañero o un agente de IA) modifica el archivo que estás editando.

Envy pretende hacer exactamente eso y nada más: **no** es un gestor de secretos remoto, ni un IDE, ni una herramienta de despliegue.

## Funciones (v0.1.0)

**Quick Edit**: `envy .env` desde una terminal, o abre cualquier archivo desde el selector.

- Vista estructurada de las asignaciones, con búsqueda por clave.
- Edición de valores sin comillas, con comillas simples, con comillas dobles y multilínea.
- Añadir y eliminar claves, pegar bloques de líneas `KEY=value` con previsualización, y copiar un valor o el documento completo.
- Deshacer y rehacer.
- Los valores que parecen secretos (contraseñas, tokens, claves) se ocultan en pantalla hasta que los revelas.

**Workspace**: registra carpetas de proyectos locales y sus subcarpetas de servicio (`backend/`, `frontend/`…).

- Ve todos los archivos `.env`, `.env.*` y `*.env` de un proyecto sin recorrer el sistema de archivos.
- Abre y edita los archivos en la ventana del Workspace. Cada archivo vive en una sola ventana, y al cerrar el Workspace se pregunta una sola vez por todos los archivos modificados.
- Etiquetas de entorno (desarrollo, staging, producción) mostradas como texto, no solo con color, y corregibles a mano.
- Compara un archivo con su `.env.example` y añade las claves que faltan.
- Avisos de claves duplicadas.

**Seguridad de archivos**, en ambos modos:

- **Sin pérdidas:** abrir y guardar sin cambios produce exactamente los mismos bytes. Editar un valor cambia solo ese valor, nunca los comentarios, las comillas, los espacios, los saltos de línea ni el BOM.
- **Cambios externos:** si el archivo cambia en disco y no tienes ediciones locales, Envy lo recarga. Si tienes ediciones locales, Envy muestra un conflicto y nunca descarta ninguna de las dos versiones sin una decisión explícita tuya.
- **Guardado seguro:** reemplazo condicional con verificación posterior, permisos conservados (p. ej. `0600`), sin sobrescrituras silenciosas y sin copias de respaldo de tus secretos.
- **Enlaces simbólicos:** nunca se reemplazan por archivos regulares.

## Privacidad

- Todo permanece en tu equipo: sin cuentas, sin nube, sin sincronización y sin telemetría.
- Los valores de las variables nunca se escriben en logs, mensajes de error ni en la configuración de Envy. El catálogo de proyectos solo guarda rutas, nombres y etiquetas.
- Envy nunca ejecuta ni expande nada: `$VAR`, `${VAR}` y `$(command)` se muestran como texto literal.
- Solo se copia al portapapeles cuando lo pides. Ten en cuenta que el portapapeles puede conservar secretos.

## Limitaciones conocidas

**Edición**

- El enmascarado solo se aplica a los valores de las variables: los valores dentro de comentarios y de líneas sin analizar quedan visibles.
- Envy no abre archivos de más de 8 MiB ni con más de 200 000 líneas.
- Deshacer guarda los últimos 1000 cambios de cada archivo. Con valores muy grandes, ese historial puede ocupar mucha memoria.
- Envy solo abre archivos locales. Las ubicaciones remotas como `sftp://` o `smb://` se rechazan, así que Envy nunca tiene que vigilar sus cambios.

**Guardado**

- La detección de cambios externos es de mejor esfuerzo, no un bloqueo. Envy comprueba el archivo justo antes de reemplazarlo, pero un programa que escriba en el instante entre esa comprobación y el reemplazo puede perder su cambio.
- Envy guarda escribiendo un archivo nuevo y renombrándolo sobre el anterior, así que el archivo cambia de inodo. Se conservan el propietario, el grupo y los permisos. Los demás atributos extendidos no se copian; si un guardado fuera a cambiar la ACL o la etiqueta SELinux del archivo, Envy muestra un error en vez de darlo por bueno.
- Envy no guarda en el sitio cuando no puede hacerlo de forma segura: enlaces simbólicos, archivos con enlaces duros, archivos de otro usuario o grupo y archivos en carpetas en las que otros usuarios pueden escribir (salvo que la carpeta tenga el bit sticky, como `/tmp`). Se bloquea Guardar y se ofrece Guardar como.
- Si otro programa sustituye el archivo renombrando (como hace Vim), volver a abrir esa ruta abre una ventana nueva en lugar de enfocar la que muestra el conflicto.
- El aviso de un archivo abierto a través de un enlace simbólico no dice qué enlace se usó, y abrir otro enlace al mismo archivo sustituye el aviso sin ningún cambio visible.

**Workspace**

- El Workspace solo lista los archivos que están directamente dentro de la carpeta del proyecto y de sus carpetas de servicio; nunca recorre subcarpetas.
- Si una carpeta registrada está en un montaje que no responde (por ejemplo, un recurso de red o FUSE desconectado), su listado se abandona a los pocos segundos y muestra un aviso con «Volver a intentar»; el resto de carpetas sigue funcionando. Envy examina como mucho cuatro carpetas a la vez, así que con cuatro montajes que no responden las demás esperan hasta que esos se abandonan.
- La comparación con `.env.example` se actualiza al volver a la ventana de Envy, no mientras sigue enfocada.

**Flatpak**

- El sandbox solo ve las carpetas y archivos que eliges. Abrir un archivo suelto no da acceso a los archivos de al lado, así que comparar con `.env.example` exige añadir la carpeta como proyecto.
- Los cambios hechos fuera del sandbox se detectan comprobando el archivo al volver a la ventana y cada cierto tiempo mientras está abierto, no al instante.
- Si la carpeta de un proyecto se borra y se vuelve a crear, o se retira su acceso, Envy no puede distinguir los dos casos: ambos muestran el mismo mensaje, y «Elegir carpeta…» recupera el proyecto. Quitar un proyecto de Envy no retira el acceso del sandbox a esa carpeta; puedes hacerlo en Configuración de GNOME › Aplicaciones.
- La etiqueta SELinux de un archivo no se puede comprobar dentro del sandbox. Un archivo de una carpeta compartida con etiqueta propia (por ejemplo, `container_file_t`) puede quedar con la etiqueta por defecto de la carpeta tras guardarlo desde el Flatpak.
- Un enlace simbólico abierto como archivo suelto llega a Envy ya resuelto por el portal de documentos, así que Envy edita el destino y no muestra el aviso de enlace.

**Otras**

- La interfaz solo está traducida al español. Las traducciones a otros idiomas son bienvenidas.

## Sintaxis admitida

Envy admite un subconjunto documentado de dotenv:

- `KEY=value`, `KEY='value'`, `KEY="value"` y valores entre comillas que ocupan varias líneas.
- Prefijo `export` opcional.
- Líneas de comentario (`# …`) y comentarios al final (` # …`, precedidos de un espacio).
- Las comillas dobles reconocen `\\`, `\"`, `\n`, `\r` y `\t`. Las comillas simples son totalmente literales.

Todo lo que queda fuera del subconjunto se muestra en solo lectura como "sintaxis no editable" y se conserva byte a byte. Las reglas completas están en [`docs/SYNTAX.md`](docs/SYNTAX.md).

## Instalación

Todavía no hay paquetes publicados. v0.1.0 se distribuirá como Flatpak y se enviará a Flathub después del lanzamiento. Mientras tanto puedes compilar e instalar el Flatpak desde el código fuente (ver más abajo) o ejecutar Envy con Cargo.

### Abrir archivos desde GNOME Files

Envy registra el tipo de archivo `application/x-dotenv` para los archivos `.env`, `.env.*` y `*.env` (sin distinguir mayúsculas, así que `.ENV` también cuenta). Al hacer doble clic en uno de esos archivos en GNOME Files, se abre en Envy. Envy nunca se registra para los archivos de texto en general: los `.txt`, `.envrc` y demás archivos de texto conservan su aplicación predeterminada. Como `application/x-dotenv` es un tipo de texto plano, tu editor de texto sigue apareciendo en **Abrir con** para los archivos `.env`.

### Línea de órdenes

```text
envy [ARCHIVO…]
```

- `envy .env` abre el archivo en una ventana de Quick Edit. `envy .env .env.local` abre cada archivo en su propia ventana. Sin argumentos, Envy abre el Workspace.
- Si Envy ya está en marcha, los archivos se abren en esa instancia. Un archivo que ya está abierto pasa al frente en lugar de abrirse dos veces.
- Si algunos archivos no se pueden abrir, Envy muestra un único diálogo con cada motivo distinto una sola vez; con dos o más fallos, el título indica el número de archivos. El diálogo nunca muestra nombres ni rutas de archivos.
- `envy --help` muestra las opciones. `envy --version` imprime la versión y termina sin abrir ninguna ventana.

El sandbox de Flatpak solo ve los archivos que le das, así que pásalos por el portal de documentos con `--file-forwarding`:

```sh
flatpak run --file-forwarding io.github.oscar503sv.Envy @@ .env .env.local @@
```

Las rutas fuera de los marcadores `@@ … @@` no se reenvían y el sandbox no puede abrirlas. Para seguir escribiendo `envy`, añade un alias a la configuración de tu shell:

```sh
alias envy='flatpak run --file-forwarding io.github.oscar503sv.Envy @@'
```

Con ese alias, termina la orden con `@@`, por ejemplo `envy .env @@`. Al abrir desde GNOME Files o desde el selector de archivos, el portal se usa automáticamente.

`--file-forwarding` solo reenvía archivos que existen: si falta alguno de la lista, `flatpak` termina con un error antes de iniciar Envy, así que el diálogo agrupado de arriba solo aparece con una compilación nativa.

## Compilar desde el código fuente

Stack:

- Rust 1.95 o superior, edición 2024 (`rust-toolchain.toml` fija el toolchain para `rustup`)
- GTK 4.14 y libadwaita 1.5 o superior
- GNU gettext para las traducciones (`gettext-rs` con la libintl del sistema)
- Gio para el acceso y la monitorización de archivos; el guardado usa escritura por descriptores con `libc` (rename atómico con verificación posterior)
- Cargo con `build.rs` como sistema de build
- Flatpak con el runtime GNOME 51

Instala los paquetes de desarrollo de GLib/Gio, GTK 4.14 y libadwaita 1.5 o posterior, además de GNU gettext. En Fedora, instala `glib2-devel gtk4-devel libadwaita-devel gettext`. En Debian/Ubuntu, instala `libglib2.0-dev libgtk-4-dev libadwaita-1-dev gettext`. Si aún no tienes Rust, instala [rustup](https://rustup.rs) (en Fedora, `sudo dnf install rustup` y después `rustup-init`); la primera orden de Cargo en el repositorio descarga el toolchain fijado. También necesitas un compilador y enlazador de C (`gcc` en Fedora, `build-essential` en Debian/Ubuntu). Compila y ejecuta Envy con `cargo run --locked`. Una compilación con Cargo muestra la interfaz en inglés; para probar la traducción al español, sigue [`po/README.md`](po/README.md).

Algunas pruebas necesitan herramientas adicionales:

- Las pruebas de ACL usan `setfacl` del paquete `acl` y omiten esas comprobaciones si falta. Usa `ENVY_REQUIRE_FIXTURES=acl` para exigirlas, como en CI.
- La prueba de traducción compila `po/es.po` con `msgfmt` y necesita el locale `es_ES.UTF-8` (`glibc-langpack-es` en Fedora, `locale-gen es_ES.UTF-8` en Debian/Ubuntu).
- CI también valida la entrada de escritorio y los metadatos AppStream con `desktop-file-validate` y `appstreamcli` (paquetes `desktop-file-utils` y `appstream`).
- La comprobación de dependencias requiere cargo-deny.

```sh
cargo build --locked
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets
cargo test --locked --bin envy -- --ignored   # pruebas de GTK; necesita pantalla
cargo test --locked --doc
cargo deny check
```

Para medir el rendimiento con archivos sintéticos (solo valores falsos), sigue [`docs/testing/PERFORMANCE_BASELINE.md`](docs/testing/PERFORMANCE_BASELINE.md): `scripts/gen-synthetic-env.py` genera los archivos, y los ejemplos `perf_baseline` y `perf_ui` los cronometran en modo release.

### Flatpak

El manifiesto está en [`packaging/flatpak/`](packaging/flatpak/). Con `flatpak-builder`, el SDK de GNOME 51 y la extensión `rust-stable` instalados:

```sh
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json
flatpak run io.github.oscar503sv.Envy
```

Dentro del sandbox Envy solo ve los archivos que le das a través del portal de documentos. [Línea de órdenes](#línea-de-órdenes) explica cómo abrir archivos desde una terminal.

La compilación no usa la red: después de cambiar `Cargo.lock`, regenera `packaging/flatpak/cargo-sources.json` con `scripts/update-cargo-sources.sh`. Los permisos y sus motivos se explican en [`packaging/flatpak/README.md`](packaging/flatpak/README.md).

### Traducciones

Las cadenas fuente están en inglés. Los catálogos están en [`po/`](po/), y [`po/README.md`](po/README.md) explica cómo actualizar la plantilla y añadir o revisar una traducción.

## Documentación

- [Requisitos de producto (PRD)](docs/PRD.md)
- [Diseño técnico](docs/TECHNICAL_DESIGN.md)
- [Sintaxis dotenv admitida](docs/SYNTAX.md)
- [Matriz de pruebas de guardado seguro](docs/testing/SAVE_SAFETY_MATRIX.md)
- [Guion de pruebas manuales](docs/testing/MANUAL_TESTS.md), [registro de defectos de Quick Edit](docs/testing/QUICK_EDIT_DEFECTS.md) y [registro de defectos del Workspace](docs/testing/WORKSPACE_DEFECTS.md)
- [Auditoría de accesibilidad](docs/testing/A11Y_AUDIT.md)
- [Línea base de rendimiento](docs/testing/PERFORMANCE_BASELINE.md)
- [Registro de cambios](CHANGELOG.md) y [checklist de release](docs/release/RELEASE_CHECKLIST.md)
- [Planificación de v0.1.0](docs/planning/): roadmap, plan de sprints, backlog, hitos, riesgos, decisiones y definición de terminado

## Contribuir

Las contribuciones serán bienvenidas en cuanto esté lista la base del proyecto. Lee primero [CONTRIBUTING.es.md](CONTRIBUTING.es.md). **Nunca incluyas secretos reales** en issues, pull requests, capturas de pantalla ni fixtures de prueba.

## Licencia

Envy es software libre, publicado bajo la [Licencia Pública General de GNU v3.0 o posterior](LICENSE) (`GPL-3.0-or-later`).
