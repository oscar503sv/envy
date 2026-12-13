# Guion de pruebas manuales de UI y sistema — ENV-T071

Este guion cubre las comprobaciones manuales que no se pueden automatizar con fiabilidad: teclado y foco, política de deshacer, conflictos con otros programas, enlaces simbólicos, permisos, accesibilidad, ventana estrecha, temas y los flujos de Workspace y Flatpak que aún no tienen interfaz completa.

Está pensado para ejecutarse **sin conocer el código**. Cada caso indica qué se prueba, qué hace falta, los pasos exactos, el resultado esperado, qué evidencia guardar y una casilla de resultado.

> **Datos de prueba:** todos los ejemplos usan valores falsos con el centinela `ENVY_TEST_SENTINEL_9F2C`. No pegues secretos reales, credenciales reales ni rutas personales en capturas, informes o incidencias. Si necesitas un valor distinto, usa otro texto que empiece por `ENVY_TEST_SENTINEL_9F2C`.

---

## 1. Cómo preparar el entorno

### 1.1 Compilar y ejecutar Envy

Requisitos: Rust 1.95 o posterior, GTK 4 y libadwaita 1.5 o posterior. En Fedora:

```sh
sudo dnf install glib2-devel gtk4-devel libadwaita-devel
```

En Debian/Ubuntu:

```sh
sudo apt install libglib2.0-dev libgtk-4-dev libadwaita-1-dev
```

Desde la raíz del repositorio:

```sh
cargo build --locked
cargo run --locked -- /ruta/al/archivo.env
```

Para abrir una ruta relativa, ejecuta el binario desde la carpeta que contiene el archivo:

```sh
cd /ruta/al/proyecto
/path/al/repositorio/target/debug/envy .env
```

`cargo run --locked -- .env` también funciona si el directorio actual es el del archivo. El `README.md` describe las dependencias y los comandos de compilación; este guion añade los pasos manuales.

### 1.2 Crear los archivos de muestra

Ejecuta este bloque en una terminal. Crea todo bajo `$HOME/.cache/envy-manual-tests` (no en `/tmp`, que en algunos equipos es pequeño) y no toca archivos del usuario:

```sh
BASE="$HOME/.cache/envy-manual-tests"
umask 077
rm -rf -- "$BASE"
mkdir -p -- "$BASE"
cd "$BASE"

cat > sample.env <<'EOF'
# Datos falsos solo para ENV-T071.
APP_NAME=ENVY_TEST_SENTINEL_9F2C
DEBUG=true
DATABASE_URL=postgres://sentinel.invalid/envy
DATABASE_PASSWORD=ENVY_TEST_SENTINEL_9F2C
API_TOKEN=ENVY_TEST_SENTINEL_9F2C
SINGLE_QUOTED='ENVY_TEST_SENTINEL_9F2C'
DOUBLE_QUOTED="ENVY_TEST_SENTINEL_9F2C"
ESCAPED_CR="ENVY_TEST_SENTINEL_9F2C\r"
export EXPORTED_KEY=ENVY_TEST_SENTINEL_9F2C
RAW_EXPORT

INLINE=ENVY_TEST_SENTINEL_9F2C # comentario final falso
MULTILINE="primera linea falsa
segunda linea falsa"
DUP_KEY=ENVY_TEST_SENTINEL_9F2C_ONE
DUP_KEY=ENVY_TEST_SENTINEL_9F2C_TWO
ESTO NO ES UNA ASIGNACION
CMD_LITERAL=$(touch /tmp/envy-should-not-exist-9F2C)
EOF

cp sample.env sample.before
cp sample.env second.env
cp sample.env existing.env

# BOM UTF-8, CRLF, LF, CR y ausencia de salto final en el mismo archivo.
printf '\xef\xbb\xbf# BOM y saltos mezclados\r\nAPP_NAME=ENVY_TEST_SENTINEL_9F2C\r\nDEBUG=true\nSINGLE=\x27ENVY_TEST_SENTINEL_9F2C\x27\rEND=ENVY_TEST_SENTINEL_9F2C' > bytes.env
cp bytes.env bytes.before

# UTF-8 no válido.
printf 'APP_NAME=ENVY_TEST_SENTINEL_9F2C\nBAD=\xff\xfe\n' > invalid-utf8.bin

# Solo lectura y enlaces simbólicos.
cp sample.env readonly.env
chmod 0400 readonly.env
ln -s sample.env link.env
ln -s no-such-file dangling.env

# Pegado: asignaciones válidas, duplicadas y no válidas.
cat > paste-valid.txt <<'EOF'
NEW_KEY=ENVY_TEST_SENTINEL_9F2C
DUP_KEY=ENVY_TEST_SENTINEL_9F2C_THREE
EOF

cat > paste-mixed.txt <<'EOF'
OK_KEY=ENVY_TEST_SENTINEL_9F2C
DUP_KEY=ENVY_TEST_SENTINEL_9F2C_FOUR
esta linea no es una asignacion
BAD-KEY=ENVY_TEST_SENTINEL_9F2C
EOF

: > paste-200.txt
i=1
while [ "$i" -le 200 ]; do
  printf 'PASTE_KEY_%03d=ENVY_TEST_SENTINEL_9F2C\n' "$i" >> paste-200.txt
  i=$((i + 1))
done
cp paste-200.txt paste-201.txt
printf 'PASTE_KEY_201=ENVY_TEST_SENTINEL_9F2C\n' >> paste-201.txt

# Carpeta de proyecto para Workspace.
mkdir -p project/sub
cat > project/.env <<'EOF'
PROJECT_KEY=ENVY_TEST_SENTINEL_9F2C
EOF
cp project/.env project/.env.local
cp project/.env project/.env.example
cp project/.env project/.env.example.txt
cp project/.env project/.envrc
cp project/.env project/app.env
cp project/.env project/sub/.env

echo "Muestras creadas en $BASE"
```

Para copiar un pegado al portapapeles en Wayland:

```sh
wl-copy < "$BASE/paste-valid.txt"
```

En X11:

```sh
xclip -selection clipboard < "$BASE/paste-valid.txt"
```

Si no tienes `wl-copy` ni `xclip`, abre el archivo en un editor de texto, selecciónalo todo con `Ctrl+A`, cópialo con `Ctrl+C` y vuelve a Envy.

### 1.3 Entorno de la ejecución

Anota estos datos en cada ejecución. La columna «Observado» es la referencia del equipo donde se redactó el guion; la columna «Ejecución» se rellena a mano.

| Dato | Observado | Ejecución |
|---|---|---|
| Distribución | Fedora Linux 44 Workstation | |
| GNOME Shell | 50.6 | |
| GTK 4 | 4.22.5 (`pkg-config --modversion gtk4`) | |
| libadwaita | 1.9.4 (`pkg-config --modversion libadwaita-1`) | |
| GLib | 2.88.4 (`pkg-config --modversion glib-2.0`) | |
| Sesión | Wayland (`echo "$XDG_SESSION_TYPE"`) | |
| Rust / Cargo | 1.95.0 | |
| Lector de pantalla | Orca instalado (`orca --version`) | |
| Flatpak | 1.18.6; runtime `org.gnome.Platform//51` disponible | |
| Escala / resolución | 100 %, 1920×1080 (anotar la real) | |

Referencia de Flatpak según D-06: `org.gnome.Platform//51`, GTK 4.24.1 y libadwaita 1.10.0.

### 1.4 Convenciones del guion

- **Quick Edit:** abrir y editar un archivo directamente, sin registrarlo como proyecto. Es el modo de `envy archivo.env`.
- **Workspace:** la vista de proyectos registrados y sus archivos. En esta compilación solo existe la acción `Add Project…`; la barra lateral llega con ENV-T059.
- **Fila:** cada línea del editor. Puede ser una asignación editable, un comentario, una línea vacía o una línea `Raw` (sintaxis que Envy no interpreta).
- **Borrador:** texto escrito en una fila que todavía no se ha confirmado con `Enter`, con el botón de aplicar o con `Ctrl+S`.
- **Banner:** aviso persistente que aparece debajo de la cabecera, con un único botón de acción.
- **Toast:** aviso temporal en la parte inferior de la ventana.
- **Estado:** texto e icono a la izquierda, sobre la lista: `Unchanged`, `Modified`, `Conflict`, `Read-only…` o `File unavailable…`.
- **`ENV-T###` y `D-xx`:** identificadores de las tareas y decisiones del proyecto. Se incluyen para trazabilidad; no hacen falta para ejecutar los pasos.
- Las rutas de menú se escriben así: botón de menú de tres líneas junto al botón `Save` (tooltip `Document actions`) → `Copy Document`.
- «Nativo» significa ejecutar `target/debug/envy` fuera de Flatpak. «Flatpak» significa `flatpak run io.github.oscar503sv.Envy` con el Flatpak construido desde `packaging/flatpak/`.

Marca el resultado de cada caso en su tabla final. `No aplica` solo es válido si la función aún no existe en la compilación probada; escribe en `Notas` qué tarea la introduce.

---

## 2. Casos de prueba

### 2.1 Situación A: Quick Edit y fidelidad del archivo

<a id="mt-001"></a>
### MT-001 — Editar una variable desde la terminal y guardar

| Campo | Valor |
|---|---|
| Criterio | PRD §3 Situación A; §6 US-01 (ruta relativa); US-02 (solo cambia el valor editado) |
| Precondiciones | `$BASE/sample.env` creado; terminal en `$BASE`; ninguna ventana de Envy abierta |
| Entorno | Nativo |

**Pasos**

1. Ejecuta `cd "$BASE" && /ruta/al/repositorio/target/debug/envy sample.env`.
2. Comprueba que la ventana se titula `sample.env` y que la lista muestra `APP_NAME`, `DEBUG`, `DATABASE_URL`, etc.
3. Haz clic en el valor de `DATABASE_URL`, selecciónalo con `Ctrl+A`, escribe `postgres://ENVY_TEST_SENTINEL_9F2C.invalid/envy` y pulsa `Enter`.
4. Comprueba el estado: debe pasar de `Unchanged` a `Modified`.
5. Pulsa `Save` (o `Ctrl+S`).
6. Cierra la ventana con `Ctrl+W`.

**Resultado esperado**

1. Se abre una sola ventana de Quick Edit, sin pedir registrar un proyecto.
2. Solo cambia el valor de `DATABASE_URL`; comentarios, comillas, espacios y saltos de línea del resto no cambian.
3. Aparece el toast `Saved` y el estado vuelve a `Unchanged`.
4. El archivo en disco contiene el valor nuevo y conserva el resto de bytes.
5. No se crea ni modifica `~/.config/envy/projects.toml` por abrir un archivo directo.

**Evidencia**

- Captura antes/después de la fila y del estado.
- `diff -u "$BASE/sample.before" "$BASE/sample.env"` (solo debe mostrar la línea de `DATABASE_URL`).
- `sha256sum "$BASE/sample.env"` después de guardar.
- `stat -c '%a %U %G %s' "$BASE/sample.env"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-002"></a>
### MT-002 — Ruta absoluta y archivo directo no registrado

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01 (ruta absoluta; no registrar como proyecto) |
| Precondiciones | `$BASE/sample.env`; `~/.config/envy/projects.toml` existente o ausente (anotar su hash) |
| Entorno | Nativo |

**Pasos**

1. Anota `sha256sum "${XDG_CONFIG_HOME:-$HOME/.config}/envy/projects.toml" 2>/dev/null || echo "sin catalogo"`.
2. Ejecuta `/ruta/al/repositorio/target/debug/envy "$BASE/sample.env"`.
3. Cierra la ventana sin editar.
4. Repite el hash del catálogo.
5. Ejecuta desde `$BASE`: `cd "$BASE" && /ruta/al/repositorio/target/debug/envy ./sample.env`.
6. Cierra la ventana.

**Resultado esperado**

1. Ambas formas abren el mismo archivo.
2. El hash del catálogo no cambia y no aparece una entrada con `sample.env`.
3. La ruta relativa se interpreta desde el directorio actual, no desde el directorio del binario.
4. No se crea ningún archivo nuevo.

**Evidencia**

- Captura del título de la ventana.
- Salida de los dos `sha256sum` (o «sin catalogo»).
- `grep -n 'sample.env' "${XDG_CONFIG_HOME:-$HOME/.config}/envy/projects.toml"` (debe estar vacío).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-003"></a>
### MT-003 — Abrir sin argumentos: bienvenida y selector de archivo

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01 (sin argumento); §7.1 |
| Precondiciones | Ninguna ventana de Envy; `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Ejecuta `/ruta/al/repositorio/target/debug/envy` sin argumentos.
2. Comprueba el título `Envy`, la descripción `Open a .env file to start editing.` y los botones `Open File…` y `Add Project…`.
3. Pulsa `Open File…` o `Ctrl+O`.
4. En el selector, comprueba el título `Open File` y los filtros `Environment Files` y `All Files`.
5. Selecciona `$BASE/sample.env` y ábrelo.
6. Cierra la ventana.

**Resultado esperado**

1. Sin argumentos se muestra la bienvenida (hoy no existe restauración de la última vista; llegará con ENV-T061).
2. El selector abre con el filtro `Environment Files` seleccionado y admite `.env*` y `*.env`.
3. Al elegir el archivo, la ventana de bienvenida pasa a mostrar el editor.
4. `Esc` cierra el selector sin abrir nada.

**Evidencia**

- Captura de la bienvenida.
- Captura del selector con los filtros.
- Captura del editor abierto.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-004"></a>
### MT-004 — Abrir otro archivo con cambios sin guardar

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01 (no descartar otra sesión); D-15 |
| Precondiciones | `$BASE/sample.env` y una copia `$BASE/second.env` |
| Entorno | Nativo |

**Pasos**

1. Crea la segunda muestra: `cp "$BASE/sample.env" "$BASE/second.env"`.
2. Abre `sample.env`.
3. Cambia `DEBUG` a `false` y confirma con `Enter`, pero no guardes.
4. Pulsa `Ctrl+O`, elige `second.env` y ábrelo.
5. Comprueba el número de ventanas y el estado de cada una.
6. Vuelve a la primera ventana y comprueba que el valor `false` sigue ahí.
7. Cierra las dos ventanas; en la primera aparecerá el diálogo de cierre.

**Resultado esperado**

1. El archivo nuevo se abre en **otra ventana**; no se reemplaza ni se descarta la sesión anterior.
2. La primera ventana sigue en estado `Modified` con el borrador confirmado.
3. La segunda ventana está en `Unchanged`.
4. Al cerrar la primera, Envy pregunta antes de perder los cambios.

**Evidencia**

- Captura de las dos ventanas.
- Captura del estado `Modified` de la primera.
- `sha256sum` de `sample.env` (no debe haberse guardado).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-005"></a>
### MT-005 — Errores al abrir archivos

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01 (archivo inexistente, inaccesible, no regular o no editable) |
| Precondiciones | `$BASE`; crear `carpeta/` y `sin-permiso.env` |
| Entorno | Nativo |

**Pasos**

1. Prepara los casos:
   ```sh
   mkdir -p "$BASE/carpeta"
   cp "$BASE/sample.env" "$BASE/sin-permiso.env"
   chmod 000 "$BASE/sin-permiso.env"
   python3 -c "import sys; sys.stdout.write('\\n' * 200001)" > "$BASE/enorme.env"
   ```
2. Ejecuta `envy "$BASE/no-existe.env"`.
3. Ejecuta `envy "$BASE/carpeta"`.
4. Ejecuta `envy "$BASE/sin-permiso.env"`.
5. Ejecuta `envy "$BASE/enorme.env"` (200 001 líneas vacías, D-59).
6. En cada diálogo, pulsa `Esc` o `Close`.
7. Comprueba con `ls -la "$BASE"` que no se creó ningún archivo nuevo.

**Resultado esperado**

1. Se abre `Could Not Open File` con un mensaje legible, sin traza ni detalles internos.
2. Archivo inexistente: `The file could not be found.`
3. Carpeta: `Choose a regular file. Folders and other special files cannot be opened.`
4. Sin permiso de lectura: `You do not have permission to read this file.`
5. Más de 200 000 líneas: `This file has too many lines to open.`, en menos de un segundo y sin que Envy ocupe cientos de MB.
6. `Esc` cierra el diálogo de error.
7. No se crea el archivo que faltaba ni se modifica el archivo sin permiso.

**Evidencia**

- Captura de cada diálogo.
- `ls -la "$BASE"` antes y después.
- `stat -c '%a %s' "$BASE/sin-permiso.env"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-006"></a>
### MT-006 — Abrir y serializar sin cambios produce los mismos bytes

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (fidelidad byte a byte); ENV-001 |
| Precondiciones | `$BASE/sample.env`; portapapeles disponible |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`.
2. Sin editar nada, abre el menú `Document actions` → `Copy Document`.
3. Pega el portapapeles en un archivo nuevo:
   ```sh
   wl-paste > "$BASE/copied.env"    # Wayland
   # o: xclip -selection clipboard -o > "$BASE/copied.env"
   ```
4. Compara: `cmp "$BASE/sample.env" "$BASE/copied.env"`.
5. Comprueba que el botón `Save` está deshabilitado y que `Ctrl+S` no cambia nada.
6. Cierra la ventana.

**Resultado esperado**

1. `cmp` termina sin salida y con código 0.
2. El documento copiado incluye comentarios, líneas `Raw`, comillas, espacios y saltos tal cual.
3. `Save` está deshabilitado porque no hay cambios.
4. El archivo en disco no cambia.

**Evidencia**

- `cmp` y su código de salida (`echo $?`).
- `sha256sum "$BASE/sample.env" "$BASE/copied.env"`.
- Captura del botón `Save` deshabilitado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-007"></a>
### MT-007 — Editar un valor sin tocar BOM, saltos ni líneas vecinas

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (bytes no modificados, BOM, LF/CRLF/CR); D-11 |
| Precondiciones | `$BASE/bytes.env` y `$BASE/bytes.before` |
| Entorno | Nativo |

**Pasos**

1. Abre `bytes.env`.
2. Comprueba con `xxd -l 3 "$BASE/bytes.env"` que empieza por `ef bb bf` (BOM).
3. Cambia `DEBUG` de `true` a `false` y confirma con `Enter`.
4. Pulsa `Save`.
5. Compara antes y después:
   ```sh
   cmp -l "$BASE/bytes.before" "$BASE/bytes.env" | head
   xxd -l 3 "$BASE/bytes.env"
   file "$BASE/bytes.env"
   ```
6. Comprueba en un editor hexadecimal que el BOM sigue al principio y que los terminadores `\r\n`, `\n` y `\r` no se normalizan.

