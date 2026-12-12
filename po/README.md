# Traducciones de Envy

Las cadenas fuente están en inglés y el catálogo español está en `es.po`.
En Rust, usa `gettext("…")` para el texto visible y
`ngettext("…", "…", count)` cuando cambie según la cantidad. Pasa literales
completos a gettext, usa marcadores como `{count}` y sustitúyelos después de
traducir. Añade un comentario `// Translators: …` antes de la llamada si el
sentido de la cadena o de sus marcadores necesita contexto. En GtkBuilder,
marca las propiedades visibles con `translatable="yes"` y usa el dominio
`envy` en la interfaz. Añade los archivos que tengan cadenas a `POTFILES.in`.

1. Ejecuta `scripts/update-po.sh` con GNU gettext 0.26 o posterior para regenerar
   `envy.pot` y actualizar los catálogos de los idiomas de `LINGUAS`.
2. Traduce las entradas nuevas o marcadas como `fuzzy` y quita esa marca
   cuando estén revisadas. Conserva todos los marcadores de cada forma singular
   o plural. La traducción de mensajes de estado y errores debe respetar las
   mismas reglas de privacidad que el inglés.
3. Ejecuta `msgfmt --check --statistics -o /dev/null po/es.po` y
   `cargo test --locked --test i18n_catalog --test i18n_runtime`. Estas pruebas
   no necesitan `xgettext`. La prueba de carga requiere `msgfmt` y el locale
   instalado `es_ES.UTF-8`. GNU gettext puede ignorar `LANGUAGE` también con
   `C.UTF-8`, por lo que la prueba fija `LC_ALL=es_ES.UTF-8` y `LANGUAGE=es`
   en un proceso independiente.

Flatpak compila e instala los catálogos en `/app/share/locale`. En otras
instalaciones, Envy busca `../share/locale` desde el directorio del ejecutable.
Puedes fijar otra ruta al compilar con `ENVY_LOCALEDIR`.

Para probar la ventana y la ayuda de la línea de comandos en español:

```sh
localedir=$(mktemp -d)
mkdir -p "$localedir/es/LC_MESSAGES"
msgfmt --check -o "$localedir/es/LC_MESSAGES/envy.mo" po/es.po
LC_ALL=es_ES.UTF-8 LANGUAGE=es ENVY_LOCALEDIR="$localedir" cargo run -- --help
LC_ALL=es_ES.UTF-8 LANGUAGE=es ENVY_LOCALEDIR="$localedir" cargo run
rm -r "$localedir"
```
