# Requisitos de envío a Flathub (ENV-T084)

Revisión del 2026-12-12 frente a la documentación de Flathub ([Requirements](https://docs.flathub.org/docs/for-app-authors/requirements), [Submission](https://docs.flathub.org/docs/for-app-authors/submission), [MetaInfo guidelines](https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines) y [Verification](https://docs.flathub.org/docs/for-app-authors/verification)). Según D-22 y D-61, el envío a Flathub no forma parte de v0.1.0: lo hace el usuario después de publicar la versión.

## 1. Linter

Ejecutado con `org.flatpak.Builder` (flatpak-builder 1.4.12, flatpak-builder-lint 3.0.0.post937) y la build hecha como la hace Flathub (ver [`packaging/flatpak/README.md`](../../packaging/flatpak/README.md#linting)):

| Objetivo | Resultado |
|---|---|
| `manifest packaging/flatpak/io.github.oscar503sv.Envy.json` | Sin errores ni avisos |
| `appstream data/io.github.oscar503sv.Envy.metainfo.xml` | Válido; una nota pedante (`cid-contains-uppercase-letter`, consecuencia de D-07) |
| `builddir` | Sin errores ni avisos |
| `repo` | Sin errores ni avisos |

Sin `--mirror-screenshots-url=https://dl.flathub.org/media/` y `--compose-url-policy=full`, el linter da `appstream-external-screenshot-url` y `appstream-remote-icon-not-mirrored`: son las opciones que usa la infraestructura de Flathub, no un defecto del manifiesto.

## 2. Requisitos

| Requisito | Estado | Evidencia o justificación |
|---|---|---|
| App ID inverso, 4 componentes para `io.github`, solo `[A-Za-z0-9_]` | Cumple | `io.github.oscar503sv.Envy` (D-07). |
| El último componente lleva al repositorio | Cumple | Flathub calcula `https://github.com/oscar503sv/Envy`; GitHub no distingue mayúsculas en el nombre del repositorio, así que resuelve a `oscar503sv/envy`. |
| `<id>` del metainfo igual al app ID | Cumple | `tests/app_metadata.rs`. |
| Verificación del app ID | Pendiente del usuario | Para `io.github` basta con iniciar sesión en Flathub con la cuenta de GitHub dueña del repositorio; no hace falta token ni DNS. |
| Licencia redistribuible y coincidente | Cumple | `GPL-3.0-or-later` en `Cargo.toml`, metainfo y `LICENSE` (D-08). |
| Licencia instalada en `share/licenses/$FLATPAK_ID` | Cumple | flatpak-builder instala `LICENSE` en `/app/share/licenses/io.github.oscar503sv.Envy/envy/`. |
| Metainfo en `/app/share/metainfo/<id>.metainfo.xml` con licencias, `developer`, descripción, `launchable` y `homepage` | Cumple | `data/io.github.oscar503sv.Envy.metainfo.xml`. |
| Clasificación OARS | Cumple | `content_rating type="oars-1.1"` sin atributos: Envy no tiene contenido de ninguna categoría. |
| Capturas | Cumple | Cuatro capturas reales con datos falsos (ENV-T081), servidas desde `main`. |
| Colores de marca claro y oscuro | Cumple | `#99c1f1` y `#1c71d8` en `<branding>`. |
| `<releases>` con fechas no futuras | Pendiente (ENV-T087) | La entrada 0.1.0 tiene la fecha estimada `2027-03-05`, que el linter no rechaza; ENV-T087 pone la fecha real al publicar y antes del envío. |
| Icono SVG | Cumple | Icono escalable y simbólico en `data/icons/`. |
| Localización completa en inglés | Cumple | Las cadenas fuente están en inglés; el español se compila con `msgfmt --check`. |
| Sin red durante la build | Cumple | `cargo --offline` con `cargo-sources.json`, comprobado en CI con `scripts/check-cargo-sources.py`. |
| Permisos mínimos y portales | Cumple | Solo `ipc`, `wayland`, `fallback-x11` y `dri`; sin `--filesystem` ni red (D-19). Justificación en `packaging/flatpak/README.md`. |
| Runtime en su versión más reciente | Cumple | GNOME 51 es la última rama publicada en Flathub (comprobado el 2026-12-12). Revisarlo al enviar. |
| Fuentes con URL pública o locales en el PR; nada de código ni binarios en el PR | Pendiente del usuario (D-61) | El manifiesto del repositorio usa `type: dir` para las builds locales. El manifiesto de envío usa una fuente git fijada a la etiqueta y al commit de v0.1.0. |
| Manifiesto en la raíz del PR con el nombre del app ID, más `cargo-sources.json` | Pendiente del usuario (D-61) | PR contra la rama `new-pr` de `flathub/flathub`. `flathub.json` no hace falta salvo para limitar arquitecturas. |
| Versión estable, no nightly; historial y etiquetas | Pendiente (ENV-T087) | Se envía tras etiquetar v0.1.0. |
| Política de IA: manifiesto sin contenido generado con IA, declaración del código generado y PR sin agentes | Pendiente del usuario (D-61) | Envy y `packaging/flatpak/` se escribieron con agentes de IA. El usuario escribe el manifiesto de envío, abre el PR y declara el uso de IA; un revisor puede rechazar la app por el código generado. |
| Funcionalidad no mínima | Cumple | Quick Edit, Workspace y comparación con `.env.example`. |