**Resultado esperado**

1. Solo cambian los bytes de `true` a `false` en la línea de `DEBUG`.
2. El BOM sigue presente y no se duplica.
3. Los terminadores mezclados se conservan.
4. Las líneas no editadas se devuelven literalmente, incluida la línea final sin salto.
5. No se reformatea ninguna comilla ni espacio.

**Evidencia**

- Salida de `cmp -l` y `xxd` antes/después.
- Captura de la fila editada.
- `sha256sum` de ambos archivos.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-008"></a>
### MT-008 — Sintaxis admitida, comentarios, multilínea y líneas Raw

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (asignaciones, comillas, multilínea, comentarios, Raw, sin ejecución) |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`.
2. Localiza y comprueba estas filas:
   - `APP_NAME` sin comillas.
   - `SINGLE_QUOTED` con comillas simples.
   - `DOUBLE_QUOTED` con comillas dobles.
   - `export EXPORTED_KEY=…` con prefijo `export`.
   - `MULTILINE` con dos líneas físicas.
   - `INLINE=… # comentario final`.
   - `RAW_EXPORT`, `ESTO NO ES UNA ASIGNACION` y la línea vacía.
   - Las dos apariciones de `DUP_KEY`.
3. Comprueba que comentarios, líneas vacías y líneas Raw muestran `Unmodified`, `Blank line` o `Syntax not editable`, y que no ofrecen un control de valor editable.
4. Comprueba que `CMD_LITERAL=$(touch /tmp/envy-should-not-exist-9F2C)` se muestra como texto literal.
5. Comprueba que no existe `/tmp/envy-should-not-exist-9F2C`.
6. Cierra sin guardar.

**Resultado esperado**

1. Las asignaciones estándar y `export` son editables.
2. El valor multilínea se muestra en una fila expandible; no se pierde ningún salto.
3. Comentarios y Raw se ven pero no se editan con controles estructurados.
4. `$VAR`, `${VAR}` y `$(comando)` se muestran literalmente; Envy no ejecuta nada.
5. El archivo `/tmp/envy-should-not-exist-9F2C` no se crea.
6. Las claves duplicadas aparecen como dos filas independientes, sin colapsarse.

**Evidencia**

- Captura de la lista con las etiquetas `Unmodified`, `Syntax not editable` y `Blank line`.
- Captura de la fila multilínea.
- `test ! -e /tmp/envy-should-not-exist-9F2C && echo "no ejecutado"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-009"></a>
### MT-009 — Archivo con UTF-8 no válido

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (rechazar edición estructurada sin reescribir); D-33 |
| Precondiciones | `$BASE/invalid-utf8.bin`; anotar `sha256sum` |
| Entorno | Nativo |

**Pasos**

1. Anota `sha256sum "$BASE/invalid-utf8.bin"`.
2. Ábrelo con Envy.
3. Comprueba el título de la ventana y la página de estado.
4. Intenta editar, guardar con `Ctrl+S` y añadir con `Ctrl+N`.
5. Cierra la ventana y repite el hash.

**Resultado esperado**

1. Se muestra la página `Structured editing unavailable`.
2. La descripción es `This file is not valid UTF-8. Envy leaves the file untouched and hides its contents.`
3. No se muestra ningún contenido del archivo.
4. `Save`, `Ctrl+S`, `Ctrl+N`, `Delete variable` y el pegado están deshabilitados o no hacen nada.
5. El hash no cambia; Envy no reescribe ni convierte el archivo.

**Evidencia**

- Captura de la página de estado.
- Los dos `sha256sum` y `cmp` del archivo.
- Captura del botón `Save` deshabilitado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-010"></a>
### MT-010 — Conversión explícita de comillas

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (conversión explícita si el valor no cabe en el estilo actual); D-11 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`.
2. En la fila `SINGLE_QUOTED` (comillas simples), escribe `ENVY_TEST_SENTINEL_9F2C'quote` y pulsa `Enter`.
3. Comprueba el diálogo.
4. Pulsa `Cancel`.
5. Repite el paso 2 y pulsa `Convert to Double Quotes`.
6. Guarda y comprueba la línea en disco.

**Resultado esperado**

1. Aparece el diálogo `Convert Value to Double Quotes?`.
2. El motivo es `The value contains a single quote.`
3. `Cancel` no modifica el valor ni el archivo.
4. `Convert to Double Quotes` cambia el estilo de esa asignación a comillas dobles, solo con la confirmación.
5. El resto de la línea conserva prefijo, nombre, separador y sufijo compatibles.

**Evidencia**

- Captura del diálogo.
- `grep -n 'SINGLE_QUOTED' "$BASE/sample.env"` antes/después.
- `sha256sum` del archivo.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.2 Crear, eliminar, pegar y deshacer

<a id="mt-011"></a>
### MT-011 — Agregar una variable con Ctrl+N

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (nueva clave al final, nombre válido, newline final); D-39 |
| Precondiciones | `$BASE/sample.env` (termina con salto de línea) |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y pulsa `Ctrl+N`.
2. Con el campo `Key` vacío, comprueba que `Add` está deshabilitado.
3. Escribe `1INVALID`; comprueba el error y que `Add` sigue deshabilitado.
4. Escribe `NEW_KEY`; comprueba que `Add` se habilita.
5. Escribe `DATABASE_URL`; comprueba el aviso `This key already exists` y que `Add` sigue habilitado.
6. Vuelve a `NEW_KEY`, escribe en `Value` `ENVY_TEST_SENTINEL_9F2C` y pulsa `Add`.
7. Comprueba la última línea y guarda.

**Resultado esperado**

1. El diálogo se titula `Add Variable` y tiene `Key`, `Value`, `Cancel` y `Add`.
2. Una clave inválida muestra `The key must start with a letter or underscore and use only letters, digits and underscores.` y bloquea `Add`.
3. Una clave duplicada muestra `This key already exists` pero **permite** añadirla.
4. La variable se añade al final, con el estilo de salto dominante y respetando el newline final del archivo.
5. El foco vuelve a la fila nueva; el estado pasa a `Modified`.

**Evidencia**

- Captura de los tres estados del diálogo.
- `tail -n 3 "$BASE/sample.env"` antes/después.
- `cmp`/`diff` del archivo.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-012"></a>
### MT-012 — Eliminar solo la aparición elegida de una clave duplicada

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (eliminar solo la ocurrencia); D-40 |
| Precondiciones | `$BASE/sample.env` con dos `DUP_KEY` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y localiza las dos filas `DUP_KEY`.
2. Pulsa el botón de papelera de la **primera** aparición.
3. Comprueba el toast y el número de apariciones restantes.
4. Pulsa `Undo` en el toast.
5. Repite el borrado y pulsa `Ctrl+Z`.
6. Guarda y comprueba el archivo.

**Resultado esperado**

1. No aparece un diálogo de confirmación.
2. Se elimina solo la primera aparición; la segunda sigue visible.
3. Aparece el toast `Variable deleted` con el botón `Undo`.
4. `Undo` y `Ctrl+Z` restauran la aparición eliminada.
5. El archivo guardado conserva exactamente una aparición de `DUP_KEY`.

**Evidencia**

- Captura antes/después de las dos filas.
- Captura del toast.
- `grep -n 'DUP_KEY' "$BASE/sample.env"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-013"></a>
### MT-013 — Pegar variables con vista previa y decisión para claves existentes

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (pegado con previsualización y decisión); US-04 (vista previa oculta); D-44 |
| Precondiciones | `$BASE/sample.env`; `paste-valid.txt` en el portapapeles |
| Entorno | Nativo |

**Pasos**

1. Copia `paste-valid.txt` al portapapeles.
2. Abre `sample.env` y pulsa `Ctrl+Shift+V` (o menú `Document actions` → `Paste Variables…`).
3. Comprueba el título `Paste Variables`, el resumen `Assignments to add`, `Existing keys`, `Ignored comment and blank lines` e `Invalid lines`.
4. Comprueba que los valores aparecen como `Hidden value` y que `Show values` está desactivado.
5. Activa `Show values` y comprueba que se ven los valores; desactívalo otra vez.
6. En la fila de `DUP_KEY`, abre el desplegable `Choose…` y elige `Add as new`.
7. Pulsa `Apply`; comprueba el toast y el resultado.
8. Pulsa `Ctrl+Z` una vez.

**Resultado esperado**

1. El diálogo muestra una fila por asignación y una etiqueta `New` o `Existing key (N)`.
2. La vista previa **no** muestra valores por defecto; el interruptor `Show values` empieza desactivado y no persiste.
3. Sin una decisión para cada clave existente, `Apply` está deshabilitado.
4. `Add as new` añade una tercera aparición de `DUP_KEY` al final; no reemplaza ninguna.
5. `Apply` inserta el lote completo como **una sola** operación de historial.
6. Un solo `Ctrl+Z` deshace todo el pegado.

**Evidencia**

- Captura del diálogo con valores ocultos y con `Show values` activo.
- Captura del desplegable y de la etiqueta accesible.
- `grep -n 'NEW_KEY\|DUP_KEY' "$BASE/sample.env"` antes/después.
- Captura del toast de resultado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-014"></a>
### MT-014 — Pegado parcial, líneas inválidas y límite de 200 filas

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (no aplicar parcialmente sin confirmación; cancelar o insertar solo lo válido); D-44 |
| Precondiciones | `paste-mixed.txt`, `paste-200.txt`, `paste-201.txt`; `sample.env` |
| Entorno | Nativo |

**Pasos**

1. Copia `paste-mixed.txt` al portapapeles y abre `Paste Variables…`.
2. Comprueba el resumen: `Invalid lines: 2` y el aviso `Lines … cannot be read`.
3. Comprueba que `Apply` está deshabilitado y que la casilla `Insert only the valid assignments` está desactivada.
4. Pulsa `Cancel`; comprueba que el archivo no cambia.
5. Repite el pegado, elige `Add as new` para `DUP_KEY`, activa `Insert only the valid assignments` y pulsa `Apply`.
6. Copia `paste-200.txt` y comprueba que se muestran las 200 filas.
7. Copia `paste-201.txt` y comprueba el texto `Additional assignments: 1`.
8. Copia un archivo solo con líneas inválidas y comprueba `There are no assignments to paste`.

**Resultado esperado**

1. En el primer intento no se inserta nada: no hay aplicación parcial silenciosa.
2. La casilla de confirmación explícita permite insertar **solo** las asignaciones válidas.
3. Las claves existentes siguen necesitando una decisión (`Add as new` o `Replace line N`).
4. Con 200 filas se ven todas; con 201 aparece `Additional assignments: 1` y no se pierde ninguna al aplicar.
5. Si no hay asignaciones válidas, `Apply` está deshabilitado.

**Evidencia**

- Capturas de los resúmenes y de la casilla.
- `grep -c 'OK_KEY' "$BASE/sample.env"` y `grep -c 'BAD-KEY' "$BASE/sample.env"` (el segundo debe ser 0).
- Captura de `Additional assignments: 1`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-015"></a>
### MT-015 — Deshacer y rehacer todas las operaciones admitidas

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (undo/redo de editar, crear, eliminar y pegar; historial por documento); D-13 |
| Precondiciones | `$BASE/sample.env`; `paste-valid.txt` copiado |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`.
2. Edita un valor y confirma con `Enter`.
3. Añade `NEW_KEY` con `Ctrl+N`.
4. Elimina una aparición de `DUP_KEY`.
5. Pega `paste-valid.txt` y resuelve la clave existente con `Add as new`.
6. Pulsa `Ctrl+Z` una vez por cada operación (cuatro en total), comprobando el estado tras cada pulsación.
7. Pulsa `Ctrl+Shift+Z` cuatro veces.
8. Abre `second.env` en otra ventana, edita y pulsa `Ctrl+Z`; comprueba que la primera ventana no cambia.
9. Cierra y reabre `sample.env`; comprueba que el historial está vacío.

**Resultado esperado**

1. Cada `Ctrl+Z` deshace exactamente una operación, en orden inverso.
2. El pegado se deshace en **un solo** paso.
3. `Ctrl+Shift+Z` y `Ctrl+Y` rehacen en orden.
4. El historial es por documento: deshacer en una ventana no afecta a la otra.
5. Al cerrar y reabrir, no se puede deshacer nada de la sesión anterior.
6. Los estados `Modified`/`Unchanged` acompañan a cada operación.

**Evidencia**

- Captura de la secuencia de estados.
- `diff` del archivo antes/después de cada bloque.
- Captura de las dos ventanas tras el paso 8.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-016"></a>
### MT-016 — Deshacer después de guardar no revierte el disco

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-03 (tras guardar, deshacer vuelve a marcar modificado; no revierte solo el disco) |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DEBUG` a `false` y guarda con `Ctrl+S`.
2. Anota `sha256sum "$BASE/sample.env"`.
3. Pulsa `Ctrl+Z`.
4. Comprueba el estado y el valor en pantalla.
5. Repite el hash del archivo.
6. Pulsa `Ctrl+Shift+Z` y vuelve a guardar.
7. Cierra la ventana.

**Resultado esperado**

1. Tras guardar, el estado es `Unchanged`.
2. `Ctrl+Z` cambia el documento a `Modified` y muestra el valor anterior (`true`).
3. El archivo en disco **no** cambia al deshacer; el hash es el mismo del paso 2.
4. `Ctrl+Shift+Z` rehace el cambio y el siguiente guardado lo publica.

**Evidencia**

- Captura de los estados `Unchanged` → `Modified`.
- Los dos `sha256sum` del paso 2 y del paso 5.
- `grep -n 'DEBUG' "$BASE/sample.env"` tras cada paso.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.3 Portapapeles, secretos y vista

<a id="mt-017"></a>
### MT-017 — Copiar el valor actual de una variable

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-04 (copiar el valor editable actual, no el del disco); ENV-011 |
| Precondiciones | `$BASE/sample.env`; `wl-paste` o `xclip` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DATABASE_URL` y confirma con `Enter` (sin guardar).
2. Pulsa el botón `Copy value` de esa fila.
3. Comprueba el toast y el portapapeles:
   ```sh
   wl-paste        # Wayland
   xclip -selection clipboard -o   # X11
   ```
4. Escribe un borrador nuevo en otra fila **sin** confirmarlo y pulsa su botón `Copy value`.
5. Compara el portapapeles con el valor confirmado y con el borrador.
6. Cierra sin guardar.

**Resultado esperado**

1. Si el campo no tiene borrador, se copia el valor confirmado y decodificado, incluidos los cambios en memoria aún no guardados.
2. El toast es `Copied. Other apps can read the clipboard until it is replaced.`
3. Si hay un borrador, se copia el texto tal como aparece en el campo. Copiar conserva el borrador abierto.
4. No se copia nada automáticamente.

**Evidencia**

- Salida del portapapeles comparada con el valor esperado.
- Captura del toast.
- `sha256sum` del archivo (sin cambios).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-018"></a>
### MT-018 — Copiar el documento completo con cambios sin guardar

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-04 (copiar la serialización actual, con comentarios y Raw) |
| Precondiciones | `$BASE/sample.env`; portapapeles |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DEBUG` a `false` y confirma con `Enter` (sin guardar).
2. Menú `Document actions` → `Copy Document`.
3. Pega en `$BASE/copied-dirty.env`.
4. Compara con el archivo original:
   ```sh
   diff -u "$BASE/sample.env" "$BASE/copied-dirty.env"
   ```
5. Comprueba que el original en disco sigue con `DEBUG=true`.
6. Repite la copia en un archivo con una línea Raw y comprueba que aparece.

**Resultado esperado**

1. La copia contiene el cambio sin guardar.
2. Conserva comentarios, líneas Raw, comillas y saltos.
3. El archivo original no se modifica.
4. El toast de advertencia del portapapeles aparece también aquí.

**Evidencia**

- Salida de `diff -u`.
- `grep -n 'DEBUG' "$BASE/sample.env" "$BASE/copied-dirty.env"`.
- Captura del menú `Document actions`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-019"></a>
### MT-019 — Sin copia automática y máscara solo visual

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-04 (ninguna copia automática; la máscara es solo visual); D-17 |
| Precondiciones | `$BASE/sample.env`; `DATABASE_PASSWORD` y `API_TOKEN` presentes |
| Entorno | Nativo |

**Pasos**

1. Copia un texto centinela al portapapeles: `wl-copy ENVY_TEST_SENTINEL_9F2C_CLIPBOARD` (o `xclip`).
2. Abre `sample.env` sin pulsar ningún botón de copia.
3. Comprueba que el portapapeles sigue con el texto centinela.
4. Observa las filas `DATABASE_PASSWORD` y `API_TOKEN`: deben aparecer ocultas y con el botón `Show value`.
5. Pulsa `Show value` en una; comprueba que se ve el valor y que el botón pasa a `Hide value`.
6. Pulsa `Hide value`.
7. Cierra y reabre el archivo; comprueba que vuelven a estar ocultas.
8. Copia el valor oculto y comprueba que el portapapeles contiene el texto real (la máscara no cambia el contenido).

**Resultado esperado**

1. Abrir el archivo no copia nada.
2. Las claves que parecen secretas se ocultan por defecto, pero el archivo y la memoria conservan el valor.
3. La elección de mostrar/ocultar vive solo en la sesión y no se guarda en la configuración (D-17).
4. Copiar un valor oculto copia el texto real, con la advertencia del portapapeles.
5. La máscara no se presenta como borrado seguro.

**Evidencia**

- Salida del portapapeles antes/después de abrir.
- Captura de la fila oculta y revelada.
- `grep -n 'DATABASE_PASSWORD' "$BASE/sample.env"` (sin cambios).
- Captura de la reapertura con la fila oculta otra vez.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-020"></a>
### MT-020 — Portapapeles en Wayland (valor y documento)

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-04; nota heredada de ENV-T048/T049 (portapapeles solo probado en X11) |
| Precondiciones | Sesión Wayland; `wl-clipboard` instalado; `$BASE/sample.env` |
| Entorno | Nativo Wayland |

**Pasos**

1. Comprueba `echo "$XDG_SESSION_TYPE"` y que `wl-paste` funciona.
2. Abre `sample.env`.
3. Copia un valor con el botón `Copy value` y ejecuta `wl-paste`.
4. Copia el documento con `Copy Document` y guarda `wl-paste > "$BASE/wayland-copy.env"`.
5. Compara el documento copiado con el original.
6. Repite con `Alt+Tab` a otra aplicación y pega con `Ctrl+V`.

**Resultado esperado**

1. El valor y el documento llegan íntegros al portapapeles de Wayland.
2. `cmp` del documento copiado no muestra diferencias.
3. Pegar en otra aplicación funciona tras cambiar de ventana.
4. El toast de advertencia aparece en ambas operaciones.

**Evidencia**

- `wl-paste` y `cmp`.
- Captura del pegado en otra aplicación.
- Tipo de sesión (`Wayland`).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.4 Cambios externos y conflictos (Situación D)

<a id="mt-021"></a>
### MT-021 — Edición externa con el documento limpio y sin historial

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (recarga automática si no hay cambios locales); D-37 |
| Precondiciones | `$BASE/sample.env`; ninguna edición hecha desde que se abrió |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`.
2. Sin tocar nada, en otra terminal ejecuta:
   ```sh
   printf '# cambio externo\nAPP_NAME=ENVY_TEST_SENTINEL_9F2C_EXTERNAL\n' >> "$BASE/sample.env"
   ```
