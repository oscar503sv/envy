# Contribuir a Envy

[English](CONTRIBUTING.md) · **Español**

¡Gracias por tu interés en Envy! Los reportes de bugs, las traducciones, las correcciones de documentación y los parches son bienvenidos.

Los requisitos de producto ([`docs/PRD.md`](docs/PRD.md)), el diseño técnico ([`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md)) y la sintaxis admitida ([`docs/SYNTAX.md`](docs/SYNTAX.md)) están en español. Los comentarios del código citan decisiones de diseño como `D-xx` y tareas de planificación como `ENV-T###`; el registro de decisiones y el plan de v0.1.0 se conservan en la rama [`archive/v0.1.0-process`](https://github.com/oscar503sv/envy/tree/archive/v0.1.0-process/docs/planning).

## Reglas básicas

- **Nunca compartas secretos reales.** No pegues contenido real de archivos `.env`, tokens, contraseñas ni claves privadas en issues, pull requests, logs, capturas de pantalla ni fixtures de prueba. Usa valores claramente falsos, como `EXAMPLE_TOKEN_123`.
- Sé respetuoso. Quienes participan en Envy siguen el [código de conducta](CODE_OF_CONDUCT.es.md).
- Ten en cuenta el alcance. Envy es un editor local de archivos dotenv. Funciones como la sincronización en la nube, los proveedores de secretos remotos, la ejecución de comandos o la expansión de variables quedan fuera de los objetivos de forma explícita (ver PRD §2.2).

## Reportar bugs

Abre un issue con:

- Qué hiciste, qué esperabas y qué ocurrió en su lugar.
- Tu distribución, versión de GNOME y cómo instalaste Envy (Flatpak o nativo).
- Un `.env` mínimo **inventado** que reproduzca el problema, si el bug afecta al análisis o al guardado. Describe los saltos de línea, el BOM, las comillas y los permisos cuando sean relevantes.

Si Envy perdió o corrompió datos, indícalo en el título. Esos bugs tienen la máxima prioridad.

## Reportar problemas de seguridad

**No** abras un issue público para vulnerabilidades, por ejemplo fugas de secretos en logs, manejo inseguro de archivos o ataques con enlaces simbólicos. Repórtalas en privado como explica la [política de seguridad](SECURITY.es.md).

## Proponer cambios

1. Para cualquier cosa que vaya más allá de un arreglo pequeño, abre primero un issue para acordar el enfoque antes de escribir código.
2. Haz un fork del repositorio y crea una rama desde `main` (por ejemplo `feat/paste-preview` o `fix/crlf-insert`).
3. Mantén cada pull request centrado en un solo cambio y referencia el issue que resuelve.
4. Asegúrate de que pasan todas las comprobaciones de abajo antes de pedir revisión y rellena la plantilla del pull request.
5. Todo cambio llega a `main` mediante un pull request. Los tres checks del CI, `Formatting, Clippy and tests`, `Supply-chain checks` y `Linux packages`, y la revisión automática de CodeRabbit tienen que pasar para poder fusionarlo.

## Compilar y probar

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

Para medir el rendimiento, genera archivos sintéticos con valores falsos y cronométralos en modo release:

```sh
mkdir -p "$HOME/.cache/envy-perf"
python3 scripts/gen-synthetic-env.py "$HOME/.cache/envy-perf/20k.env" --lines 20000
cargo run --release --locked --example perf_baseline -- "$HOME/.cache/envy-perf/20k.env"
GDK_BACKEND=x11 cargo run --release --locked --example perf_ui -- "$HOME/.cache/envy-perf/20k.env"
```

### Flatpak

El manifiesto está en [`packaging/flatpak/`](packaging/flatpak/). Con `flatpak-builder`, el SDK de GNOME 51 y la extensión `rust-stable` instalados:

```sh
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json
flatpak run io.github.oscar503sv.Envy
```

Dentro del sandbox Envy solo ve los archivos que le das a través del portal de documentos. El README explica cómo abrir archivos desde una terminal.

La compilación no usa la red: después de cambiar `Cargo.lock`, regenera `packaging/flatpak/cargo-sources.json` con `scripts/update-cargo-sources.sh`. Los permisos y sus motivos se explican en [`packaging/flatpak/README.md`](packaging/flatpak/README.md).

### Traducciones

Las cadenas fuente están en inglés. Los catálogos están en [`po/`](po/), y [`po/README.md`](po/README.md) explica cómo actualizar la plantilla y añadir o revisar una traducción.

### Versiones

Antes de etiquetar, la versión de `Cargo.toml`, la primera `<release>` del metainfo y la primera entrada de `CHANGELOG.md` deben coincidir; lo comprueba `tests/app_metadata.rs`. Actualiza también la versión en todos los nombres de archivo de las instrucciones de instalación de `README.md` y `README.es.md`, tanto en el texto como en los comandos. Después empuja una etiqueta `vX.Y.Z` sobre un commit de `main`. El [workflow Release](.github/workflows/release.yml) comprueba la etiqueta, construye todos los archivos, publica la release de GitHub con la sección del registro de cambios como notas y actualiza AUR:

| Archivo | Contenido |
| ------- | --------- |
| `envy-X.Y.Z.tar.gz` | Código fuente |
| `envy-X.Y.Z.flatpak` | Bundle de Flatpak |
| `envy-editor_X.Y.Z_amd64.deb` | Paquete para Debian y Ubuntu (Ubuntu 24.04, Debian 13 o posteriores) |
| `envy-editor-X.Y.Z-1.x86_64.rpm` | Paquete para Fedora |
| `envy-editor-X.Y.Z-x86_64.tar.gz` | Binario compilado, que usa el paquete `envy-editor-bin` de AUR |
| `SHA256SUMS` | Sumas de comprobación de todo lo anterior |

El binario se compila en Ubuntu 24.04, la base más antigua con soporte, así que también funciona en distribuciones más nuevas. El job de paquetes de Linux del CI instala el .deb, el .rpm y los dos paquetes de AUR en contenedores limpios en cada pull request; repite la comprobación en local con `scripts/install-nfpm.sh ~/.local/bin` (una vez, para tener el mismo nfpm verificado que el CI; comprueba que `~/.local/bin` está en tu `PATH`), `scripts/build-packages.sh dist`, `git archive --format=tar.gz --prefix=envy-X.Y.Z/ -o dist/envy-X.Y.Z.tar.gz HEAD` y `CONTAINER_ENGINE=podman scripts/test-packages.sh dist`.

Los paquetes de AUR `envy-editor` (compilado desde el código) y `envy-editor-bin` se suben con la clave SSH del secreto `AUR_SSH_PRIVATE_KEY` del repositorio; sin ella, el workflow se salta ese paso. Si ejecutas el workflow a mano con la etiqueta de una release existente, añade los archivos que le faltan y rehace `SHA256SUMS` a partir de todos los archivos publicados, sin reemplazar ningún otro; solo actualiza AUR si marcas *Also update the AUR packages*, y nunca sobrescribe una versión más nueva ni un `pkgrel` subido a mano.

`scripts/build-release.sh <commit>` sigue construyendo en local el código fuente y el bundle de Flatpak desde un clon limpio, para revisar una versión antes de etiquetarla.

## Pautas de desarrollo

### Código

- El código, los identificadores y los comentarios se escriben en inglés.
- Formatea con `cargo fmt` y mantén limpio `cargo clippy --all-targets -- -D warnings`.
- Escribe comentarios solo para explicar el *porqué*, no el *qué*.
- Sigue la arquitectura de [`docs/TECHNICAL_DESIGN.md`](docs/TECHNICAL_DESIGN.md). El núcleo de dominio (parser, modelo de documento, comandos de edición) no debe depender de GTK.
- No añadas una dependencia sin discutirlo antes. Comprueba si ya existe algo equivalente en el proyecto o en la biblioteca estándar.

### Seguridad de archivos y privacidad

Estas reglas no son negociables, y las revisiones las comprueban explícitamente:

- Los bytes no modificados deben sobrevivir exactamente a un ciclo de apertura y guardado. Nunca normalices los saltos de línea, recortes espacios ni reconstruyas el archivo a partir de un mapa de claves.
- Nunca escribas valores de variables en logs, mensajes de error, salidas `Debug`, panics ni archivos de configuración.
- Nunca ejecutes ni expandas el contenido de los archivos.
- Nunca informes de un guardado como exitoso si no se ha verificado, y nunca sobrescribas en silencio un archivo modificado externamente.

### Pruebas

- Cada corrección de un bug incluye una prueba que lo reproduce.
- Los cambios en el parser y en la edición necesitan pruebas basadas en fixtures, incluidos CRLF, saltos de línea mixtos, BOM, ausencia de newline final, valores multilínea y sintaxis no admitida. Las pruebas basadas en propiedades son bienvenidas.
- El comportamiento con el sistema de archivos se prueba contra archivos temporales reales, no con mocks.
- Ejecuta la suite completa con `cargo test` antes de abrir un pull request. Las pruebas de GTK que necesitan pantalla llevan `#[ignore]`, así que sin pantalla aparecen como ignoradas, nunca como aprobadas; ejecútalas con `cargo test --locked --bin envy -- --ignored` en una sesión de escritorio o con `xvfb-run`.

### Commits

Usa [Conventional Commits](https://www.conventionalcommits.org/es/):

```
feat(parser): support export prefix
fix(storage): keep file mode after save
docs: describe CLI usage under Flatpak
```

Los tipos habituales son `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci` y `chore`. Escribe el asunto en modo imperativo y en inglés.

### Interfaz de usuario

- Sigue las [Pautas de Interfaz Humana de GNOME](https://developer.gnome.org/hig/) y usa widgets de libadwaita.
- Toda acción debe poder realizarse solo con el teclado, con el foco visible.
- Nunca transmitas información solo mediante el color, y da nombres accesibles a los botones que solo muestran un icono.
- Marca para traducción todas las cadenas visibles para el usuario.

## Licencia

Al contribuir, aceptas que tus contribuciones se publiquen bajo la [Licencia Pública General de GNU v3.0 o posterior](LICENSE), la misma licencia del proyecto.
