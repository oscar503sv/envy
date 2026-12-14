# Envy: guía para agentes

Envy es un editor nativo de GNOME para archivos `.env`, escrito en Rust con GTK4 y libadwaita. v0.1.0 está publicada.

## Referencias

- Alcance: `docs/PRD.md`. Diseño: `docs/TECHNICAL_DESIGN.md`. Sintaxis admitida: `docs/SYNTAX.md`. Guardado seguro: `docs/testing/SAVE_SAFETY_MATRIX.md`.
- Para compilar, probar, empaquetar y sacar versiones, sigue `CONTRIBUTING.md`. Las limitaciones conocidas están en `docs/LIMITATIONS.md`.
- Los comentarios del código citan decisiones `D-xx` y tareas `ENV-T###` de v0.1.0. El registro de decisiones, el backlog y los informes de pruebas y del RC están en la rama `archive/v0.1.0-process` (por ejemplo, `git show archive/v0.1.0-process:docs/planning/DECISIONS.md`). Una decisión que tomó el usuario manda. Si un cambio la contradice, pregunta antes.
- El seguimiento en trackers es privado: no escribas identificadores ni URL de trackers en este repositorio público.

## Comprobaciones

Ejecútalas todas antes de dar una tarea por terminada:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
ENVY_REQUIRE_FIXTURES=acl,selinux cargo test --locked --all-targets   # en Fedora; en CI solo acl
cargo test --locked --bin envy -- --ignored     # pruebas de GTK: necesitan pantalla (en CI, xvfb-run)
cargo test --locked --doc
```

- Ejecuta tres veces seguidas las suites sensibles a carreras: `save_safety`, `gio_storage`, `file_conflicts`, `project_store`, `project_service`, `discovery` y `discovery_monitor`.
- No digas que algo pasa si no lo has ejecutado.

## Reglas

- **Arquitectura (ADR-002):** nada de GTK, GLib ni GIO en `domain` ni en `services`. Lo comprueba `tests/architecture.rs`.
- **Código de producción:**
  - Clippy prohíbe `unwrap`, `expect`, la indexación y los cortes de `str`.
  - `unsafe_code = "deny"`: cada bloque `unsafe` lleva su `#[allow(unsafe_code, reason = …)]` y un comentario `// SAFETY:`.
  - En los auxiliares de pruebas se usa `assert!` en lugar de `unwrap`.
- **Privacidad:**
  - Las claves, los valores, el contenido y las rutas nunca aparecen en logs, `Debug`, `Display`, panics, errores ni en la salida de las pruebas.
  - Las pruebas usan el centinela `ENVY_TEST_SENTINEL_9F2C` (`test_support::SENTINEL`) y comparan contenido con `assert!(a == b)`, nunca con `assert_eq!`.
- **Fidelidad:** los bytes que no se editan sobreviven idénticos al guardar. Nunca normalices finales de línea, espacios ni comillas.
- **No modifiques `tests/fixtures/`:** sus checksums se verifican en CI.
- **Idioma:** comentarios solo para explicar el «por qué». Identificadores, comentarios y commits en inglés.
- **Dependencias:** antes de añadir una, comprueba si ya hay algo equivalente en el proyecto o en la biblioteca estándar. No subas versiones mayores sin permiso. `cargo deny` corre en CI.
- **Flatpak:** si cambias `Cargo.lock`, regenera `packaging/flatpak/cargo-sources.json` con `scripts/update-cargo-sources.sh`.
- **Interfaz:** sigue las GNOME HIG, haz que todo funcione con teclado y marca para traducción los textos visibles (`po/`).

## Git

- No hagas commit, push, etiquetas ni releases sin permiso explícito del usuario.
- Usa Conventional Commits, en inglés y sin líneas `Co-Authored-By`.
- `main` está protegida: nadie hace push directo. Todo entra por una rama y un pull request, y solo se fusiona cuando los tres checks del CI (`Formatting, Clippy and tests`, `Supply-chain checks` y `Linux packages`) y la revisión de CodeRabbit están en verde. Atiende los hallazgos de CodeRabbit antes de fusionar: su check pasa aunque deje comentarios.
- Las releases salen del workflow `release.yml` al empujar una etiqueta `vX.Y.Z` (ver «Releases» en `CONTRIBUTING.md`). Empujar una etiqueta también requiere permiso.
- Flathub no acepta manifiestos generados con IA: el envío a Flathub lo hace el usuario sin agentes.

## Entorno

- El toolchain está fijado en `rust-toolchain.toml` (1.95.0). Si cargo responde «unknown proxy name», antepón `$HOME/.rustup/toolchains/1.95.0-x86_64-unknown-linux-gnu/bin` al `PATH`.
- `/tmp` suele ser un tmpfs pequeño: usa `$HOME/.cache` para `CARGO_TARGET_DIR` y los directorios temporales, y bórralos al terminar. Si `/tmp` se llena, el enlazador falla con «Bus error».
- Usa un `CARGO_TARGET_DIR` distinto por worktree, o ejecuta `touch build.rs`. Si no, el GResource se queda viejo y las pruebas de GTK fallan con «template child».
- El build nativo comparte el ID de aplicación con el Flatpak. No lances la interfaz si el usuario tiene Envy abierto.