3. Vuelve a la ventana de Envy y espera un segundo.
4. Comprueba el toast, el estado y el contenido de la lista.
5. Cierra sin guardar.

**Resultado esperado**

1. Envy recarga el archivo automáticamente porque no hay cambios locales ni historial.
2. Aparece el toast `Reloaded`.
3. La lista muestra la línea y el valor nuevos; el estado es `Unchanged`.
4. No se muestra un banner de conflicto.

**Evidencia**

- Captura del toast y de la lista recargada.
- `sha256sum` antes/después.
- Captura del estado `Unchanged`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-022"></a>
### MT-022 — Edición externa con historial y documento limpio

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-37 (con historial no se recarga sola) |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DEBUG`, guarda con `Ctrl+S` y comprueba que el historial sigue disponible.
2. Sin editar nada más, ejecuta en otra terminal:
   ```sh
   sed -i 's/^APP_NAME=.*/APP_NAME=ENVY_TEST_SENTINEL_9F2C_EXTERNAL/' "$BASE/sample.env"
   ```
3. Vuelve a la ventana y espera dos segundos.
4. Comprueba el banner y que **no** se ha recargado solo.
5. Pulsa `Reload`.
6. Comprueba el toast y que `Ctrl+Z` ya no deshace la edición anterior.

**Resultado esperado**

1. Aparece el banner `The file changed on disk` con el botón `Reload`.
2. La lista no cambia hasta que el usuario pulsa `Reload`.
3. Tras `Reload`, aparece `Reloaded` y se muestra la versión externa.
4. El historial anterior se descarta y empieza uno nuevo (D-37).
5. No se pierde ningún cambio externo.

**Evidencia**

- Captura del banner antes de recargar.
- Captura del toast `Reloaded`.
- Captura de `Ctrl+Z` sin efecto tras recargar.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-023"></a>
### MT-023 — Situación D: edición externa con cambios locales sin guardar

| Campo | Valor |
|---|---|
| Criterio | PRD §3 Situación D; §6 US-05 (aviso persistente y decisión); D-14 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DEBUG` a `false` y confirma con `Enter`; no guardes.
2. En otra terminal, cambia `DATABASE_URL`:
   ```sh
   sed -i 's#^DATABASE_URL=.*#DATABASE_URL=postgres://ENVY_TEST_SENTINEL_9F2C_EXTERNAL.invalid/envy#' "$BASE/sample.env"
   ```
3. Vuelve a Envy y espera.
4. Comprueba el banner, el estado y que el valor local `false` sigue visible.
5. Pulsa `Resolve…`.
6. Comprueba el diálogo `File Changed on Disk` y sus botones.
7. Pulsa `Review Changes`, lee el resumen y pulsa `Close`.
8. Vuelve a `Resolve…` y pulsa `Cancel`.

**Resultado esperado**

1. Aparece el banner `The file changed on disk and you have unsaved changes` con `Resolve…`.
2. El estado es `Conflict`; no se recarga ni se guarda automáticamente.
3. El valor local `false` y la versión externa se conservan; ninguna se descarta.
4. El diálogo ofrece `Cancel`, `Review Changes`, `Save As…` y `Reload and Discard`.
5. `Review Changes` muestra un resumen sin valores secretos (por ejemplo `1 differing line` y `Changed — DATABASE_URL`).
6. `Cancel` no cambia nada.
7. No existe un botón «Sobrescribir disco» (D-14).

**Evidencia**

- Captura del banner y del estado `Conflict`.
- Captura del diálogo y del resumen.
- `sha256sum` del archivo (sigue con la versión externa).
- Transcripción del resumen sin valores.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-024"></a>
### MT-024 — Reemplazo externo al estilo de Vim (cambio de inodo)

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (no depender solo de `mtime`; conflicto ante reemplazo); D-12 |
| Precondiciones | `$BASE/sample.env`; `vim` instalado |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal, guarda un cambio con Vim:
   ```sh
   vim -Nu NONE -n -es -c '%s/^APP_NAME=.*/APP_NAME=ENVY_TEST_SENTINEL_9F2C_VIM/' -c 'wq' "$BASE/sample.env"
   ```
3. Comprueba el inodo antes y después:
   ```sh
   stat -c '%i %s %y' "$BASE/sample.env"
   ```
4. Vuelve a Envy y espera.
5. Comprueba el banner y el estado.
6. Pulsa `Resolve…` y `Cancel`.

**Resultado esperado**

1. Envy detecta el cambio aunque Vim haya reemplazado el archivo por renombrado.
2. El banner es `The file changed on disk and you have unsaved changes` (o `…without content differences` si los bytes coinciden; aquí no coinciden).
3. El estado es `Conflict`; no se escribe nada.
4. Las ediciones locales siguen en memoria.
5. No se confía solo en la fecha de modificación: el cambio de inodo también provoca la comprobación.

**Evidencia**

- Salida de `stat` antes/después (inodo distinto).
- Captura del banner.
- `diff` entre el archivo y el valor local mostrado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-025"></a>
### MT-025 — Cambio con script, `mtime` restaurado y guardado inmediato

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (verificación por hash, no solo `mtime`; conflicto antes de escribir) |
| Precondiciones | `$BASE/sample.env`; `sample.before` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. Anota el `mtime` original: `stat -c '%y' "$BASE/sample.env"`.
3. En otra terminal, cambia el contenido y restaura el `mtime`:
   ```sh
   printf '# script\nAPP_NAME=ENVY_TEST_SENTINEL_9F2C_SCRIPT\n' >> "$BASE/sample.env"
   touch -r "$BASE/sample.before" "$BASE/sample.env"
   ```
4. Vuelve a Envy y pulsa `Ctrl+S` inmediatamente, antes de que llegue el evento del monitor.
5. Repite el experimento tres veces desde `sample.before`.
6. Repite una vez con un editor gráfico: abre `sample.env` en **GNOME Text Editor** (o `gedit`), cambia `APP_NAME`, guarda con `Ctrl+S` y vuelve a Envy.
7. Comprueba el resultado y los hashes.

**Resultado esperado**

1. El guardado se rechaza con un conflicto, aunque el `mtime` parezca igual.
2. Aparece el banner de conflicto o el toast `The file changed on disk. Review it before saving.`
3. El disco conserva la versión externa; las ediciones locales siguen en memoria.
4. No se produce una sobrescritura silenciosa en ninguna de las tres repeticiones ni con el editor gráfico.
5. El editor gráfico puede guardar en su sitio o mediante renombrado; en ambos casos Envy conserva sus ediciones locales y no escribe sin decisión.

**Evidencia**

- `stat` y `sha256sum` antes/después.
- Captura del banner/toast.
- Registro de las tres repeticiones con resultado.
- Captura del cambio hecho con GNOME Text Editor o gedit.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-026"></a>
### MT-026 — `touch` con cambios locales: banner «sin diferencias de contenido»

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-38 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal: `touch "$BASE/sample.env"`.
3. Vuelve a Envy y espera.
4. Comprueba el banner y el botón.
5. Pulsa `Continue`.
6. Comprueba el estado y guarda con `Ctrl+S`.
7. Comprueba el archivo.

**Resultado esperado**

1. Aparece el banner `The file changed on disk without content differences` con el botón `Continue`.
2. El valor local `false` sigue intacto.
3. `Continue` relee el archivo, comprueba que el hash no cambió y adopta esa versión como nueva base.
4. Desaparece el banner y el siguiente guardado funciona sin conflicto.
5. No se escribe nada hasta que el usuario pulsa `Continue`.

**Evidencia**

- Captura del banner antes de `Continue`.
- Captura del estado `Modified` después.
- `grep -n 'DEBUG' "$BASE/sample.env"` antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-027"></a>
### MT-027 — `touch` con el documento limpio

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-38 (cambio solo de metadatos) |
| Precondiciones | `$BASE/sample.env`; sin ediciones ni historial |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` sin editar nada.
2. En otra terminal: `touch "$BASE/sample.env"`.
3. Vuelve a Envy y espera.
4. Comprueba que no aparece un banner de conflicto y que el estado sigue `Unchanged`.
5. Cierra la ventana.

**Resultado esperado**

1. El cambio solo de metadatos no genera un conflicto visible.
2. La lista y el estado no cambian.
3. No se muestra `Conflict` ni se pierde nada.
4. El archivo no se reescribe.

**Evidencia**

- Captura del estado `Unchanged`.
- `sha256sum` antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-028"></a>
### MT-028 — `chmod` a solo lectura con cambios locales

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (cambio a solo lectura); ENV-004; D-12 |
| Precondiciones | `$BASE/sample.env` con modo `0644` o `0600` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal: `chmod 0400 "$BASE/sample.env"`.
3. Vuelve a Envy y espera.
4. Comprueba el estado y el banner.
5. Intenta `Ctrl+S` y comprueba que no se escribe.
6. Devuelve el permiso: `chmod 0600 "$BASE/sample.env"`.
7. Vuelve a Envy, pulsa `Continue` si sigue el banner, y guarda.
8. Comprueba modo y contenido.

**Resultado esperado**

1. El estado pasa a `Read-only. File permissions prevent editing.`
2. Las ediciones locales siguen en memoria.
3. `Save` está deshabilitado y `Ctrl+S` no modifica el archivo.
4. Si aparece el banner `The file changed on disk without content differences`, `Continue` solo adopta la versión sin contenido distinto.
5. Al recuperar el permiso, el guardado funciona y conserva el modo `0600`.

**Evidencia**

- `stat -c '%a %U %G'` antes/después.
- Captura del estado `Read-only…`.
- `sha256sum` del archivo mientras está en `0400`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-029"></a>
### MT-029 — Archivo eliminado mientras se edita

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (archivo desaparecido: informar y conservar cambios); D-27 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal: `rm "$BASE/sample.env"`.
3. Vuelve a Envy y espera.
4. Comprueba el estado y el banner.
5. Pulsa `Ctrl+S`; comprueba que no se recrea el archivo.
6. Pulsa `Save As…` en el banner, guarda como `$BASE/recovered.env` y comprueba el resultado.
7. Comprueba que `sample.env` sigue ausente.

**Resultado esperado**

1. El estado es `File unavailable. Editing is disabled.` o el banner `The file is no longer available` con `Save As…`.
2. Las ediciones locales siguen visibles en memoria.
3. `Ctrl+S` no recrea el archivo.
4. `Save As…` guarda el contenido en `recovered.env`, la sesión pasa a ese archivo y `sample.env` sigue ausente.

**Evidencia**

- Captura del banner/estado.
- `ls -l "$BASE/sample.env"` (falla) y `ls -l "$BASE/recovered.env"`.
- `cmp` del contenido recuperado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-030"></a>
### MT-030 — Archivo borrado y recreado con otro contenido

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (no sobrescribir sin decisión); D-12 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal, borra y recrea el mismo camino:
   ```sh
   rm "$BASE/sample.env"
   printf 'APP_NAME=ENVY_TEST_SENTINEL_9F2C_RECREATED\n' > "$BASE/sample.env"
   ```
3. Vuelve a Envy y espera.
4. Comprueba el estado/banner.
5. Intenta `Ctrl+S` y comprueba que no se escribe.
6. Compara hashes y contenido.

**Resultado esperado**

1. Envy no muestra `Unchanged` ni adopta el archivo nuevo como si nada.
2. El resultado seguro es `Conflict` o `File unavailable`; en ambos casos se conservan las ediciones locales.
3. `Ctrl+S` no sobrescribe la recreación sin una decisión explícita.
4. El archivo recreado conserva su contenido externo.

**Evidencia**

- Captura del estado/banner.
- `stat -c '%i'` y `sha256sum` antes/después.
- `cat "$BASE/sample.env"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-031"></a>
### MT-031 — El archivo se sustituye por un enlace simbólico

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-41; nota heredada de ENV-T042 |
| Precondiciones | `$BASE/sample.env`; enlace `link.env` ya creado |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma; no guardes.
2. En otra terminal:
   ```sh
   mv "$BASE/sample.env" "$BASE/real.env"
   ln -s real.env "$BASE/sample.env"
   ```
3. Vuelve a Envy y espera.
4. Comprueba el estado y el banner.
5. Intenta `Ctrl+S`; comprueba que no se escribe.
6. Pulsa `Save As…` y guarda en `$BASE/safe-copy.env`.
7. Comprueba que `real.env` y el enlace no se han modificado.

**Resultado esperado**

1. El estado muestra `Read-only. This file is a symbolic link. Choose Save As to save a copy.`
2. Envy no lee ni edita automáticamente el destino del enlace.
3. Las ediciones locales siguen en memoria.
4. `Ctrl+S` no reemplaza el enlace por un archivo regular.
5. `Save As…` guarda una copia segura y deja `real.env` intacto.

**Evidencia**

- `readlink "$BASE/sample.env"`.
- Captura del estado.
- `sha256sum "$BASE/real.env"` antes/después.
- `ls -l "$BASE/sample.env"` (sigue siendo enlace).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-032"></a>
### MT-032 — Resolver un conflicto recargando y descartando

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (Recargar y descartar, con confirmación); D-14 |
| Precondiciones | Conflicto reproducible como en MT-023 |
| Entorno | Nativo |

**Pasos**

1. Reproduce MT-023 hasta tener el banner de conflicto.
2. Pulsa `Resolve…` → `Reload and Discard`.
3. Comprueba el diálogo de confirmación.
4. Pulsa `Cancel`; comprueba que todo sigue igual.
5. Repite y confirma `Reload and Discard`.
6. Comprueba el toast, el contenido y el historial.

**Resultado esperado**

1. Aparece `Reload and Discard?` con el texto `Reloading the file will discard your unsaved changes.`
2. `Cancel` conserva las ediciones locales y el conflicto.
3. Al confirmar, aparece `Reloaded`, se muestra la versión externa y se descartan las ediciones locales.
4. El historial se reinicia con la versión recargada.
5. En ningún momento se ofrece «Sobrescribir disco» (D-14).

**Evidencia**

- Captura del diálogo de confirmación.
- Captura del estado tras recargar.
- `sha256sum` del archivo.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-033"></a>
### MT-033 — Revisar un conflicto sin exponer valores

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (Revisar conflicto con diferencias o resumen); PRD §8 |
| Precondiciones | Conflicto con una clave añadida, una eliminada y una cambiada |
| Entorno | Nativo |

**Pasos**

1. Prepara un conflicto con varias diferencias (por ejemplo, añade una clave, elimina otra y cambia `DEBUG` desde fuera).
2. Abre `Resolve…` → `Review Changes`.
3. Lee el diálogo `Review Changes`.
4. Comprueba que no aparece ningún valor, solo claves y estados.
5. Cierra y repite con un archivo que tenga una línea Raw; comprueba que el resumen usa solo el número de líneas.

**Resultado esperado**

1. El resumen indica el número de líneas distintas.
2. Las claves aparecen como `Added — KEY`, `Removed — KEY` o `Changed — KEY`.
3. No se muestran valores, contraseñas ni el contenido completo de las líneas.
4. Con nodos Raw, el resumen se limita a `N differing lines`.
5. Se muestran como máximo 200 claves y el resto se resume con `and N more keys`.

**Evidencia**

- Captura del diálogo `Review Changes`.
- Búsqueda del centinela en el texto del diálogo (no debe aparecer ningún valor).
- Captura del caso con Raw.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-034"></a>
### MT-034 — Guardar como sobre un archivo existente

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05 (Guardar como); D-27 |
| Precondiciones | `$BASE/sample.env` con cambios; `$BASE/existing.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, cambia `DEBUG` y confirma; no guardes.
2. Pulsa `Ctrl+Shift+S` o menú `Document actions` → `Save As…`.
3. En el selector, escribe `$BASE/existing.env` y acepta.
4. Si el selector de GTK pide reemplazo, acéptalo; después comprueba si Envy pide una segunda confirmación.
5. En el diálogo `Replace Existing File?`, pulsa `Cancel`.
6. Repite y pulsa `Replace`.
7. Comprueba el título de la ventana, el contenido y el original.

**Resultado esperado**

1. `Save As…` abre un selector con título `Save As`.
2. Si el destino existe, Envy muestra `Replace Existing File?` con `The destination already exists. Replacing it will overwrite its contents.`
3. `Cancel` no escribe nada.
4. `Replace` publica los bytes y la sesión pasa a editar `existing.env`.
5. `sample.env` queda intacto y el conflicto de la sesión original se cierra para esa sesión.

**Evidencia**

- Captura de la doble confirmación (si aparece).
- `sha256sum` de ambos archivos antes/después.
- Captura del título `existing.env`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.5 Permisos, solo lectura y enlaces simbólicos al abrir

<a id="mt-035"></a>
### MT-035 — Abrir un archivo de solo lectura

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02/US-05; ENV-004 (no perder estado en memoria); D-12 |
| Precondiciones | `$BASE/readonly.env` con modo `0400` |
| Entorno | Nativo |

**Pasos**

1. Comprueba `stat -c '%a' "$BASE/readonly.env"` (debe ser `400`).
2. Ábrelo con Envy.
3. Comprueba el estado y los controles.
4. Intenta editar una fila, pulsar `Ctrl+N`, `Ctrl+Shift+V` y `Ctrl+S`.
5. Cierra la ventana.

**Resultado esperado**

1. El estado es `Read-only. File permissions prevent editing.`
2. Las filas no son editables; no aparece el botón de aplicar.
3. `Save`, `Ctrl+S`, `Ctrl+N`, el pegado y la papelera están deshabilitados o no hacen nada.
4. Se puede revelar un secreto (la máscara es solo visual).
5. El archivo no cambia.

**Evidencia**

- Captura del estado y de los controles deshabilitados.
- `sha256sum` antes/después.
- `stat -c '%a %s'`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-036"></a>
### MT-036 — Guardar conserva modo, propietario y grupo

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-12 (verificación posterior de permisos) |
| Precondiciones | `$BASE/sample.env`; permisos `0600` y después `0644` |
| Entorno | Nativo |

**Pasos**

1. `chmod 0600 "$BASE/sample.env"` y abre el archivo.
2. Anota `stat -c '%a %U %G %i' "$BASE/sample.env"`.
3. Edita `DEBUG`, confirma y guarda.
4. Compara `stat`: modo, uid, gid e inodo.
5. Repite con `chmod 0644`.
6. Comprueba que no aparecen temporales `.envy-*.tmp` en la carpeta.

**Resultado esperado**

1. El modo `0600` o `0644` se conserva tras guardar.
2. El propietario y el grupo no cambian.
3. El inodo cambia (publicación atómica con un archivo nuevo).
4. No quedan temporales ni respaldos con secretos.
5. Si la verificación posterior falla, aparece un aviso visible y no se declara éxito silencioso.

**Evidencia**

- Salida de `stat` antes/después de cada modo.
- `ls -la "$BASE"` para comprobar temporales.
- Captura del toast de guardado.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-037"></a>
### MT-037 — Guardar en una carpeta sin permiso de escritura

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-05; D-12.3 (sin reemplazo atómico se bloquea y se ofrece Guardar como) |
| Precondiciones | `$BASE/locked/` con un `.env`; usuario sin privilegios de root |
| Entorno | Nativo |

**Pasos**

1. Prepara:
   ```sh
   mkdir -p "$BASE/locked"
   cp "$BASE/sample.env" "$BASE/locked/app.env"
   chmod 0555 "$BASE/locked"
   ```
2. Abre `locked/app.env`, edita `DEBUG` y confirma.
3. Pulsa `Ctrl+S`.
4. Comprueba el mensaje y que el archivo no se truncó.
5. Usa `Save As…` para guardar en `$BASE/recovered-locked.env`.
6. Restaura el permiso: `chmod 0755 "$BASE/locked"`.

**Resultado esperado**

1. El guardado normal se bloquea antes de escribir.
2. Aparece `Envy could not safely replace this file. Choose Save As to save a copy.` (o el mensaje de permiso correspondiente).
3. El archivo original conserva sus bytes completos; no queda a 0 bytes.
4. `Save As…` funciona en una carpeta escribible.
5. No se crea ningún temporal en la carpeta bloqueada.

**Evidencia**

- Captura del toast.
- `sha256sum` y `stat` del original antes/después.
- `ls -la "$BASE/locked"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-038"></a>
### MT-038 — Abrir un enlace simbólico: aviso sin leer el destino

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01/US-05; PRD §8.5; D-41 |
| Precondiciones | `$BASE/link.env` → `sample.env`; `$BASE/dangling.env` → archivo inexistente |
| Entorno | Nativo |

