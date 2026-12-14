# Envy

[English](README.md) · **Español**

[![Última versión](https://img.shields.io/github/v/release/oscar503sv/envy)](https://github.com/oscar503sv/envy/releases/latest)
[![Core CI](https://github.com/oscar503sv/envy/actions/workflows/ci.yml/badge.svg)](https://github.com/oscar503sv/envy/actions/workflows/ci.yml)
[![Licencia: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)

> *Your environments, beautifully organized.*

**Envy es un editor nativo de GNOME para archivos `.env`.** Cambia una variable en segundos, ten a un clic los archivos de entorno de todos tus proyectos y olvídate de que el editor te reformatee un archivo o deje ver un secreto.

![Envy mostrando el Workspace con un proyecto, sus carpetas de servicio y un archivo .env abierto; los valores secretos aparecen ocultos](data/screenshots/editor-es.png)

## Por qué te va a gustar

- **Tu archivo sigue siendo tuyo.** Abrir y guardar sin cambios devuelve exactamente los mismos bytes. Editar un valor solo toca ese valor: los comentarios, las comillas, los espacios, los finales de línea y el BOM quedan como estaban.
- **Los secretos no salen en pantalla.** Las contraseñas, los tokens y las claves aparecen ocultos hasta que los muestras, así que puedes compartir pantalla sin pensarlo dos veces.
- **Nada se sobrescribe sin avisar.** Si un script, la herramienta de un compañero o un agente de IA cambia el archivo mientras lo editas, Envy te avisa, te enseña qué cambió sin revelar valores y te deja decidir. Los guardados se verifican y conservan los permisos del archivo, como `0600`.
- **Todos tus proyectos en un sitio.** El Workspace lista los archivos `.env`, `.env.*` y `*.env` de cada proyecto y de sus carpetas de servicio (`backend/`, `frontend/`…), etiqueta los entornos, compara un archivo con su `.env.example` y avisa de claves duplicadas.
- **Rápido cuando tienes prisa.** `envy .env` desde una terminal o doble clic en GNOME Files, una vista estructurada con búsqueda por clave, pegado de bloques `CLAVE=valor` con vista previa, y deshacer y rehacer.
- **Privado por diseño.** Sin cuentas, sin nube, sin telemetría y sin acceso a la red. Envy nunca ejecuta ni expande nada de tus archivos.

| Comparar con `.env.example` | Buscar por clave | Estilo oscuro |
| --- | --- | --- |
| ![Diálogo de comparación con las claves que faltan en el archivo actual, sin mostrar ningún valor](data/screenshots/compare.png) | ![La búsqueda de STRIPE reduce la lista a dos variables cuyos valores siguen ocultos](data/screenshots/search.png) | ![El Workspace en estilo oscuro, con los valores secretos ocultos](data/screenshots/secrets-dark.png) |

Todas las capturas usan un proyecto inventado; ninguno de los valores es real.

## Instalación

### Bundle de Flatpak

Descarga `envy-0.1.1.flatpak` desde la [última versión](https://github.com/oscar503sv/envy/releases/latest) e instálalo. El bundle usa el runtime de GNOME de Flathub:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./envy-0.1.1.flatpak
```

Un bundle no se actualiza solo; instala la siguiente versión de la misma forma. Está previsto publicarlo en Flathub.

### Debian y Ubuntu

Para Ubuntu 24.04, Debian 13 o posteriores, descarga `envy-editor_0.1.1_amd64.deb` desde la [última versión](https://github.com/oscar503sv/envy/releases/latest) e instálalo:

```sh
sudo apt install ./envy-editor_0.1.1_amd64.deb
```

### Fedora

Descarga `envy-editor-0.1.1-1.x86_64.rpm` desde la [última versión](https://github.com/oscar503sv/envy/releases/latest) e instálalo:

```sh
sudo dnf install ./envy-editor-0.1.1-1.x86_64.rpm
```

Los paquetes nativos y el Flatpak usan el mismo ID de aplicación, así que instala solo uno. Para comprobar cualquier descarga, pon `SHA256SUMS` junto al archivo y ejecuta `sha256sum -c SHA256SUMS --ignore-missing`.

### Desde el código fuente

Envy necesita Rust 1.95, GTK 4.14 y libadwaita 1.5 o posterior. [CONTRIBUTING.es.md](CONTRIBUTING.es.md#compilar-y-probar) indica los paquetes para Fedora y Debian/Ubuntu; después ejecuta:

```sh
cargo run --locked
```

## Primeros pasos

- **Editar un archivo:** `envy .env`, doble clic en un archivo `.env` en GNOME Files, o **Abrir archivo** en la pantalla de bienvenida. Cada archivo se abre en su propia ventana.
- **Organizar tus proyectos:** ejecuta `envy` sin argumentos y pulsa **Añadir proyecto…**. Añade carpetas de servicio a un proyecto para ver juntos todos sus entornos.
- **Varios archivos a la vez:** `envy .env .env.local`. Si Envy ya está abierto, los archivos se abren en esa instancia, y un archivo que ya está abierto pasa al frente.

Dentro del sandbox de Flatpak, Envy solo ve los archivos que le das. Desde una terminal, pásalos por el portal de documentos:

```sh
flatpak run --file-forwarding io.github.oscar503sv.Envy @@ .env .env.local @@
```

O añade un alias y termina la orden con `@@`, por ejemplo `envy .env @@`:

```sh
alias envy='flatpak run --file-forwarding io.github.oscar503sv.Envy @@'
```

Envy solo se registra para los archivos `.env`, `.env.*` y `*.env`. Tu editor de texto conserva el resto de archivos de texto y sigue apareciendo en **Abrir con**.

## Privacidad

- Todo se queda en tu equipo. El Flatpak no tiene ningún permiso de red.
- Los valores nunca aparecen en logs, mensajes de error ni en la configuración de Envy. La lista de proyectos solo guarda rutas, nombres y etiquetas.
- `$VAR`, `${VAR}` y `$(command)` se muestran como texto, nunca se expanden ni se ejecutan.
- No se copia nada al portapapeles salvo que lo pidas. Recuerda que el portapapeles puede conservar lo que copias.

## Conviene saber

- Envy es un editor local, **no** un gestor de secretos remoto, ni un IDE, ni una herramienta de despliegue.
- Admite un subconjunto documentado de dotenv: `CLAVE=valor`, comillas simples y dobles, valores multilínea, `export` y comentarios. Lo demás se muestra en solo lectura y se conserva byte a byte. Consulta [la referencia de sintaxis](docs/SYNTAX.md).
- No abre archivos de más de 8 MiB o 200 000 líneas, y solo admite archivos locales.
- La detección de cambios externos es cuidadosa, pero no es un bloqueo. La lista completa está en [limitaciones conocidas](docs/LIMITATIONS.es.md).
- La interfaz está en inglés y en español.

## Contribuir

Los informes de errores, las traducciones y los parches son bienvenidos. Empieza por [CONTRIBUTING.es.md](CONTRIBUTING.es.md), que también explica cómo compilar, probar y empaquetar Envy. Las traducciones están en [`po/`](po/README.md). **Nunca incluyas secretos reales** en issues, pull requests, capturas ni fixtures de prueba. Quienes participan siguen el [código de conducta](CODE_OF_CONDUCT.es.md).

¿Encontraste una vulnerabilidad? Repórtala en privado como explica la [política de seguridad](SECURITY.es.md), no en un issue.

Los cambios entre versiones están en el [registro de cambios](CHANGELOG.md).

## Licencia

Envy es software libre, publicado bajo la [GNU General Public License v3.0 o posterior](LICENSE).
