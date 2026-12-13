# Checklist de release de Envy

Pasos para publicar una versión. Las etiquetas, la publicación y el envío a Flathub solo se hacen con aprobación expresa del usuario. Los criterios de go/no-go están en [DEFINITION_OF_DONE §7](../planning/DEFINITION_OF_DONE.md#7-criterios-de-release--no-release); la regresión del RC es ENV-T076 y la publicación ENV-T087.

## 1. Preparar el RC (ENV-T085)

- [ ] La versión coincide en `Cargo.toml`, la primera entrada `<release>` de `data/io.github.oscar503sv.Envy.metainfo.xml` y la primera entrada de `CHANGELOG.md`. Lo comprueba `tests/app_metadata.rs`.
- [ ] `CHANGELOG.md` y el borrador de notas ([`v0.1.0-notes.md`](v0.1.0-notes.md)) describen la versión, y las limitaciones coinciden con el README.
- [ ] El CI de `main` está en verde en el commit candidato.
- [ ] Comprobaciones locales sobre el commit candidato:
  ```sh
  cargo fmt --check
  cargo clippy --all-targets --all-features --locked -- -D warnings
  ENVY_REQUIRE_FIXTURES=acl,selinux cargo test --locked --all-targets
  cargo test --locked --bin envy -- --ignored
  cargo test --locked --doc
  cargo deny check
  ```
- [ ] Linter de Flathub sin errores en manifiesto, metainfo, builddir y repo ([`packaging/flatpak/README.md`](../../packaging/flatpak/README.md#linting)).
- [ ] Artefactos del RC construidos desde un clon limpio del commit candidato:
  ```sh
  scripts/build-release.sh <commit>
  ```
  El script clona el commit en `~/.cache/envy-release/<versión>-<sha>/`, compila en nativo con `cargo build --release --locked`, construye el bundle Flatpak y escribe `envy-<versión>.tar.gz`, `envy-<versión>.flatpak` y `SHA256SUMS`. Nunca usa el árbol de trabajo. «Reproducible» significa aquí que el mismo commit y el mismo proceso dan un RC equivalente, no que los bytes coincidan: el bundle Flatpak no es reproducible bit a bit.
- [ ] El bundle se instala y arranca en un entorno limpio (por ejemplo, otro usuario o una VM): `flatpak install --user envy-<versión>.flatpak` y `flatpak run io.github.oscar503sv.Envy --version`.
- [ ] Se anota en el informe del RC el commit evaluado y los SHA-256 de los artefactos.

## 2. Regresión y decisión (ENV-T076)

- [ ] Suite automática y guion manual ([`MANUAL_TESTS.md`](../testing/MANUAL_TESTS.md)) sobre los artefactos del RC, en nativo y en Flatpak.
- [ ] Cada criterio de release de DEFINITION_OF_DONE §7 tiene evidencia o se declara no cumplido.
- [ ] El usuario decide go o no-go. Si hay correcciones, se vuelve a la sección 1 con un commit nuevo.

## 3. Publicar (ENV-T087, solo con go)

- [ ] ENV-T076 y ENV-T088 están en `Done`.
- [ ] Fecha real en `<release version="…" date="…">` del metainfo y en el encabezado de `CHANGELOG.md` (`## [x.y.z] - AAAA-MM-DD`); commit con permiso del usuario.
- [ ] Artefactos reconstruidos con `scripts/build-release.sh` desde ese commit, que es el evaluado en ENV-T076 más solo el cambio de fecha.
- [ ] Etiqueta anotada `vX.Y.Z` en ese commit y push de la etiqueta, con permiso del usuario.
- [ ] Release en GitHub con las notas finales y los tres archivos (código fuente, bundle y `SHA256SUMS`).
- [ ] El bundle publicado se instala en un entorno limpio y `--version` coincide.
- [ ] Envío a Flathub según D-61: lo hace el usuario, sin agentes, con su propio manifiesto de envío y la lista de [`FLATHUB_REQUIREMENTS.md`](../testing/FLATHUB_REQUIREMENTS.md).