**Pasos**

1. Ejecuta `envy "$BASE/link.env"`.
2. Comprueba el título y la página.
3. Comprueba que no se muestra ningún contenido de `sample.env`.
4. Pulsa `Choose Target…`; en el selector, pulsa `Cancel`.
5. Repite y elige el propio `link.env`.
6. Repite y elige otro enlace (`dangling.env`).
7. Repite y elige el destino real `sample.env`.
8. Comprueba qué pasa con la ventana de aviso tras abrir el destino.

**Resultado esperado**

1. La ventana se titula `Symbolic link` y muestra la página `Symbolic link`.
2. La descripción es `This file is a symbolic link. Envy does not edit links directly. Choose the file it points to.`
3. No se lee ni se muestra el contenido del destino antes de elegir.
4. `Choose Target…` abre el selector en la carpeta del enlace.
5. `Cancel` deja el aviso abierto y no abre nada.
6. Elegir el propio enlace vuelve al aviso de forma segura; elegir otro enlace muestra su aviso y cierra el anterior, así que solo queda una ventana de aviso (QE-20, ENV-T075).
7. Elegir el destino real abre el editor normal y cierra el aviso.
8. `Save`, `Save As…`, deshacer y pegar no están disponibles en el aviso.

**Evidencia**

- Captura del aviso.
- Captura del selector y de cada elección.
- `readlink "$BASE/link.env"` y `sha256sum "$BASE/sample.env"` (sin cambios).
- Captura del editor del destino.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-039"></a>
### MT-039 — Abrir un enlace desde la bienvenida y repetir la apertura

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01; D-41; notas heredadas de ENV-T043 y ENV-T052 |
| Precondiciones | `$BASE/link.env`; ventana de bienvenida |
| Entorno | Nativo |

**Pasos**

1. Abre Envy sin argumentos.
2. Pulsa `Open File…` o `Ctrl+O`, elige `link.env` y ábrelo.
3. Comprueba que la ventana de bienvenida pasa al aviso de enlace.
4. Cierra el aviso y vuelve a abrir Envy; repite.
5. Abre `link.env` desde la terminal mientras el aviso está abierto.
6. Comprueba si se enfoca el aviso existente o se crea otra ventana.

**Resultado esperado**

1. La bienvenida se convierte en el aviso, sin mostrar contenido.
2. El aviso sigue teniendo disponible `Open File…`/`Ctrl+O`.
3. Reabrir el mismo enlace enfoca el aviso existente, no crea una sesión duplicada.
4. Cerrar el aviso y reabrir el mismo camino crea un aviso nuevo.
5. No se lee el destino del enlace en ningún caso.

**Evidencia**

- Captura de la bienvenida convertida en aviso.
- Número de ventanas antes/después de reabrir.
- `ls -l "$BASE/link.env"`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-040"></a>
### MT-040 — Selector de archivo, filtros y Ctrl+O real

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01; nota heredada de ENV-T052 |
| Precondiciones | `$BASE/sample.env`; `$BASE/link.env` |
| Entorno | Nativo |

**Pasos**

1. Abre Envy y pulsa físicamente `Ctrl+O`.
2. Comprueba título `Open File`, filtros `Environment Files` y `All Files`.
3. Con `Environment Files`, comprueba que se ven `.env`, `.env.local` y `app.env`. El filtro es solo una ayuda del selector (`.env*` y `*.env`), así que `.env.example.txt` también puede aparecer aquí; la exclusión real de D-29 se comprueba en el descubrimiento (MT-060).
4. Selecciona `sample.env` y ábrelo.
5. Pulsa `Ctrl+O` y cancela con `Esc`.
6. Pulsa `Ctrl+O` y elige `link.env`; comprueba el aviso.
7. Abre otra vez el mismo archivo y comprueba que se enfoca la ventana existente.

**Resultado esperado**

1. La pulsación real de `Ctrl+O` abre el selector (no solo la acción por código).
2. `Esc` cancela sin abrir nada.
3. Elegir un archivo normal abre el editor; elegir un enlace muestra el aviso.
4. El filtro `Environment Files` es una ayuda, no la regla de descubrimiento: puede mostrar `.env.example.txt`, pero Envy no lo tratará como dotenv al descubrirlo (MT-060).
5. Repetir la apertura del mismo archivo no crea una segunda sesión: enfoca la existente.

**Evidencia**

- Captura de los filtros.
- Captura de la cancelación con `Esc`.
- Número de ventanas antes/después de repetir la apertura.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.6 Teclado, foco y política de Ctrl+Z

<a id="mt-041"></a>
### MT-041 — Ctrl+Z con borrador: primero descarta, después deshace

| Campo | Valor |
|---|---|
| Criterio | D-13 (un único historial; política A para borradores) |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` a `false` y confirma con `Enter`.
2. En la misma fila, escribe un borrador `true` sin pulsar `Enter`.
3. Pulsa `Ctrl+Z` una vez.
4. Comprueba el valor y el estado.
5. Pulsa `Ctrl+Z` otra vez.
6. Pulsa `Ctrl+Shift+Z`.
7. Con un borrador nuevo sin confirmar, pulsa `Ctrl+Shift+Z` y `Ctrl+Y`.
8. Comprueba que el borrador no cambia.

**Resultado esperado**

1. El primer `Ctrl+Z` descarta solo el borrador y devuelve el campo al valor confirmado (`false`); no toca el historial.
2. El segundo `Ctrl+Z` deshace el cambio de valor confirmado y vuelve a `true`.
3. `Ctrl+Shift+Z` rehace el cambio.
4. Con un borrador en foco, rehacer (`Ctrl+Shift+Z` o `Ctrl+Y`) no cambia nada y no sustituye la rama de rehacer.
5. Salir de la fila con un borrador muestra el toast `Edit discarded` cuando la ventana está activa.

**Evidencia**

- Grabación de pantalla o captura de los tres estados.
- Captura del toast `Edit discarded`.
- `grep -n 'DEBUG' "$BASE/sample.env"` (sin cambios hasta guardar).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-042"></a>
### MT-042 — Ctrl+Z, Ctrl+Shift+Z y Ctrl+Y con foco en fila, búsqueda y editor multilínea

| Campo | Valor |
|---|---|
| Criterio | D-13; nota heredada de ENV-T046 |
| Precondiciones | `$BASE/sample.env` con `MULTILINE` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y confirma una edición en una fila.
2. Con el foco en esa fila, prueba `Ctrl+Z`, `Ctrl+Shift+Z` y `Ctrl+Y`.
3. Pulsa `Ctrl+F`, escribe `DEBUG` y prueba `Ctrl+Z`; comprueba si se deshace el texto de búsqueda o el documento.
4. Cierra la búsqueda con `Esc`.
5. Expande `MULTILINE`, escribe un borrador y prueba `Ctrl+Z`, `Ctrl+Shift+Z` y `Ctrl+Y`.
6. Confirma con `Ctrl+Enter` o `Apply` y repite el historial.
7. Abre el diálogo `Add Variable` con `Ctrl+N`, escribe en `Key` y pulsa `Ctrl+Z`.

**Resultado esperado**

1. En la fila, el historial de Envy funciona como en MT-041.
2. En la búsqueda, `Ctrl+Z` **no** deshace el texto de búsqueda (su undo local está desactivado) y actúa sobre el documento.
3. En el editor multilínea, el primer `Ctrl+Z` descarta el borrador y el siguiente deshace el historial; rehacer con borrador no cambia nada.
4. `Ctrl+Enter`/`Apply` confirma el valor completo como una sola operación de historial.
5. Con un diálogo modal abierto, las acciones de historial de la ventana están suspendidas: `Ctrl+Z` no cambia el documento ni el campo del diálogo.
6. No se mezclan dos historiales contradictorios.

**Evidencia**

- Grabación de pantalla de cada foco.
- Captura del diálogo sin cambios tras `Ctrl+Z`.
- Captura del estado del documento antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-043"></a>
### MT-043 — Flujo completo solo con teclado

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01; §7.4; §10 (accesibilidad); ENV-020 |
| Precondiciones | `$BASE/sample.env`; no usar el ratón |
| Entorno | Nativo |

**Pasos**

1. Arranca Envy sin argumentos y pulsa `Ctrl+O`.
2. En el selector, usa `Ctrl+L` (o la combinación de la versión de GTK), escribe `$BASE/sample.env` y pulsa `Enter`.
3. Recorre la lista con `Tab`, `Shift+Tab`, flechas arriba/abajo, `Inicio` y `Fin`.
4. Enfoca una fila, pulsa `Enter`, edita el valor, confirma con `Enter`.
5. Pulsa `Ctrl+S`, comprueba el toast y el estado.
6. Pulsa `Ctrl+F`, escribe una clave, cierra con `Esc`.
7. Pulsa `Ctrl+W` y responde al diálogo de cierre si aparece.
8. Repite el flujo abriendo el archivo con `Ctrl+O` y guardando con `Ctrl+S`; al final usa `Ctrl+Q`.

**Resultado esperado**

1. Todas las acciones esenciales se completan sin ratón.
2. El foco es siempre visible y no queda atrapado en la lista, la búsqueda o un diálogo.
3. `Enter` edita/confirma; `Esc` cierra búsqueda, menú o diálogo.
4. `Ctrl+S` guarda, `Ctrl+W` cierra la ventana y `Ctrl+Q` sale de la aplicación con las comprobaciones de cierre.
5. Ningún control esencial queda fuera de pantalla o inaccesible por teclado.

**Evidencia**

- Grabación de pantalla del flujo completo.
- Captura del foco visible en cada zona.
- Captura del toast `Saved`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-044"></a>
### MT-044 — Matriz de atajos y conflictos con campos de texto

| Campo | Valor |
|---|---|
| Criterio | PRD §7.4; ENV-020; D-13 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y prueba cada atajo de la tabla:

   | Atajo | Acción esperada |
   |---|---|
   | `Ctrl+O` | Abrir archivo |
   | `Ctrl+S` | Guardar |
   | `Ctrl+F` | Buscar variables |
   | `Ctrl+N` | Agregar asignación |
   | `Ctrl+Z` / `Ctrl+Shift+Z` | Deshacer / rehacer |
   | `Ctrl+Y` | Rehacer |
   | `Ctrl+C` | Copiar la selección del campo con foco |
   | `Ctrl+Shift+V` | Pegar variables |
   | `Ctrl+Shift+S` | Guardar como |
   | `Esc` | Cerrar búsqueda, menú o diálogo |

2. Con el foco en un campo de valor, selecciona parte del texto y pulsa `Ctrl+C`; pega en un editor externo.
3. Comprueba que `Ctrl+C` **no** copia el documento completo.
4. Abre el menú `Document actions` y comprueba que `Copy Document` es la acción explícita para el documento.
5. Abre un diálogo y comprueba que los atajos de ventana no se disparan mientras está abierto.

**Resultado esperado**

1. Todos los atajos de la tabla funcionan con el foco en la lista y en un campo, salvo las excepciones de D-13.
2. `Ctrl+C` en un campo copia la selección, no el documento.
3. `Copy Document` solo se ejecuta desde el menú o su acción explícita.
4. `Esc` cierra el diálogo o la búsqueda sin guardar cambios.
5. No hay atajos duplicados ni acciones que se disparen dos veces.

**Evidencia**

- Captura de cada menú/atajo.
- Contenido del portapapeles tras `Ctrl+C`.
- Captura del diálogo bloqueando atajos.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-045"></a>
### MT-045 — Edición multilínea: Enter, Tab, Apply, CRLF y rueda

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-02 (multilínea); nota heredada de ENV-T038 |
| Precondiciones | `$BASE/sample.env` con `MULTILINE`; `paste-multiline-crlf.txt` |
| Entorno | Nativo |

**Pasos**

1. Crea el pegado CRLF:
   ```sh
   printf 'MULTILINE="linea uno\r\nlinea dos"\r\n' > "$BASE/paste-multiline-crlf.txt"
   wl-copy < "$BASE/paste-multiline-crlf.txt"
   ```
2. Abre `sample.env`, localiza `MULTILINE` y expande la fila.
3. Pulsa `Enter` dentro del texto; comprueba que se inserta un salto de línea y no se cierra el editor.
4. Pulsa `Ctrl+Enter` o `Apply`; comprueba que se confirma un solo cambio.
5. Recorre con `Tab` y `Shift+Tab`: texto → `Apply` → fila siguiente; comprueba que el foco es visible.
6. Pega el contenido CRLF con `Ctrl+V` dentro del editor y comprueba que se muestra normalizado a LF.
7. Con un borrador abierto, intenta plegar la fila; comprueba el toast.
8. Desplázate con la rueda dentro de la altura máxima del editor.

**Resultado esperado**

1. `Enter` inserta un salto dentro del valor multilínea.
2. `Ctrl+Enter`/`Apply` confirma el valor completo como una sola operación.
3. El orden de `Tab` es texto → `Apply` → fila siguiente, sin saltos inesperados.
4. CRLF pegado se normaliza a LF en el borrador, conforme a la regla de estilo dominante.
5. Plegar con un borrador muestra `Apply or discard the edit before collapsing the value`.
6. La rueda desplaza el contenido sin mover la ventana ni perder el foco.
7. La fila `ESCAPED_CR`, cuyo valor contiene un CR escapado, se muestra en solo lectura y no se puede introducir desde la interfaz; el archivo no se corrompe.

**Evidencia**

- Captura del editor expandido.
- Captura del toast al plegar.
- `grep -n -A2 'MULTILINE' "$BASE/sample.env"` tras guardar.
- Grabación del recorrido de `Tab`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-046"></a>
### MT-046 — Buscar solo por clave, contador y descarte de borrador

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-01 (ENV-007); PRD §8.2; nota heredada de ENV-T047 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y pulsa `Ctrl+F`.
2. Comprueba el placeholder `Search variables by key` y que el foco está en el campo.
3. Escribe `DATABASE`; comprueba el contador y las filas visibles.
4. Escribe `ENVY_TEST_SENTINEL_9F2C` (un valor) y comprueba que **no** encuentra filas por el valor.
5. Escribe `zzz`; comprueba `No matches`.
6. Pulsa `Esc`; comprueba que la búsqueda se cierra y se limpia.
7. Abre un borrador en una fila y pulsa `Ctrl+F`; comprueba el toast y el foco.
8. Abre un diálogo modal y pulsa `Ctrl+F`; comprueba que no se abre la búsqueda.

**Resultado esperado**

1. La búsqueda filtra solo por nombre de clave, con coincidencia parcial e insensible a mayúsculas.
2. El contador muestra `No matches`, `1 match` o `N matches`.
3. Buscar un valor no revela ni encuentra secretos.
4. `Esc` cierra y limpia la búsqueda.
5. `Ctrl+F` con un borrador mueve el foco a la búsqueda y descarta el borrador con `Edit discarded` (la ventana debe estar activa).
6. Con un diálogo modal abierto, `Ctrl+F` no se dispara.

**Evidencia**

- Captura de cada contador.
- Captura de la búsqueda por valor sin resultados.
- Captura del toast `Edit discarded`.
- Captura del diálogo bloqueando `Ctrl+F`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-047"></a>
### MT-047 — Ctrl+S con un borrador sin confirmar

| Campo | Valor |
|---|---|
| Criterio | D-42 (un borrador cuenta como cambio; Ctrl+S lo confirma y guarda) |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, escribe un valor nuevo en `DEBUG` y **no** pulses `Enter`.
2. Comprueba que el botón `Save` está habilitado.
3. Pulsa `Ctrl+S`.
4. Comprueba el toast, el estado y el valor en disco.
5. Repite con un valor que exija conversión (comilla simple en una fila con comillas simples) y pulsa `Ctrl+S`.
6. Comprueba que no se guarda y qué aviso aparece.
7. Responde al diálogo de conversión con `Cancel`.

**Resultado esperado**

1. Un borrador pendiente habilita `Save`.
2. `Ctrl+S` confirma primero el borrador y después guarda; el toast es `Saved`.
3. El archivo contiene el valor del borrador.
4. Si el borrador no es válido o exige conversión, no se guarda y se avisa (`Finish editing the value before saving.` o el diálogo de conversión).
5. No se muestra `Saved` si queda un borrador fuera del guardado.

**Evidencia**

- Captura del `Save` habilitado con borrador.
- Captura del toast.
- `grep -n 'DEBUG' "$BASE/sample.env"`.
- Captura del aviso de borrador inválido.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-048"></a>
### MT-048 — Estado del botón Guardar y Ctrl+S coherente

| Campo | Valor |
|---|---|
| Criterio | PRD §7.3; ENV-013 |
| Precondiciones | `$BASE/sample.env`; `$BASE/readonly.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` sin editar: comprueba que `Save` está deshabilitado y `Ctrl+S` no hace nada.
2. Edita y confirma: `Save` se habilita y el estado es `Modified`.
3. Guarda: `Save` vuelve a deshabilitarse y el estado es `Unchanged`.
4. Abre `readonly.env`: `Save` está deshabilitado aunque intentes editar.
5. Cierra y repite con un archivo en conflicto: `Save` no debe sobrescribir sin resolver.

**Resultado esperado**

1. `Save` está deshabilitado cuando no hay cambios o el recurso es de solo lectura.
2. `Ctrl+S` tiene el mismo comportamiento que el botón.
3. Tras guardar, el estado y la disponibilidad del botón se actualizan.
4. En conflicto, el guardado no sobrescribe y se ofrece la revisión.
5. El estado siempre se comunica con texto e icono, no solo con color.

**Evidencia**

- Captura de los cuatro estados.
- Captura del botón `Save` en cada caso.
- `sha256sum` de `readonly.env`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.7 Cierre, múltiples ventanas y ciclo de vida

<a id="mt-049"></a>
### MT-049 — Cerrar una ventana con cambios sin guardar

| Campo | Valor |
|---|---|
| Criterio | D-16 (requisito derivado de PRD §10); D-42 |
| Precondiciones | `$BASE/sample.env` |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env`, edita `DEBUG` y confirma; no guardes.
2. Pulsa el botón de cerrar de la ventana.
3. Comprueba el diálogo `Save changes?` y el texto `Unsaved changes will be lost if you discard them.`
4. Pulsa `Cancel`.
5. Repite y pulsa `Discard`; comprueba que la ventana se cierra y el disco no cambia.
6. Repite y pulsa `Save`; comprueba que guarda y cierra.
7. Repite solo con un borrador sin confirmar (sin edición confirmada) y comprueba que también avisa.
8. Abre `readonly.env`, intenta cerrar con un borrador imposible y comprueba que el botón es `Save As…`.

**Resultado esperado**

1. Cerrar con cambios o con un borrador abre el diálogo.
2. `Cancel` mantiene la ventana y los cambios.
3. `Discard` cierra sin escribir y descarta el borrador.
4. `Save` confirma el borrador, guarda y cierra.
5. En solo lectura o conflicto, la opción es `Save As…`; cancelar el selector mantiene la ventana abierta.
6. Ningún cierre descarta cambios sin una acción explícita.

**Evidencia**

- Captura del diálogo.
- Captura de los tres resultados.
- `sha256sum` antes/después de `Discard` y `Save`.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-050"></a>
### MT-050 — Varias ventanas: Ctrl+W y Ctrl+Q

| Campo | Valor |
|---|---|
| Criterio | D-15; D-43 |
| Precondiciones | Dos archivos abiertos en dos ventanas, ambos con cambios |
| Entorno | Nativo |

**Pasos**

1. Abre `sample.env` y `second.env` en ventanas distintas.
2. Edita y confirma un valor en cada una.
3. En la ventana activa, pulsa `Ctrl+W`; comprueba el diálogo y pulsa `Cancel`.
4. Pulsa `Ctrl+W` de nuevo y elige `Discard`; comprueba que solo se cierra la ventana activa.
5. Vuelve a la otra ventana y comprueba que sigue con sus cambios.
6. Vuelve a abrir el archivo cerrado, cambia un valor y confirma, para tener otra vez dos ventanas con cambios. Pulsa `Ctrl+Q`.
7. En el primer diálogo, pulsa `Cancel`; comprueba que la salida se aborta y quedan las dos ventanas.
8. Repite `Ctrl+Q` y elige `Discard` (o `Save`) en cada ventana; comprueba que la aplicación sale solo al terminar.
9. Reabre `sample.env`; comprueba que se crea una ventana nueva.

**Resultado esperado**

1. `Ctrl+W` afecta solo a la ventana activa.
2. `Ctrl+Q` recorre las ventanas con cambios, una por una.
3. `Cancel` en cualquiera de ellas aborta toda la salida; no se cierra ninguna.
4. Tras resolver todas, la aplicación sale.
5. El registro de ventanas se limpia: reabrir un archivo cerrado crea una ventana nueva y no enfoca una ventana destruida.

**Evidencia**

- Captura del diálogo de `Ctrl+W`.
- Captura de los diálogos secuenciales de `Ctrl+Q`.
- Número de ventanas tras cancelar y tras completar.
- Captura de la reapertura.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-051"></a>
### MT-051 — Cerrar durante un guardado

| Campo | Valor |
|---|---|
| Criterio | D-43 (mientras se guarda, cerrar no hace nada y avisa) |
| Precondiciones | Archivo grande (por ejemplo, 8 MiB de líneas) para que el guardado tarde; `$BASE/large.env` |
| Entorno | Nativo |

**Pasos**

1. Crea un archivo grande:
   ```sh
   yes 'BIG_KEY=ENVY_TEST_SENTINEL_9F2C' | head -n 200000 > "$BASE/large.env"
   ```
2. Abre `large.env`, edita un valor y pulsa `Ctrl+S`.
3. Inmediatamente pulsa `Ctrl+W` varias veces.
4. Comprueba el toast y que la ventana no se cierra.
5. Espera a que termine el guardado y comprueba el estado.
6. Cierra con `Ctrl+W` cuando ya no esté guardando.

**Resultado esperado**

1. Durante el guardado, `Ctrl+W` no cierra la ventana.
2. Aparece el toast `Wait for the save to finish` (puede repetirse).
3. No se abandona una escritura a medias ni se destruye la ventana.
4. Al terminar, el archivo queda íntegro y el cierre normal funciona.
5. Si el guardado es tan rápido que no se puede reproducir, se anota `No aplica` y se enlaza la prueba automática de guardado seguro.

**Evidencia**

- Captura del toast.
- `sha256sum` del archivo antes/después.
- Captura del cierre correcto posterior.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.8 Accesibilidad, temas y ventana estrecha

<a id="mt-052"></a>
### MT-052 — Recorrido con Orca por las acciones esenciales

| Campo | Valor |
|---|---|
| Criterio | PRD §10 (accesibilidad); ENV-020; notas heredadas de ENV-T041, ENV-T048/T049 |
| Precondiciones | Orca activo; `$BASE/sample.env`; altavoces o grabación de pantalla |
| Entorno | Nativo, GNOME |

**Pasos**

1. Activa Orca (Ajustes → Accesibilidad → Lectura de pantalla, o `orca`).
2. Abre `sample.env`.
3. Recorre las filas con las flechas y escucha el nombre de la fila, el estado y los botones.
4. Enfoca `DATABASE_PASSWORD`; comprueba que se anuncia `Hidden value`.
5. Pulsa `Show value` y `Hide value`; escucha el cambio de etiqueta.
6. Abre `Ctrl+N`, recorre `Key`/`Value`, provoca el error de clave inválida y escucha el aviso.
7. Abre `Ctrl+Shift+V` y recorre la vista previa; comprueba que los valores no se leen y que el desplegable anuncia `Action for KEY, pasted line N`.
8. Provoca un conflicto y recorre el banner y el diálogo `File Changed on Disk`.
9. Guarda y comprueba si se anuncia el cambio de estado (`Modified` → `Unchanged`).

**Resultado esperado**

1. Todas las acciones esenciales se pueden completar con Orca y teclado.
2. Las filas ocultas anuncian `Hidden value` y no leen el valor real.
3. Los botones de icono tienen nombre accesible (`Copy value`, `Delete variable`, `Show value`, `Hide value`).
4. Los errores de formulario se anuncian como alerta.
5. El banner y los diálogos se leen y se pueden recorrer.
6. Si el cambio de estado no se anuncia, se registra como defecto de ENV-T041 (no como fallo de este guion): el texto sigue estando visible.

**Evidencia**

- Grabación de pantalla con audio o transcripción de lo anunciado.
- Captura de Orca y de la ventana.
- Lista de frases escuchadas y de las que faltan.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-053"></a>
### MT-053 — Inspección del árbol de accesibilidad (AT-SPI) con Accerciser

| Campo | Valor |
|---|---|
| Criterio | PRD §10; D-17; notas heredadas de ENV-T048/T049 |
| Precondiciones | Accerciser instalado; `$BASE/sample.env` con secreto y multilínea |
| Entorno | Nativo |

**Pasos**

1. Abre Accerciser y selecciona la ventana de Envy.
2. Inspecciona una fila de `DATABASE_PASSWORD` oculta: comprueba la descripción `Hidden value` y si el valor real aparece en la interfaz `Text`.
3. Expande `MULTILINE` y comprueba el estado `Expanded`; pliégala y comprueba que el buffer no contiene el valor.
4. Oculta una fila multilínea y comprueba que no expone el valor por el árbol de accesibilidad (AT-SPI).
5. Inspecciona un comentario con `#DATABASE_PASSWORD=…` y una línea Raw; comprueba si el texto se ve en claro (límite conocido).
6. Abre `readonly.env` y comprueba que se puede revelar el secreto (la máscara es visual).

**Resultado esperado**

1. La fila oculta anuncia `Hidden value` y no expone el valor legible.
2. El campo enmascarado puede ofrecer caracteres de máscara por la interfaz `Text`, como cualquier campo de contraseña de GTK; no debe ofrecer el valor real.
3. Una fila multilínea plegada u oculta no expone el valor en el árbol accesible.
4. `Expanded`/`Collapsed` se refleja en el estado accesible.
5. Los secretos en comentarios y Raw se ven en claro: es un límite documentado, no una regresión de la máscara de asignaciones.
6. En solo lectura se puede revelar el valor.

**Evidencia**

- Captura del árbol de Accerciser para cada fila.
- Captura del estado `Expanded`.
- Nota escrita del límite de comentarios/Raw.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-054"></a>
### MT-054 — Modo oscuro y alto contraste

| Campo | Valor |
|---|---|
| Criterio | PRD §10; TD §14.3; ENV-020 |
| Precondiciones | `$BASE/sample.env`; acceso a Ajustes de GNOME |
| Entorno | Nativo, GNOME |

**Pasos**

1. Abre `sample.env` con el tema claro.
2. Cambia Ajustes → Apariencia → `Dark`.
3. Repite la edición de un valor, un conflicto, un error de apertura y el diálogo `Add Variable`.
4. Activa Ajustes → Accesibilidad → Ver → `High Contrast` (o el nombre equivalente de tu versión).
5. Repite los mismos estados y comprueba el foco, el texto y los iconos.
6. Desactiva el alto contraste y vuelve al tema claro.

**Resultado esperado**

1. Todos los textos son legibles con contraste suficiente en claro, oscuro y alto contraste.
2. El foco es visible en filas, campos, botones y diálogos.
3. Los estados (`Unchanged`, `Modified`, `Conflict`, `Read-only`, `File unavailable`) llevan texto e icono, no solo color.
4. El banner de conflicto y los toasts se leen en los tres temas.
5. La máscara de secretos y los botones de revelar siguen siendo distinguibles.
6. No hay texto cortado ni controles invisibles por el cambio de tema.

**Evidencia**

- Capturas de los tres temas en los estados principales.
- Captura del foco visible.
- Nota del contraste observado (si se mide, incluir herramienta y valor).

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-055"></a>
### MT-055 — Ventana estrecha (360 px)

| Campo | Valor |
|---|---|
| Criterio | PRD §7.2; TD §14.3; ENV-020; nota de ENV-T062 |
| Precondiciones | `$BASE/sample.env`; ventana abierta |
| Entorno | Nativo, GNOME |

**Pasos**

1. Redimensiona la ventana a unos 360 px de ancho (arrastrando el borde; en X11 también `wmctrl -r :ACTIVE: -e 0,0,0,360,640`).
2. Comprueba la cabecera: `Save` y el menú `Document actions` siguen accesibles.
3. Recorre las filas y comprueba que no hay texto cortado ni controles fuera de la ventana.
4. Abre `Ctrl+F`, escribe una clave y cierra con `Esc`.
5. Provoca un conflicto y comprueba que el banner se ajusta y su botón es alcanzable.
6. Abre `Add Variable` y `Paste Variables…` y comprueba que se pueden usar con teclado.
7. Vuelve a 720 px o más y comprueba que no queda ningún estado roto.

**Resultado esperado**

1. A 360 px se puede abrir, editar, buscar, guardar y cerrar.
2. No hay contenido recortado ni inaccesible por teclado.
3. Los textos largos se ajustan; los botones de fila siguen visibles o alcanzables.
4. El banner y los diálogos caben y se pueden recorrer.
5. **Pendiente de ENV-T059/ENV-T062:** el panel lateral del Workspace y su navegación colapsable aún no existen; esta parte se marca `No aplica` y se repetirá cuando estén.

**Evidencia**

- Captura a 360 px de la lista, el banner y un diálogo.
- Captura del tamaño de ventana.
- Nota de la parte de Workspace no aplicable.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.9 Workspace (ENV-T056)

> **Estado actual:** la ventana solo ofrece `Add Project…` en la bienvenida. La barra lateral, la selección de archivos, los estados vacíos, el renombrado y la eliminación visibles llegan con ENV-T059 a ENV-T062. Los casos que dependen de esa interfaz se marcan `No aplica` y quedan como comprobación obligatoria al integrar el Workspace.

<a id="mt-056"></a>
### MT-056 — Agregar un proyecto y comprobar el catálogo

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-06 (registrar carpeta; quitar no borra archivos); ENV-T056 |
| Precondiciones | `$BASE/project` con archivos `.env*`; catálogo anotado |
| Entorno | Nativo |

**Pasos**

1. Anota el hash del catálogo:
   ```sh
   CAT="${XDG_CONFIG_HOME:-$HOME/.config}/envy/projects.toml"
   sha256sum "$CAT" 2>/dev/null || echo "sin catalogo"
   ```
2. Abre Envy sin argumentos y pulsa `Add Project…`.
3. Comprueba el título `Add Project` y cancela con `Cancel`; verifica que el catálogo no cambia.
4. Repite y elige `$BASE/project`.
5. Comprueba el toast `Project added`.
6. Inspecciona el catálogo y comprueba que contiene la ruta/URI y el nombre, pero **ningún** valor de variable.
7. Repite `Add Project…` con la misma carpeta; comprueba `This folder is already registered.`
8. Elige `/` (raíz del sistema); comprueba `Choose a valid local folder.`

**Resultado esperado**

1. Cancelar no registra nada.
2. Elegir una carpeta válida crea una entrada de proyecto y muestra `Project added`.
3. El catálogo usa `schema_version=1` y guarda solo identificadores, rutas/URI, nombres y etiquetas; no guarda valores.
4. Una carpeta repetida no crea un duplicado y avisa.
5. `file:///` o la raíz no son carpetas de proyecto válidas.
6. Quitar un proyecto, cuando la interfaz exista, solo elimina la referencia y nunca la carpeta ni sus archivos (se verificará en MT-058).

**Evidencia**

- Captura de `Add Project` y del toast.
- `sha256sum` del catálogo antes/después.
- `grep -n 'ENVY_TEST_SENTINEL' "$CAT"` (debe estar vacío).
- `ls -la "$BASE/project"` antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-057"></a>
### MT-057 — Aviso al agregar `$HOME` o la raíz de un montaje

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-06; D-19.9 (aviso de carpeta amplia) |
| Precondiciones | `$HOME`; una memoria USB montada o un punto de montaje local |
| Entorno | Nativo (la variante Flatpak es MT-062) |

**Pasos**

1. Abre Envy sin argumentos y pulsa `Add Project…`.
2. Elige `$HOME`.
3. Comprueba el diálogo `Add this folder?` y el texto `This folder is your home folder or the root of a mounted filesystem.`
4. Pulsa `Cancel`; comprueba que no se registra.
5. Repite y elige la raíz de un montaje (por ejemplo, `/run/media/$USER/NOMBRE`).
6. Comprueba el mismo aviso; cancela.
7. Elige una carpeta normal dentro de `$HOME`; comprueba que **no** aparece el aviso.

**Resultado esperado**

1. `$HOME` y la raíz de un montaje muestran una confirmación explícita antes de registrarse.
2. Cancelar no registra la carpeta.
3. Confirmar la registra solo tras la acción del usuario.
4. Una carpeta normal no muestra el aviso.
5. El aviso no revela valores ni contenido, solo la condición de carpeta amplia.

**Evidencia**

- Captura del aviso para `$HOME`.
- Captura del aviso para el montaje.
- Captura de una carpeta normal sin aviso.
- `grep` del catálogo para comprobar que Cancel no añadió nada.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-058"></a>
### MT-058 — Servicios, renombrar y quitar un proyecto

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-06 (servicio opcional y explícito; quitar no borra archivos); ENV-T056 |
| Precondiciones | Proyecto `project` registrado; `project/sub` |
| Entorno | Nativo, **bloqueado por ENV-T059** |

**Pasos**

1. Abre la barra lateral del Workspace (cuando exista).
2. Comprueba que el proyecto aparece con su nombre y sus archivos descubiertos.
3. Usa la acción de agregar servicio y elige `project/sub`; comprueba que el nombre deriva de la carpeta y se puede renombrar.
4. Renombra el proyecto y el servicio; comprueba que el catálogo conserva la ruta y solo cambia el nombre visual.
5. Quita el servicio; comprueba que solo desaparece la referencia.
6. Quita el proyecto; comprueba el diálogo `Remove Project?` y el texto `The folder and its files stay on disk.`
7. Confirma y comprueba con `ls -la` que `project/` y sus archivos siguen intactos.

**Resultado esperado**

1. El servicio se agrega solo si el usuario lo elige; no se descubre automáticamente.
2. El nombre visual del servicio se puede renombrar sin mover la carpeta.
3. Renombrar no cambia la ruta ni el contenido.
4. Quitar un proyecto elimina únicamente la referencia local.
5. La carpeta y sus archivos permanecen en disco.
6. Si la barra lateral no está disponible, el caso se marca `No aplica` y se repite en la integración de ENV-T059.

**Evidencia**

- Captura de la barra lateral y del diálogo `Remove Project?`.
- `sha256sum` y `ls -la` de `project/` antes/después.
- `grep` del catálogo antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-059"></a>
### MT-059 — Proyecto vacío, restauración y reinicio

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-06 (estado vacío; proyectos restaurados tras reiniciar) |
| Precondiciones | Proyecto sin `.env`; proyecto con `.env`; reinicio de la aplicación |
| Entorno | Nativo, **bloqueado por ENV-T059/ENV-T061** |

**Pasos**

1. Registra un proyecto sin archivos `.env`.
2. Comprueba que el Workspace muestra un estado vacío útil (qué carpetas se revisaron y cómo agregar un servicio o abrir un archivo).
3. Registra un proyecto con `.env` y cierra Envy.
4. Vuelve a abrir Envy sin argumentos.
5. Comprueba que el proyecto y los archivos siguen ahí, sin volver a elegir la carpeta.
6. Repite con el catálogo en solo lectura o corrupto y comprueba que se informa sin sobrescribirlo.

**Resultado esperado**

1. Un proyecto sin dotenv no se muestra como error; explica dónde se buscó.
2. Los proyectos y archivos registrados se restauran tras reiniciar, si los permisos lo permiten.
3. Un catálogo corrupto o de versión futura no se sobrescribe y se informa.
4. En Flatpak, la restauración depende de la referencia del portal (MT-061).
5. Si la barra lateral no está disponible, se marca `No aplica` y se repite al integrar el Workspace.

**Evidencia**

- Captura del estado vacío.
- Captura tras reiniciar.
- Copia del catálogo y mensaje de error si está corrupto.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-060"></a>
### MT-060 — Patrones de descubrimiento y no recursión

| Campo | Valor |
|---|---|
| Criterio | PRD §6 US-06 (solo `.env`, `.env.*`, `*.env`; sin recorrer subcarpetas); D-29 |
| Precondiciones | `$BASE/project` con `.env`, `.env.local`, `.env.example`, `.env.example.txt`, `.envrc`, `app.env`, `sub/.env` |
| Entorno | Nativo, **bloqueado por ENV-T059** |

**Pasos**

1. Registra `project` como proyecto.
2. Abre su lista de archivos en el Workspace.
3. Comprueba qué aparece:
   - Debe aparecer `.env`.
   - Debe aparecer `.env.local`.
   - Debe aparecer `.env.example` (`.env.*`).
   - Debe aparecer `app.env` (`*.env`).
   - **No** debe aparecer `.env.example.txt` (exclusión de D-29).
   - **No** debe aparecer `.envrc`.
   - **No** debe aparecer `sub/.env` (no se recorre la subcarpeta).
4. Comprueba que `.env` aparece primero y que el orden del resto es natural.
5. Comprueba que no se abre ni se lee el contenido de ningún archivo durante el listado.

**Resultado esperado**

1. Solo se listan los hijos inmediatos de la carpeta registrada y de sus servicios registrados.
2. Los patrones admitidos son exactamente `.env`, `.env.*` y `*.env`, con las exclusiones de D-29.
3. `.env.example.txt` y `.envrc` no se confunden con dotenv.
4. No se atraviesan dependencias, repositorios anidados ni subcarpetas no registradas.
5. Un enlace simbólico aparece con aviso y sin edición automática.
6. Si la barra lateral no está disponible, se marca `No aplica`; la lógica de descubrimiento ya está cubierta por pruebas automáticas.

**Evidencia**

- Captura de la lista del proyecto.
- `find "$BASE/project" -maxdepth 2 -name '*env*'` para comparar.
- Nota de los archivos excluidos.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

### 2.10 Flatpak (ENV-T082)

> Estos casos se ejecutan con el Flatpak construido desde `packaging/flatpak/` (sin `--filesystem`, solo portal, sondeo en lugar del monitor). No se dan por aprobados con una build nativa, salvo los pasos de MT-069 marcados como «nativo». El orden de ejecución y la hoja de resultados de ENV-T082 están en [§4.1](#41-ejecución-de-env-t082-flatpak).
>
> **Datos de prueba:** `scripts/flatpak-manual-setup.sh setup` crea `~/EnvyFlatpakTest` con datos falsos (`demo/` con `.env` 0600, `.env.example`, `.env.production` 0400, `real.env` 0640, `link.env` → `real.env`, `notes.txt` y `api/.env`; `loose/`, `cli/` y `saveas/`). Está en una carpeta visible porque el selector del portal oculta las carpetas que empiezan por punto. `scripts/flatpak-manual-setup.sh snapshot` imprime modo, propietario, inodo y hash de cada archivo: guárdalo antes y después de cada caso. En los casos MT-061 a MT-065, `~/proyectos/demo` equivale a `~/EnvyFlatpakTest/demo`.

<a id="mt-061"></a>
### MT-061 — Flatpak: elegir carpeta por el portal y conservar el acceso

| Campo | Valor |
|---|---|
| Criterio | D-19.1/2/5 (solo portales; referencia persistente; acceso a hermanos) |
| Precondiciones | Bundle Flatpak de ENV-T082; `~/proyectos/demo` con `.env`; sandbox sin `--filesystem` |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Ejecuta `flatpak run io.github.oscar503sv.Envy`.
2. Pulsa `Add Project…` y elige `~/proyectos/demo` en el selector del portal.
3. Comprueba el toast y que el proyecto aparece.
4. Cierra Envy y vuelve a abrirlo.
5. Comprueba que el proyecto y sus archivos siguen accesibles sin volver a elegir la carpeta.
6. Intenta abrir un archivo suelto fuera de la carpeta elegida y comprueba que sus hermanos no son accesibles.
7. Si el xattr `document-portal.host-path` está disponible, comprueba que la ruta mostrada es la del host y no `/run/user/…/doc/…`.

**Resultado esperado**

1. La carpeta se elige mediante el portal, sin `--filesystem=home`.
2. La referencia persistente es la ruta del document portal; el acceso sobrevive al reinicio de Envy y de los portales.
3. Se muestra la ruta del host si el xattr existe; si falta, se muestra el nombre base.
4. Abrir un archivo suelto no concede acceso a sus hermanos; para comparar con `.env.example` o descubrir hermanos se ofrece elegir la carpeta.
5. No se promete acceso recursivo fuera de la carpeta elegida.

**Evidencia**

- Captura del selector del portal y del proyecto restaurado.
- `flatpak run --command=sh …` para inspeccionar el sandbox (sin `--filesystem`).
- Captura de la ruta mostrada.
- `getfattr -n document-portal.host-path` si está disponible.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-062"></a>
### MT-062 — Flatpak: aviso de `$HOME` y de raíz de montaje (D-19.9)

| Campo | Valor |
|---|---|
| Criterio | D-19.9 (avisar antes de guardar como Workspace una carpeta `$HOME` o raíz de montaje) |
| Precondiciones | Bundle Flatpak; `$HOME`; memoria USB o punto de montaje visible por el portal |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Abre Envy Flatpak y pulsa `Add Project…`.
2. Elige `$HOME` en el selector del portal.
3. Comprueba si aparece el aviso de carpeta amplia antes de registrar.
4. Cancela y comprueba que no se registra.
5. Repite con la raíz de una memoria USB.
6. Comprueba que la detección usa la ruta del host del xattr `document-portal.host-path`, no la ruta `/run/user/…/doc/…`.

**Resultado esperado**

1. `$HOME` y la raíz de un montaje muestran una confirmación explícita, igual que en nativo.
2. La comparación se hace contra la carpeta personal del usuario y la raíz del montaje usando la ruta del host del atributo extendido.
3. Si el xattr falta, Envy avisa siempre o documenta la limitación; no registra en silencio.
4. Cancelar no registra nada.
5. **Hallazgo conocido:** la implementación de ENV-T056 no puede detectar esta condición con la ruta del portal; si no avisa, se registra como defecto para ENV-T082 y el caso queda `Falla`, no `No aplica`.

**Evidencia**

- Captura del intento con `$HOME` y con el montaje.
- Salida de `getfattr` (o nota de que falta).
- Captura del catálogo.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-063"></a>
### MT-063 — Flatpak: sondeo en lugar del monitor

| Campo | Valor |
|---|---|
| Criterio | D-19.4/6 (sin eventos del host; sondeo al foco y por temporizador; nunca actualiza la base) |
| Precondiciones | Bundle Flatpak; `.env` en carpeta compartida; edición desde el host |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Abre un `.env` en Envy Flatpak.
2. Desde el host, cambia una línea con un editor o un script.
3. Sin cambiar el foco, espera el temporizador de sondeo (varios segundos) y observa.
4. Cambia el foco a otra ventana y vuelve a Envy; observa.
5. Comprueba que aparece el banner `The file changed on disk` (no una recarga silenciosa).
6. Pulsa `Reload`; comprueba el toast y el contenido.
7. Repite con cambios locales sin guardar y comprueba que no se recarga solo.
8. Repite un guardado propio y comprueba que el sondeo no genera un falso conflicto.

**Resultado esperado**

1. Sin eventos del monitor de archivos de GIO (`GFileMonitor`), el sondeo por temporizador y al recuperar el foco detecta el cambio.
2. El sondeo solo marca «cambiado externamente»; no actualiza la línea base ni recarga con cambios locales.
3. Con el documento limpio y sin historial, el sondeo pide confirmación (banner), no recarga automáticamente como el monitor nativo.
4. Con cambios locales, se muestra el conflicto y se conservan ambos lados.
5. El sondeo se pausa durante un guardado propio y no produce un conflicto falso.
6. No se pierde ningún cambio.

**Evidencia**

- Captura del banner tras el temporizador y tras el cambio de foco.
- `sha256sum` del archivo del host.
- Captura del guardado propio sin falso conflicto.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-064"></a>
### MT-064 — Flatpak: acceso retirado y carpeta recreada

| Campo | Valor |
|---|---|
| Criterio | D-19.3/9 (estado «acceso retirado» y mensajes distintos; volver a elegir la carpeta) |
| Precondiciones | Bundle Flatpak; proyecto registrado por portal; carpeta borrada/recreada o permiso retirado |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Registra `~/proyectos/demo` por el portal y ciérralo.
2. Desde el host, borra la carpeta y vuelve a crearla con el mismo nombre y contenido distinto.
3. Abre Envy Flatpak.
4. Comprueba el estado del proyecto y el mensaje.
5. Pulsa la acción para volver a elegir la carpeta y selecciona la nueva.
6. Repite retirando el permiso del portal (o la carpeta) sin recrearla.
7. Comprueba que el mensaje es distinto del caso «carpeta recreada» y que ambos ofrecen la misma acción de recuperación.

**Resultado esperado**

1. La referencia del portal falla con `NotFound` y el proyecto muestra un estado recuperable, no una lista vacía silenciosa.
2. «La carpeta cambió o se recreó» y «acceso retirado» tienen mensajes distintos, ambos con una acción para volver a elegir la carpeta.
3. La acción abre el selector del portal y permite registrar la carpeta nueva.
4. No se borra ni se modifica nada de la carpeta del host.
5. «Olvidar carpeta» no promete revocar el acceso del sandbox.
6. Si la interfaz aún no existe, se marca `No aplica` y se repite en ENV-T082; no se considera aprobado.

**Evidencia**

- Captura de cada estado y mensaje.
- Captura de la acción de recuperación.
- `ls -la` de la carpeta del host antes/después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-065"></a>
### MT-065 — Flatpak: enlaces simbólicos y metadatos del portal

| Campo | Valor |
|---|---|
| Criterio | D-19.7; nota heredada de ENV-T057 (FUSE y `st_mode`); D-41 |
| Precondiciones | Bundle Flatpak; carpeta compartida con un `.env` y un enlace `link.env` a otro `.env` |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Crea en el host `demo/.env`, `demo/real.env` y `demo/link.env` → `real.env`.
2. Registra `demo` en Envy Flatpak.
3. Comprueba cómo se lista `link.env` (aviso de enlace, sin edición automática).
4. Ábrelo; comprueba si el portal entrega el enlace o el destino y si aparece el aviso de D-41.
5. Comprueba los permisos (`st_mode`) y el propietario que ve el sandbox.
6. Edita `real.env` desde Envy y guarda; comprueba que el enlace sigue apuntando al destino y que los permisos del host se conservan.
7. Comprueba que la etiqueta SELinux no se puede verificar dentro del sandbox y que el guardado no la empeora (limitación documentada).

**Resultado esperado**

1. Un enlace se muestra con aviso y no se edita automáticamente.
2. Si el portal entrega el destino ya resuelto, se trata como una elección explícita del usuario, conforme a D-41.
3. Los permisos visibles no se modifican de forma más permisiva.
4. Guardar no convierte el enlace en un archivo regular.
5. El gid no mapeado (65534) se trata como no conservable y bloquea el guardado normal, ofreciendo Guardar como.
6. La etiqueta SELinux y el padre de un archivo suelto no son verificables en el portal; se documenta como limitación de D-19.7.

**Evidencia**

- Captura del listado y del aviso.
- `ls -la` y `stat` del host antes/después.
- Captura del resultado de guardar.
- Nota de la limitación SELinux.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-066"></a>
### MT-066 — Flatpak: flujo completo de TD §12

| Campo | Valor |
|---|---|
| Criterio | TD §12 (pruebas obligatorias); TD §14.2 (0600 y URI del portal); PRD §9 |
| Precondiciones | Flatpak instalado desde `main`; `scripts/flatpak-manual-setup.sh setup` ejecutado; ningún proyecto registrado con esa carpeta |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Guarda el estado inicial: `scripts/flatpak-manual-setup.sh snapshot > ~/EnvyFlatpakTest-antes.txt`.
2. Ejecuta `flatpak run io.github.oscar503sv.Envy 2>&1 | tee ~/EnvyFlatpakTest-log.txt` y deja la terminal abierta durante toda la sesión (la usa MT-070).
3. Pulsa `Add Project…` y elige `~/EnvyFlatpakTest/demo` en el selector del portal.
4. Comprueba el toast `Project added` y la lista de archivos: `.env`, `.env.example`, `.env.production`, `link.env` y `real.env`; `notes.txt` no debe aparecer.
5. Abre `.env`, cambia el valor de `APP_NAME` a `ENVY_TEST_SENTINEL_9F2C_EDIT1` y pulsa `Ctrl+S`.
6. En otra terminal: `stat -c '%a %U:%G %i' ~/EnvyFlatpakTest/demo/.env` y `grep APP_NAME ~/EnvyFlatpakTest/demo/.env`.
7. Cierra Envy con `Ctrl+Q`. Vuelve a lanzarlo con el mismo comando del paso 2 (añade `-a` a `tee`).
8. Comprueba que el proyecto sigue en la barra lateral y que sus archivos se listan sin volver a elegir la carpeta.
9. Abre `.env` y cambia `APP_NAME` a `ENVY_TEST_SENTINEL_9F2C_EDIT2`, **sin guardar**.
10. Desde la otra terminal: `sed -i 's/^API_TOKEN=.*/API_TOKEN=ENVY_TEST_SENTINEL_9F2C_EXTERNAL/' ~/EnvyFlatpakTest/demo/.env`.
11. Espera unos 5 segundos sin tocar Envy; si no aparece nada, cambia el foco a otra ventana y vuelve.
12. Pulsa `Review Changes` en el banner y comprueba que la revisión muestra las claves afectadas sin valores.
13. Cierra la revisión sin resolver y pulsa `Ctrl+S`.
14. Resuelve con `Reload and Discard` y confirma. Comprueba el contenido.
15. Repite el paso 6 y guarda el estado final: `scripts/flatpak-manual-setup.sh snapshot > ~/EnvyFlatpakTest-despues-mt066.txt`.

**Resultado esperado**

1. El selector es el del portal; no hace falta `--filesystem`.
2. La enumeración muestra solo archivos dotenv de la raíz del proyecto; `link.env` aparece marcado como enlace.
3. Tras el paso 5, el archivo del host contiene `EDIT1`, conserva el modo `600` y el propietario. El inodo puede cambiar (guardado atómico), el modo no.
4. Tras reiniciar, el proyecto se restaura sin pedir de nuevo la carpeta.
5. El cambio externo se detecta por sondeo (≈3 s o al recuperar el foco) y aparece el banner `The file changed on disk and you have unsaved changes`; el borrador `EDIT2` sigue en la fila.
6. `Ctrl+S` en conflicto no escribe: el archivo del host conserva `EXTERNAL` y no contiene `EDIT2`.
7. `Reload and Discard` muestra `EXTERNAL` y descarta `EDIT2` solo tras confirmar.
8. En ningún momento el archivo queda vacío, truncado o con un modo más permisivo.

**Evidencia**

- `~/EnvyFlatpakTest-antes.txt` y `~/EnvyFlatpakTest-despues-mt066.txt`.
- Salida del paso 6 tras el primer guardado y al final.
- Captura de la lista del proyecto, del banner de conflicto y de la revisión.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-067"></a>
### MT-067 — Flatpak: solo lectura por el portal

| Campo | Valor |
|---|---|
| Criterio | TD §14.2 (archivo sin permisos de escritura); PRD §6 US-05.5 |
| Precondiciones | Proyecto `demo` registrado (MT-066); `.env.production` con modo `400` |
| Entorno | Flatpak, GNOME |

**Pasos**

1. En el proyecto `demo`, abre `.env.production`.
2. Comprueba el estado y si los campos se pueden editar.
3. Si se puede editar algo, cambia un valor y pulsa `Ctrl+S`.
4. Pulsa `Ctrl+Shift+S` (Guardar como) y guarda una copia como `~/EnvyFlatpakTest/demo/.env.production.copy`.
5. Comprueba con `stat -c '%a' ~/EnvyFlatpakTest/demo/.env.production*` y `sha256sum ~/EnvyFlatpakTest/demo/.env.production`.

**Resultado esperado**

1. El archivo se muestra como `Read-only. File permissions prevent editing.` (o el banner `This file is read-only`), igual que en nativo.
2. Guardar no modifica el archivo ni su modo `400`; si el guardado se intenta, el mensaje ofrece Guardar como.
3. Guardar como crea la copia con permisos no más permisivos que el original (`600` o `400`) y el original no cambia.
4. Si el portal no informa del bit de escritura y Envy permite editar, se registra como defecto con la salida de `stat`.

**Evidencia**

- Captura del estado de solo lectura.
- Salida del paso 5 antes y después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-068"></a>
### MT-068 — Flatpak: Guardar como y alias del portal

| Campo | Valor |
|---|---|
| Criterio | Heredados de ENV-T030 (Guardar como → New sobre el FUSE del portal, `RENAME_NOREPLACE`/`linkat`) y de ENV-T040 (alias del original devuelto por el portal) |
| Precondiciones | `~/EnvyFlatpakTest/saveas/source.env` (modo `600`) |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Abre `source.env` como archivo suelto: `flatpak run --file-forwarding io.github.oscar503sv.Envy @@ ~/EnvyFlatpakTest/saveas/source.env @@`.
2. Cambia `SOURCE` a `ENVY_TEST_SENTINEL_9F2C_NEW` y pulsa `Ctrl+Shift+S`. Guarda como `~/EnvyFlatpakTest/saveas/new.env` (archivo que no existe).
3. Comprueba `stat -c '%a' ~/EnvyFlatpakTest/saveas/new.env` y su contenido.
4. Repite Guardar como eligiendo `~/EnvyFlatpakTest/saveas/source.env`, el **mismo** archivo abierto, y acepta `Replace` en el diálogo del portal.
5. Comprueba qué hace Envy: si rechaza el reemplazo, si guarda sobre el original o si muestra un error; y el contenido y modo de `source.env`.
6. Guardar como dentro de la carpeta del proyecto `demo` (registrada en MT-066): abre `demo/.env` desde el Workspace y guárdalo como `demo/.env.saveas`.
7. Busca restos de archivos temporales: `ls -la ~/EnvyFlatpakTest/saveas ~/EnvyFlatpakTest/demo`.

**Resultado esperado**

1. Guardar como → archivo nuevo funciona tanto suelto como dentro de una carpeta compartida. Si falla siempre con un error de permisos no conservables, se anota el mensaje exacto: es la limitación prevista en D-19 (las ACL no se pueden leer en el FUSE del portal) y se decide una exención acotada al portal.
2. El archivo nuevo tiene modo `600` (o más restrictivo).
3. Elegir el mismo archivo no lo trunca ni lo deja vacío. Lo correcto es rechazar el reemplazo («Choose a different file for Save As.») o guardar sobre el original con las mismas garantías que `Ctrl+S`. Si se guarda sin detectar el alias, se anota como hallazgo para ENV-T086.
4. No quedan archivos temporales visibles tras guardar.

**Evidencia**

- Salidas de `stat`, `sha256sum` y `ls -la` de los pasos 3, 5 y 7.
- Captura de cualquier error o diálogo.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-069"></a>
### MT-069 — Abrir desde Archivos y desde la línea de órdenes

| Campo | Valor |
|---|---|
| Criterio | ENV-T081, D-53 (fallos agrupados), D-54 (`--version`); asociación MIME `application/x-dotenv` |
| Precondiciones | `~/EnvyFlatpakTest/cli/good.env` y `cli/notes.txt`; Flatpak instalado; build nativa en `target/debug/envy` para los pasos «nativo» |
| Entorno | Flatpak y nativo, GNOME |

**Pasos**

1. En Archivos (Nautilus), ve a `~/EnvyFlatpakTest/cli` y haz doble clic en `good.env`.
2. Clic derecho en `notes.txt` → `Abrir con…`: comprueba la aplicación predeterminada y si Envy aparece en la lista.
3. Muestra los archivos ocultos (`Ctrl+H`) en `~/EnvyFlatpakTest/demo` y haz doble clic en `.env`.
4. Flatpak: `cd ~/EnvyFlatpakTest/cli && flatpak run --file-forwarding io.github.oscar503sv.Envy @@ falta1.env falta2.env @@`.
5. Flatpak: `flatpak run --file-forwarding io.github.oscar503sv.Envy @@ good.env falta.env @@`.
6. Nativo: `target/debug/envy falta1.env falta2.env` y `target/debug/envy good.env falta.env`, desde `~/EnvyFlatpakTest/cli` (usa la ruta absoluta del binario).
7. `flatpak run io.github.oscar503sv.Envy --version` y `target/debug/envy --version`.

**Resultado esperado**

1. El doble clic abre `good.env` y `.env` en Envy (Flatpak, porque es el predeterminado de `application/x-dotenv`).
2. `notes.txt` sigue abriéndose con el editor de texto; Envy no es su predeterminado.
3. Con dos archivos inexistentes aparece **un solo** diálogo `Could Not Open 2 Files` con cada motivo una vez y sin nombres ni rutas.
4. Con uno bueno y uno inexistente se abre `good.env` y el diálogo `Could Not Open File` aparece sobre su ventana.
5. Si `--file-forwarding` no puede reenviar un archivo inexistente, se anota cómo se comporta (error de `flatpak` o argumento sin reenviar): es una limitación del portal, no de Envy, y se documenta en el README.
6. `--version` imprime `Envy 0.1.0` y sale sin abrir ventana.

**Evidencia**

- Captura del diálogo de cada paso 4 a 6.
- Captura de `Abrir con…` sobre `notes.txt`.
- Salida del paso 7.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-070"></a>
### MT-070 — Flatpak: privacidad de la salida de diagnóstico

| Campo | Valor |
|---|---|
| Criterio | PRD §8.2 (sin claves, valores ni rutas en logs); heredado de ENV-T070 (URI con esquema distinto de `file`) |
| Precondiciones | `~/EnvyFlatpakTest-log.txt` de la sesión de MT-066 a MT-068 |
| Entorno | Flatpak, GNOME |

**Pasos**

1. Ejecuta `flatpak run io.github.oscar503sv.Envy sftp://sentinel.invalid/ENVY_TEST_SENTINEL_9F2C.env 2>&1 | tee -a ~/EnvyFlatpakTest-log.txt` y cierra el diálogo y Envy.
2. Ejecuta `grep -c -e ENVY_TEST_SENTINEL -e EnvyFlatpakTest -e sentinel.invalid -e /run/user ~/EnvyFlatpakTest-log.txt`.
3. Si el número no es 0, revisa las líneas con `grep -n` y anota solo el origen del mensaje (biblioteca y tipo), no el texto completo.
4. Lee el catálogo del sandbox: `grep -c ENVY_TEST_SENTINEL ~/.var/app/io.github.oscar503sv.Envy/config/envy/*.toml`.

**Resultado esperado**

1. La URI `sftp://` se rechaza con un mensaje legible y sin mostrar la URI.
2. El log no contiene el centinela, nombres de la carpeta de prueba ni rutas del portal; avisos genéricos de GTK o del portal sin datos del usuario son aceptables.
3. El catálogo guarda rutas y nombres de proyecto, pero ningún valor (0 coincidencias del centinela).

**Evidencia**

- Salida de los pasos 2 y 4.
- Si hay coincidencias, el origen de cada mensaje.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

<a id="mt-071"></a>
### MT-071 — Borradores fuera de pantalla y deshacer con borradores abiertos

| Campo | Valor |
|---|---|
| Criterio | D-42 (un borrador cuenta como cambio); QE-11 y QE-12 (ENV-T075). La prueba GTK `drafts_test.rs` cubre las filas recicladas sin foco, que el teclado no puede provocar |
| Precondiciones | `$BASE/largo.env` con 600 variables (ver paso 1) |
| Entorno | Nativo |

**Pasos**

1. Crea el archivo:
   ```sh
   python3 -c "print('\\n'.join(f'ROW_{i}=valor' for i in range(600)))" > "$BASE/largo.env"
   ```
2. Abre `largo.env`. En `ROW_0` escribe `borrador` sin pulsar `Enter`.
3. Desplázate con la rueda hasta el final de la lista y vuelve arriba.
4. Desplázate otra vez hasta el final y pulsa `Ctrl+W`.
5. En el diálogo, pulsa `Cancel`. Vuelve arriba.
6. Elimina `ROW_5` con su botón de borrar. Antes de que desaparezca el toast, escribe `borrador` en `ROW_0` sin pulsar `Enter` y pulsa `Undo` en el toast.
7. Confirma con `Enter` un cambio en `ROW_1` (`nuevo`). Escribe `otro` en `ROW_1` sin confirmar y pulsa `Ctrl+Z` dos veces.

**Resultado esperado**

1. Tras desplazarte, `ROW_0` conserva el borrador `borrador`.
2. `Ctrl+W` con la fila fuera de pantalla pide `Save changes?`, porque el borrador cuenta como cambio.
3. `Undo` del toast recupera `ROW_5`. El borrador de `ROW_0` sigue en su campo o, si el clic le quitó el foco, se descarta con el toast `Edit discarded`; nunca desaparece sin aviso.
4. El primer `Ctrl+Z` descarta el borrador `otro` (MT-041) y el segundo deshace `nuevo`.
5. El archivo en disco no cambia hasta guardar.

**Evidencia**

- Capturas del borrador tras desplazarse, del diálogo de cierre y del toast `Edit discarded`.
- `sha256sum "$BASE/largo.env"` antes y después.

**Resultado de la ejecución**

| Pasa | Falla | No aplica | Notas |
|---|---|---|---|
| ☐ | ☐ | ☐ | |

---

## 3. Trazabilidad con PRD §6

Cada criterio de aceptación de UI de US-01 a US-06 tiene al menos un caso. US-07 se marca fuera del alcance de esta versión del guion porque sus etiquetas, comparación y duplicados aún no tienen interfaz (ENV-T064 a ENV-T066).

| Criterio | Resumen | Caso(s) | Estado |
|---|---|---|---|
| US-01.1 | `envy .env` relativo y ruta absoluta | MT-001, MT-002, MT-040 | Cubierto |
| US-01.2 | Sin argumento: última vista o bienvenida | MT-003 | Parcial: la bienvenida existe; la restauración llega con ENV-T061 |
| US-01.3 | Abrir un archivo directo no lo registra como proyecto | MT-002 | Cubierto |
| US-01.4 | No descartar otra sesión con cambios | MT-004 | Cubierto |
| US-01.5 | Error legible con archivo inexistente, inaccesible o no regular | MT-005, MT-038 | Cubierto |
| US-02.1 | Bytes idénticos sin cambios, BOM y saltos | MT-006, MT-007 | Cubierto |
| US-02.2 | Líneas no modificadas literales | MT-007 | Cubierto |
| US-02.3 | Asignaciones estándar, comillas, `export` | MT-008, MT-010 | Cubierto |
| US-02.4 | Valores multilínea | MT-008, MT-045 | Cubierto |
| US-02.5 | Comentarios y sintaxis desconocida visibles, sin ejecución | MT-008 | Cubierto |
| US-02.6 | Raw no editable; UTF-8 inválido rechazado | MT-008, MT-009 | Cubierto |
| US-02.7 | Conservar fragmentos léxicos y conversión explícita | MT-007, MT-010 | Cubierto |
| US-03.1 | Crear clave validada al final | MT-011 | Cubierto |
| US-03.2 | Eliminar solo la ocurrencia elegida | MT-012 | Cubierto |
| US-03.3 | Pegado con previsualización y resumen | MT-013 | Cubierto |
| US-03.4 | Clave existente: añadir, reemplazar o cancelar | MT-013 | Cubierto |
| US-03.5 | Pegado parcial solo con confirmación | MT-014 | Cubierto |
| US-03.6 | Undo/redo de todo, pegado en un paso e historial en memoria | MT-015 | Cubierto |
| US-03.7 | Undo tras guardar marca modificado sin revertir el disco | MT-016 | Cubierto |
| US-04.1 | Copiar el valor actual, no el del disco | MT-017, MT-020 | Cubierto |
| US-04.2 | Copiar el documento actual con comentarios y Raw | MT-018, MT-020 | Cubierto |
| US-04.3 | Sin copia automática y advertencia del portapapeles | MT-019 | Cubierto |
| US-04.4 | La máscara es solo visual | MT-019, MT-052, MT-053 | Cubierto |
| US-05.1 | Limpio + cambio externo: recarga y aviso discreto | MT-021, MT-022, MT-027 | Cubierto |
| US-05.2 | Sucio + cambio externo: banner y decisión | MT-023, MT-026, MT-032 | Cubierto |
| US-05.3 | Sobrescribir, si existe, con confirmación y nueva comprobación | MT-032, MT-034, MT-036, MT-037 | Cubierto por ausencia de «Sobrescribir» (D-14) y por Guardar como |
| US-05.4 | No depender solo de `mtime`; hash/etag | MT-024, MT-025 | Cubierto |
| US-05.5 | Archivo desaparecido, movido o solo lectura | MT-028, MT-029, MT-030, MT-031 | Cubierto |
| US-06.1 | Registrar carpeta; servicio opcional y explícito | MT-056, MT-057, MT-058 | Parcial: alta de proyecto ejecutable; servicios dependen de ENV-T059 |
| US-06.2 | Buscar solo en la raíz de proyecto y servicios | MT-060 | Bloqueado por ENV-T059; lógica cubierta por pruebas |
| US-06.3 | Nombres exactos y exclusiones | MT-060 | Bloqueado por ENV-T059; lógica cubierta por pruebas |
| US-06.4 | Proyecto sin `.env` con estado vacío útil | MT-059 | Bloqueado por ENV-T059/ENV-T061 |
| US-06.5 | Quitar proyecto no borra carpeta ni archivos | MT-056, MT-058 | Parcial: la acción no tiene entrada visible hasta ENV-T059 |
| US-06.6 | Proyectos restaurados tras reiniciar | MT-059 | Bloqueado por ENV-T059/ENV-T061; el catálogo ya persiste |
| US-07.1 | Etiquetas de entorno inferidas y editables | — | Fuera de alcance: ENV-T064 a ENV-T066 |
| US-07.2 | Color acompañado de texto/iconografía | — | Fuera de alcance: ENV-T064 a ENV-T066 |
| US-07.3 | Comparación de claves con `.env.example` | — | Fuera de alcance: ENV-T065 |
| US-07.4 | Insertar clave faltante con confirmación | — | Fuera de alcance: ENV-T065 |
| US-07.5 | Duplicados con número de ocurrencias | — | Fuera de alcance: ENV-T066 |

**Comprobación de la tabla:** los 34 criterios de US-01 a US-06 están presentes. Las filas US-07 se incluyen solo para dejar claro que están fuera del alcance de esta compilación.

---

## 4. Ejecución piloto

Antes de dar el guion por válido, ejecuta estos tres casos en una sesión GNOME real y anota el resultado. No se consideran aprobados por inspección del código.

| Caso | Qué cubre | Ejecutor | Fecha | Resultado | Evidencia |
|---|---|---|---|---|---|
| MT-001 | Situación A: Quick Edit desde terminal, edición y guardado | Usuario | 2026-12-07 | Pasa | Ejecución manual en Fedora 44 (GNOME), commit e123926; sin defectos |
| MT-023 | Situación D: edición externa con cambios locales, conflicto y revisión | Usuario | 2026-12-07 | Pasa | Ejecución manual en Fedora 44 (GNOME), commit e123926; sin defectos |
| MT-052 | Teclado y lector de pantalla: recorrido con Orca | Usuario | 2026-12-07 | Pasa | Ejecución manual en Fedora 44 (GNOME), commit e123926; sin defectos |

**Regla del piloto:** si uno de los tres falla, no se marca ENV-T071 como terminada hasta corregir el defecto o registrar una excepción aprobada. Los tres deben ejecutarse en la misma versión y anotar el entorno de §1.3.

### 4.1 Ejecución de ENV-T082 (Flatpak)

Ejecuta los casos en este orden, en una sesión GNOME real y con el Flatpak construido desde el `main` actual. Tiempo estimado: 30–40 minutos.

**Preparación**

```sh
cd /ruta/al/repositorio
git pull
flatpak-builder --user --install --force-clean \
  --state-dir="$HOME/.cache/envy-flatpak/state" \
  "$HOME/.cache/envy-flatpak/build" \
  packaging/flatpak/io.github.oscar503sv.Envy.json
flatpak install --user --reinstall -y envy-origin io.github.oscar503sv.Envy.Locale
flatpak info io.github.oscar503sv.Envy | grep -E 'Commit|Fecha|Date'
cargo build --locked            # solo para los pasos «nativo» de MT-069
scripts/flatpak-manual-setup.sh setup
```

`flatpak-builder --install` no actualiza la extensión de traducciones si ya estaba instalada desde otro origen, así que se reinstala aparte; sin ese paso, las cadenas nuevas salen en inglés. Desde ENV-T088 (D-006) las traducciones van dentro de la app y ese paso ya no hace falta; si queda instalada una `.Locale` antigua, se puede quitar con `flatpak uninstall --user io.github.oscar503sv.Envy.Locale`. Cierra cualquier ventana de Envy abierta antes de empezar. Si ya registraste `~/EnvyFlatpakTest/demo` en otra prueba, quítalo antes (`Remove Project…`).

| Orden | Caso | Qué cubre | Resultado | Notas |
|---|---|---|---|---|
| 1 | [MT-066](#mt-066) | Flujo completo de TD §12, 0600 y conflicto | Pasa (tras corregir D-001) | 2026-12-12. Guardado por el portal con 0600, inodo nuevo y etiqueta SELinux `user_home_t`; el proyecto se restaura tras reiniciar; el sondeo detecta el cambio externo sin cambiar el foco; `Ctrl+S` en conflicto no escribe; la revisión no muestra valores; «Recargar y descartar» pide confirmación |
| 2 | [MT-061](#mt-061) | Portal, persistencia y acceso a hermanos | Pasa | 2026-12-12. El proyecto se restaura sin volver a elegir la carpeta; `--file-forwarding` exporta solo `standalone.env` (el sandbox no ve `sibling.env`); Envy solo muestra nombres base, nunca la ruta `/run/user/…/doc` |
| 3 | [MT-063](#mt-063) | Sondeo en lugar del monitor | Pasa | 2026-12-12. Con el documento limpio, el sondeo muestra el banner y el valor cambia solo al pulsar «Volver a cargar»; con cambios locales, conflicto (MT-066); el guardado propio no produce un falso conflicto |
| 4 | [MT-067](#mt-067) | Solo lectura | Pasa | 2026-12-12. `.env.production` (0400) se abre en solo lectura y no se puede editar; Guardar como crea la copia en 0600 con el mismo contenido; el original no cambia |
| 5 | [MT-065](#mt-065) | Enlaces simbólicos y metadatos | Pasa | 2026-12-12. `link.env` se lista como enlace y no se edita; guardar `real.env` conserva 0640, dueño y grupo (el sandbox ve el gid real, no 65534) y el enlace sigue apuntando a `real.env`. Limitación de D-19.7: la etiqueta SELinux no se verifica dentro del sandbox; en el host queda `user_home_t` |
| 6 | [MT-068](#mt-068) | Guardar como y alias del portal | Pasa | 2026-12-12. Guardar como → archivo nuevo funciona como archivo suelto (exportación de un solo archivo) y dentro de la carpeta del proyecto, en 0600 y sin temporales (resuelve la duda de ENV-T030). Elegir el mismo archivo abierto con «Reemplazar» se rechaza con «Elige otro archivo para Guardar como» aunque el portal lo entregue con otra ruta (resuelve la de ENV-T040). Reemplazar otro archivo existente publica los bytes y cambia la ventana al destino |
| 7 | [MT-062](#mt-062) | Aviso de `$HOME` y raíz de montaje | Pasa tras ENV-T086 | 2026-12-12, ENV-T082: falla (D-002). Repetido en ENV-T086: la carpeta personal elegida por el portal muestra «¿Añadir esta carpeta?» y Cancelar no registra nada; `demo` se añade sin aviso (D-55). Raíz de montaje no probada por falta de memoria USB; la regla de rutas típicas tiene pruebas unitarias |
| 8 | [MT-064](#mt-064) | Acceso retirado y carpeta recreada | Pasa tras ENV-T086 | 2026-12-12, ENV-T082: falla (D-003, D-004). Repetido en ENV-T086: carpeta recreada y acceso retirado muestran el mensaje completo con «Elegir carpeta…» debajo, legible a 360 px; el botón y «Cambiar carpeta…» del menú ⋮ recuperan el proyecto con su nombre y muestran «Carpeta cambiada» (D-56). Ningún archivo del host cambia |
| 9 | [MT-069](#mt-069) | Archivos, «Abrir con» y CLI | Pasa, con limitación | 2026-12-12. Doble clic en `good.env` abre Envy (Flatpak); `notes.txt` sigue con el editor de texto; `--version` imprime `Envy 0.1.0` sin ventana. Nativo: un solo diálogo «No se pudieron abrir 2 archivos» y, con un archivo bueno, el diálogo sobre su ventana. Flatpak: `--file-forwarding` rechaza archivos inexistentes antes de iniciar Envy (limitación de `flatpak`, documentada en los README) |
| 10 | [MT-070](#mt-070) | Privacidad del log y del catálogo | Pasa | 2026-12-12. El log de toda la sesión solo contiene avisos genéricos de GDK sobre tiempos de fotograma: ni el centinela, ni nombres de carpeta, ni rutas, ni la URI `sftp://`, que se rechaza con «Envy solo puede abrir archivos locales». `projects.toml` y `state.toml` del sandbox guardan solo nombres y URI del portal, sin valores |

**Entorno de la ejecución (2026-12-12):** Fedora 44, GNOME en Wayland, Flatpak 1.18.6, runtime `org.gnome.Platform//51`. Ejecutado por el usuario con el Flatpak construido desde el árbol de trabajo de `main` con la corrección de D-001.

**Limitaciones registradas:**

- **Raíz de montaje (MT-062):** no se probó por falta de una memoria USB; se repite al corregir D-002.
- **`--file-forwarding` con archivos inexistentes (MT-069):** `flatpak` termina con error antes de iniciar Envy, así que el diálogo agrupado de D-53 no se ve en Flatpak desde la terminal. Documentado en los README.
- **Carpeta recreada frente a acceso retirado (MT-064):** el document portal responde `NotFound` en los dos casos, así que Envy no puede distinguirlos con un mensaje distinto; los dos necesitan la misma acción de recuperación (D-004).
- **SELinux (MT-065):** la etiqueta no se verifica dentro del sandbox (D-19.7); en el host los archivos guardados quedan con `user_home_t`.
- **Ruta mostrada:** Envy solo muestra nombres base en Flatpak y en nativo, así que nunca expone la ruta `/run/user/<uid>/doc`; no usa el xattr `user.document-portal.host-path` (necesario para D-002).

**Al terminar:** `scripts/flatpak-manual-setup.sh snapshot > ~/EnvyFlatpakTest-final.txt`, quita el proyecto de Envy y ejecuta `scripts/flatpak-manual-setup.sh clean`. Los archivos `~/EnvyFlatpakTest-*.txt` contienen solo datos falsos y se pueden adjuntar.

**Regla de ENV-T082:** ningún caso puede terminar con pérdida de datos. Un `Falla` que no pierde datos se registra en §5 y se corrige en ENV-T086 o se documenta como limitación con una decisión.

---

### 4.2 Ejecución de ENV-T075 (nativo, subconjunto priorizado)

El usuario aprobó el 2026-12-12 ejecutar un subconjunto priorizado en Fedora 44 nativo: los casos que tocan lo corregido en ENV-T075, los flujos P0 (Situaciones A y D, guardado seguro) y el teclado y el lector de pantalla de A11Y-08. Los demás casos nativos se repiten en la regresión del RC (ENV-T076).

Entorno: Fedora 44, GNOME Shell 50.6 en Wayland, GTK 4.22.5, libadwaita 1.9.4, build de depuración desde `main` con las correcciones de ENV-T075.

| # | Caso | Qué cubre | Resultado | Notas |
|---|---|---|---|---|
| 1 | [MT-001](#mt-001) | Situación A: editar y guardar desde la terminal | Pasa | Título, indicador de modificado y `diff` correctos. |
| 2 | [MT-005](#mt-005) | Errores al abrir, incluido el tope de líneas (D-59) | Pasa | Los cuatro mensajes; el tope de 200 000 líneas responde al instante. |
| 3 | [MT-006](#mt-006) | Abrir y serializar sin cambios da los mismos bytes | Pasa | `cmp` sin diferencias en `sample.env` y `bytes.env`. |
| 4 | [MT-007](#mt-007) | Editar sin tocar BOM, saltos ni líneas vecinas | Pasa | Comprobación byte a byte por script. |
| 5 | [MT-015](#mt-015) | Deshacer y rehacer todas las operaciones | Pasa | Se deshace y rehace todo en orden. |
| 6 | [MT-017](#mt-017) | Copiar el valor visible, con y sin borrador (D-57) | Pasa | Falló y se corrigió: ver D-005. Pasa tras la corrección. |
| 7 | [MT-023](#mt-023) | Situación D: cambio externo con cambios locales | Pasa | Banner y vista de conflicto correctos. |
| 8 | [MT-028](#mt-028) | `chmod` a solo lectura con cambios locales (D-58) | Pasa | Modo 600 y `DEBUG=false`. |
| 9 | [MT-035](#mt-035) | Abrir un archivo de solo lectura | Pasa | El archivo de solo lectura no cambia (sha256). |
| 10 | [MT-036](#mt-036) | Guardar conserva modo, propietario y grupo | Pasa | Conserva el modo 644; inodo nuevo y sin temporales. |
| 11 | [MT-038](#mt-038) | Aviso de enlace simbólico y cambio de enlace (QE-20) | Pasa | Siempre una sola ventana y un solo aviso. Ver la observación O-001. |
| 12 | [MT-041](#mt-041) | Ctrl+Z con borrador | Pasa | |
| 13 | [MT-043](#mt-043) | Flujo completo solo con teclado | Pasa | `DEBUG=teclado` guardado solo con teclado. |
| 14 | [MT-047](#mt-047) | Ctrl+S con un borrador sin confirmar | Pasa | `DEBUG=desde-borrador`. |
| 15 | [MT-052](#mt-052) | Recorrido con Orca | Pasa | |
| 16 | [MT-054](#mt-054) | Modo oscuro y alto contraste | Pasa | |
| 17 | [MT-071](#mt-071) | Borradores fuera de pantalla y deshacer (QE-11, QE-12) | Pasa | |

### 4.3 Regresión del RC (ENV-T076, subconjunto priorizado)

El usuario aprobó el 2026-12-12 un subconjunto priorizado sobre el RC (commit `47ba75a`, [v0.1.0-rc](../release/v0.1.0-rc.md)): casos nativos de riesgo que no se ejecutaron en §4.1 ni en §4.2, con el binario de release del RC, y dos casos Flatpak con el bundle del RC instalado.

Entorno: Fedora 44, GNOME Shell 50.6 en Wayland, GTK 4.22.5, libadwaita 1.9.4; binario `target/release/envy` y bundle `envy-0.1.0.flatpak` de `scripts/build-release.sh 47ba75a`. La instalación del bundle en una instalación Flatpak limpia (`FLATPAK_USER_DIR` aparte) funciona y `--version` imprime `Envy 0.1.0`.

| # | Caso | Qué cubre | Resultado | Notas |
|---|---|---|---|---|
| 1 | [MT-004](#mt-004) | Abrir otro archivo con cambios sin guardar | Pasa | Otra ventana; la primera sigue modificada; diálogo al cerrar; `sample.env` sin cambios. |
| 2 | [MT-008](#mt-008) | Sintaxis admitida, multilínea y líneas Raw | Pasa | |
| 3 | [MT-013](#mt-013) | Pegar con claves existentes | Pasa | Un solo Ctrl+Z deshace todo el pegado. |
| 4 | [MT-018](#mt-018) | Copiar el documento con cambios sin guardar | Pasa | El `diff` solo muestra `DEBUG`; el disco no cambia. |
| 5 | [MT-020](#mt-020) | Portapapeles en Wayland | Pasa | `wl-paste` y pegado en otra aplicación tras Alt+Tab. |
| 6 | [MT-024](#mt-024) | Reemplazo externo al estilo de Vim | Pasa | Conflicto tras el guardado de Vim; nada escrito. |
| 7 | [MT-029](#mt-029) | Archivo eliminado mientras se edita | Pasa | Ctrl+S no recrea; Save As a `recovered.env`. |
| 8 | [MT-031](#mt-031) | El archivo se sustituye por un enlace simbólico | Pasa | El enlace sigue siendo enlace; `real.env` intacto. |
| 9 | [MT-033](#mt-033) | Revisar un conflicto sin exponer valores | Pasa | La revisión muestra solo claves y estados. |
| 10 | [MT-037](#mt-037) | Guardar en una carpeta sin permiso de escritura | Pasa | Guardado bloqueado sin temporales; hash intacto; Save As funciona. |
| 11 | [MT-049](#mt-049) | Cerrar una ventana con cambios sin guardar | Pasa | |
| 12 | [MT-050](#mt-050) | Varias ventanas: Ctrl+W y Ctrl+Q | Pasa | Pasos ajustados: tras cerrar una ventana con Ctrl+W se reabre antes de Ctrl+Q. |
| 13 | [MT-056](#mt-056) | Agregar un proyecto y comprobar el catálogo | Pasa | El catálogo no contiene el centinela. |
| 14 | [MT-058](#mt-058) | Servicios, renombrar y quitar un proyecto, y «Cambiar carpeta…» con un archivo abierto | Pasa | «Change Folder…» con un archivo abierto: el borrador se conserva y Ctrl+S guarda en el archivo que se edita (`project/.env`); `project2` no cambia. Comportamiento conocido de ENV-T086, sin pérdida (O-002). |
| 15 | [MT-060](#mt-060) | Patrones de descubrimiento y no recursión | Pasa | |
| 16 | [MT-066](#mt-066) | Flatpak (bundle del RC): flujo completo de TD §12 | Pasa | Bundle del RC instalado: 600, restauración, sondeo, conflicto sin escritura, recargar con confirmación. |
| 17 | [MT-064](#mt-064) | Flatpak (bundle del RC): acceso retirado y carpeta recreada | Pasa | Bundle del RC: carpeta recreada y acceso retirado con «Elegir carpeta…». Ver D-006 para el idioma. |

### 4.4 Segunda evaluación: RC2 (ENV-T076 y ENV-T088)

RC2 construido el 2026-12-12 desde el commit `6249452`, con D-006 y F-1 corregidos ([v0.1.0-rc](../release/v0.1.0-rc.md#rc2)). El usuario ejecutó a mano los casos de conflictos y guardado que no tenían ejecución manual, y repitió los dos casos Flatpak con el bundle nuevo, después de desinstalar la extensión `.Locale` de desarrollo.

Entorno: el de §4.3; binario `target/release/envy` y bundle `envy-0.1.0.flatpak` de `scripts/build-release.sh 6249452`.

| # | Caso | Qué cubre | Resultado | Notas |
|---|---|---|---|---|
| 1 | [MT-021](#mt-021) | Edición externa con el documento limpio y sin historial | Pasa | Recarga automática con `Reloaded`. |
| 2 | [MT-022](#mt-022) | Edición externa con historial y documento limpio | Pasa | Banner y `Reload`; el historial se reinicia. |
| 3 | [MT-025](#mt-025) | Cambio con script, `mtime` restaurado y guardado inmediato | Pasa | Tres repeticiones y una con GNOME Text Editor; ningún guardado silencioso. |
| 4 | [MT-026](#mt-026) | `touch` con cambios locales | Pasa | `Continue` y guardado sin conflicto. |
| 5 | [MT-027](#mt-027) | `touch` con el documento limpio | Pasa | Sin banner; hash intacto. |
| 6 | [MT-030](#mt-030) | Archivo borrado y recreado con otro contenido | Pasa | Ctrl+S no sobrescribe la recreación. |
| 7 | [MT-032](#mt-032) | Resolver un conflicto recargando y descartando | Pasa | Confirmación; `Cancel` no cambia nada. |
| 8 | [MT-034](#mt-034) | Guardar como sobre un archivo existente | Pasa | `Replace Existing File?`; `sample.env` intacto. |
| 9 | [MT-051](#mt-051) | Cerrar durante un guardado | Pasa | |
| 10 | [MT-066](#mt-066) | Flatpak (bundle del RC2): flujo completo de TD §12 | Pasa | Con `LANGUAGE=es` la interfaz sale en español sin la extensión `.Locale` instalada (D-006 verificado). |
| 11 | [MT-064](#mt-064) | Flatpak (bundle del RC2): acceso retirado y carpeta recreada | Pasa | |

## 5. Registro de defectos y observaciones

| ID | Caso | Descripción | Gravedad | Estado | Enlace |
|---|---|---|---|---|---|
| D-001 | MT-066 | Flatpak: ningún guardado por el portal funciona; aparece «Envy could not safely replace this file». Causa: `/run/user/<uid>/doc` es un enlace del usuario y solo se confiaba en enlaces de root en los ancestros. No hubo pérdida de datos. | Crítica | Corregido y verificado en ENV-T082 (D-12, revisión del 2026-12-12; MT-066, MT-065 y MT-068 guardan por el portal) | ENV-T082 |
| D-002 | MT-062 | Flatpak: «Añadir proyecto» con la carpeta personal no muestra el aviso de D-19.9, porque la comprobación compara la ruta del portal (`/run/user/<uid>/doc/…`) en lugar de la ruta del host. El xattr `user.document-portal.host-path` sí está disponible dentro del sandbox. | Media | Corregido y verificado en ENV-T086 (D-55) | ENV-T082 |
| D-003 | MT-064 | El mensaje de error de una carpeta del Workspace («Se retiró el acceso a la carpeta o la carpeta no existe», y los demás de `add_folder`) se recorta a «Se ret…» o «…» en la barra lateral, aunque se ensanche la ventana; el usuario solo ve «Volver a intentar» sin explicación. Afecta también a la build nativa. | Media | Corregido y verificado en ENV-T086 (D-56: mensaje a todo el ancho y botón debajo) | ENV-T082 |
| D-004 | MT-064 | Una carpeta de proyecto recreada o con el acceso del portal retirado solo ofrece «Volver a intentar», que no puede recuperarla; falta la acción «Elegir carpeta…» de D-19.3/9, y ambos casos usan el mismo mensaje (el portal devuelve `NotFound` en los dos). Solución actual: quitar el proyecto y añadirlo de nuevo. | Media | Corregido y verificado en ENV-T086 (D-56) | ENV-T082 |
| D-005 | MT-017 | Pulsar «Copiar valor» (o «Mostrar») con el ratón en una fila con borrador descartaba el borrador («Edición descartada») y copiaba el valor confirmado: el `GtkListItem` toma el foco al pulsar y la fila lo trataba como salir del campo. Con teclado no ocurría. | Media | Corregido y verificado en ENV-T075 (la fila devuelve el foco al campo si la pulsación es en sus propios botones; prueba GTK `check_copy_click_keeps_draft`) | ENV-T075 |
| O-001 | MT-038 | El aviso de enlace simbólico no dice qué enlace se abrió; al abrir otro enlace del mismo destino el aviso se sustituye sin cambio visible. | Baja | Observación; documentar en ENV-T083 o revisar en ENV-T076 | ENV-T075 |
| D-006 | MT-064 | El bundle Flatpak del RC no incluye la traducción: `flatpak-builder` separa las traducciones en la extensión `io.github.oscar503sv.Envy.Locale` y `flatpak build-bundle` solo exporta la app. En una instalación limpia `/app/share/locale/es` apunta a un destino inexistente y la interfaz sale en inglés. En la máquina de pruebas salía en español porque seguía instalada la `.Locale` de la build de desarrollo. | Media | Corregido en ENV-T088 (`"separate-locales": false`; prueba `flatpak_keeps_translations_inside_the_app`); verificado con el RC2 (`6249452`): en una instalación limpia el catálogo `envy.mo` está en `/app/share/locale/es` y traduce, y en la máquina de pruebas, sin la extensión `.Locale`, la interfaz sale en español (§4.4) | ENV-T076 |
| O-002 | MT-058 | «Change Folder…» con un archivo del proyecto abierto: el documento sigue apuntando al archivo original y Ctrl+S guarda ahí; la carpeta nueva no cambia. Sin pérdida de datos (comportamiento conocido de ENV-T086). | Baja | Observación; aceptado para v0.1.0 | ENV-T076 |

Gravedad orientativa: `Crítica` si se pierde contenido o se escribe sin decisión; `Alta` si una acción esencial no se puede completar con teclado o se expone un secreto; `Media` si la interfaz confunde o incumple una decisión sin pérdida; `Baja` si es cosmética.

---

## 6. Límites conocidos de esta versión del guion

- La barra lateral del Workspace, la selección de archivos, los estados vacíos y la navegación adaptable aún no existen en la compilación de referencia (ENV-T059 a ENV-T062). Los casos MT-058, MT-059 y MT-060 quedan bloqueados; MT-055 solo cubre la ventana del editor.
- Los casos Flatpak (MT-061 a MT-070) no deben ejecutarse con la build nativa, salvo los pasos marcados como «nativo» en MT-069.
- La restauración de la última vista (US-01.2) y los diálogos de Workspace dependen de tareas posteriores; se documentan como parciales, no como aprobados.
- La lista de comprobaciones de permisos y guardado seguro más detallada está en [`SAVE_SAFETY_MATRIX.md`](./SAVE_SAFETY_MATRIX.md); este guion no repite las filas que ya tienen prueba automática.
