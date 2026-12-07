# Línea base de rendimiento — ENV-T074

Medición reproducible de las rutas que sostienen la métrica principal del PRD
§10 («abrir → localizar una clave → editar → guardar»). Esta tarea **no
optimiza código de producción**: fija la línea base, propone objetivos y deja
los puntos calientes localizados para tareas posteriores.

> **Privacidad (PRD §8.2):** todos los archivos sintéticos usan valores falsos
> con el centinela de pruebas. Los ejemplos solo imprimen tamaños, recuentos y
> tiempos; nunca claves, valores, contenido ni rutas de documentos. Las rutas
> de los comandos son carpetas de caché, no archivos del usuario.

## 1. Entorno de referencia

| Dato | Valor |
|---|---|
| Equipo | Portátil x86_64 |
| CPU | 11th Gen Intel(R) Core(TM) i5-11300H @ 3.10 GHz |
| Núcleos / hilos | 4 núcleos físicos, 8 hilos (2 por núcleo) |
| RAM | 7 852 076 kB (~7.5 GiB) |
| Almacenamiento | `nvme0n1` INTEL HBRPEKNX0101AH, 238.5 GB, no rotacional; `/home` en `nvme0n1p3` (btrfs) |
| Sistema operativo | Fedora Linux 44 (Workstation Edition) |
| Kernel | 7.3.6-200.fc44.x86_64 |
| GTK | 4.22.5 |
| libadwaita | 1.9.4 |
| rustc / cargo | 1.95.0 (59807616e 2026-04-14) / 1.95.0 (f2d3ce0bd 2026-03-21) |
| Commit medido | Árbol de trabajo sobre `07919438f6ba075ea00837748b43f78feb20eee0`, con ENV-T059 y ENV-T058 aún sin confirmar. Ningún punto caliente medido está en ese diff. |
| Perfil | `release` (`cargo run --release --locked`) |
| Sesión gráfica | X11, `DISPLAY=:0`, `GDK_BACKEND=x11` |
| `xvfb-run` | No instalado en este equipo; no se pudieron repetir las pruebas de UI en Xvfb |

Notas de estabilidad: las cifras varían con la frecuencia efectiva de la CPU
(gobernador y escalado). Las medianas de 10 muestras son estables; los p95
incluyen picos de planificación. Las cifras de recarga son una sola muestra
porque la operación muta el archivo de trabajo.

## 2. Instrumentos añadidos

| Archivo | Función |
|---|---|
| `scripts/gen-synthetic-env.py` | Genera `.env` deterministas por número de líneas o tamaño exacto, mezclando comentarios, líneas vacías, valores sin comillas, con comillas simples/dobles, multilínea, `export`, claves duplicadas y líneas `Raw`. Semilla fija; no sobrescribe sin `--force`. |
| `examples/perf_baseline.rs` | Mide sin GTK: `parse`, apertura real (`DocumentSession` + `GioStorage`), serialización, guardado real, búsqueda de claves e historial (1, 100 y 1 000 ediciones). |
| `examples/perf_ui.rs` | Inicia GTK y compila los módulos reales de `src/ui/` en su propio crate para medir población de filas, pulsación de búsqueda con `filtered_position` y recarga. |
| `examples/ui/perf_ui_harness.rs` | Ganchos de medición dentro del módulo `ui` (solo lectura de la API interna, sin tocar `src/`). |
| `examples/ui/perf_ui_window_stub.rs` | Sustituto mínimo de `Window` para satisfacer referencias de tipo; la sonda nunca lo construye ni ejecuta sus métodos. |

El ejemplo de UI incluye los módulos reales mediante `#[path]`; por eso
`cargo test --all-targets` también ejecuta sus pruebas unitarias (29 pruebas,
todas en verde). No se modificó ningún archivo de `src/`.

## 3. Reproducción

Requisitos: Rust 1.95.0, GTK 4, libadwaita 1.5+, Python 3 y una sesión gráfica
para `perf_ui`. No se escribe en `/tmp`.

```sh
export CARGO_TARGET_DIR="$HOME/.cache/envy-t074-target"
export DATA="$HOME/.cache/envy-t074-data"
mkdir -p "$DATA"

python3 scripts/gen-synthetic-env.py "$DATA/1k.env"    --lines 1000
python3 scripts/gen-synthetic-env.py "$DATA/5k.env"    --lines 5000
python3 scripts/gen-synthetic-env.py "$DATA/20k.env"   --lines 20000
python3 scripts/gen-synthetic-env.py "$DATA/8mib.env"  --bytes 8384512

cargo run --release --locked --example perf_baseline -- \
  "$DATA/1k.env" "$DATA/5k.env" "$DATA/20k.env" "$DATA/8mib.env"

GDK_BACKEND=x11 cargo run --release --locked --example perf_ui -- \
  "$DATA/1k.env" "$DATA/5k.env" "$DATA/20k.env" "$DATA/8mib.env"
```

El generador es determinista: dos ejecuciones con la misma semilla producen
bytes idénticos. Se comprobó con `cmp`. El archivo de ~8 MiB se genera con
8 384 512 bytes para que una recarga con una línea extra siga por debajo del
límite de 8 MiB del almacenamiento.

Limpieza al terminar:

```sh
rm -rf -- "$CARGO_TARGET_DIR" "$DATA"
```

## 4. Resultados: rutas sin GTK

`release`, 10 muestras tras un calentamiento. `parse` es el parser de dominio;
`session_open` es la ruta real de apertura (lectura, hash, parse e historial);
`save` es un guardado real con pre-vuelo, escritura temporal, `fsync`, rename y
verificación del almacenamiento GIO.

| Caso | Bytes | Nodos | Asignaciones | parse (ms) | session_open (ms) | serialize (ms) | key_search (ms) | save (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 000 líneas | 39 759 | 826 | 464 | 0.107 / 0.116 | 0.335 / 0.384 | 0.004 / 0.004 | 0.002 / 0.003 | 2.559 / 3.076 |
| 5 000 líneas | 203 087 | 4 143 | 2 312 | 0.622 / 0.634 | 1.555 / 1.647 | 0.021 / 0.026 | 0.016 / 0.021 | 4.053 / 4.733 |
| 20 000 líneas | 822 081 | 16 408 | 9 195 | 2.521 / 3.301 | 5.176 / 6.110 | 0.105 / 0.131 | 0.090 / 0.113 | 8.421 / 9.731 |
| ~8 MiB | 8 384 512 | 163 394 | 91 717 | 35.842 / 37.521 | 65.445 / 75.355 | 1.893 / 2.030 | 1.425 / 1.459 | 54.438 / 58.910 |

Cada celda es **mediana / p95**. La búsqueda recorre todas las asignaciones y
compara la clave sin distinguir mayúsculas, como la búsqueda del editor.

### Historial: 1, 100 y 1 000 ediciones consecutivas

Se aplican `N` ediciones `SetValue`, se deshacen y se rehacen. Tiempos totales
en milisegundos, de una sola muestra por caso; la última columna es el coste
medio por edición al aplicar. Una segunda medición de QA dio 1,06× en el caso
de 1 000 ediciones sobre ~8 MiB.

| Caso | N | apply (ms) | undo (ms) | redo (ms) | µs/edición |
|---|---:|---:|---:|---:|---:|
| 1 000 líneas | 1 | 0.174 | 0.090 | 0.088 | 174.3 |
| 1 000 líneas | 100 | 15.773 | 8.407 | 9.070 | 157.7 |
| 1 000 líneas | 1 000 | 189.812 | 88.932 | 87.763 | 189.8 |
| 5 000 líneas | 1 | 1.256 | 0.591 | 0.702 | 1 255.7 |
| 5 000 líneas | 100 | 93.029 | 51.877 | 53.005 | 930.3 |
| 5 000 líneas | 1 000 | 1 014.818 | 544.481 | 548.191 | 1 014.8 |
| 20 000 líneas | 1 | 4.441 | 2.105 | 2.399 | 4 440.9 |
| 20 000 líneas | 100 | 425.937 | 222.158 | 224.495 | 4 259.4 |
| 20 000 líneas | 1 000 | 4 277.197 | 2 351.571 | 2 382.440 | 4 277.2 |
| ~8 MiB | 1 | 52.513 | 25.873 | 23.678 | 52 513.4 |
| ~8 MiB | 100 | 4 550.523 | 2 472.443 | 2 432.003 | 45 505.2 |
| ~8 MiB | 1 000 | 46 020.156 | 25 480.413 | 29 617.875 | 46 020.2 |

El coste por edición es casi constante con `N`, así que aplicar `N` ediciones
crece de forma lineal con `N`, no cuadrática. Lo que pesa es que cada edición
cuesta lo mismo que el documento entero: clona el documento y vuelve a
serializarlo para calcular el estado sucio, así que el coste por edición crece
de forma lineal con el tamaño. Las 1 000 ediciones sobre ~8 MiB superan
los 46 s solo en la fase de aplicación.

## 5. Resultados: rutas GTK

`release`, GTK 4.22.5, `GDK_BACKEND=x11`. `populate_rows` construye el
`EditorView` real y llena el modelo de filas (la creación de widgets de fila es
perezosa y no entra en esta cifra). `search_keystroke` escribe un carácter más
en la búsqueda con una selección al final del documento; `search_filter_only`
hace la misma secuencia sin selección para aislar el recorrido lineal de
`filtered_position`. La recarga publica una versión con una línea extra en el
archivo de trabajo y mide observar, instalar la instantánea y reconstruir la UI.

| Caso | Filas (nodos) | populate (ms) | keystroke con selección (ms) | keystroke sin selección (ms) | recarga: observar (ms) | recarga: instalar (ms) | recarga: UI (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 000 líneas | 826 | 4.899 / 10.396 | 5.178 / 5.497 | 5.248 / 6.471 | 0.311 | 0.504 | 6.183 |
| 5 000 líneas | 4 143 | 6.919 / 7.402 | 7.419 / 8.252 | 6.529 / 8.268 | 0.747 | 2.475 | 10.539 |
| 20 000 líneas | 16 408 | 14.825 / 15.823 | 22.342 / 23.639 | 9.542 / 10.483 | 2.775 | 10.523 | 29.264 |
| ~8 MiB | 163 394 | 121.323 / 197.864 | 760.737 / 1 031.693 | 45.283 / 46.665 | 17.083 | 89.930 | 399.639 |

Cada celda de población y pulsación es **mediana / p95**; la recarga es una
sola muestra. La búsqueda se limpia antes de la recarga para que la cifra de UI
mida la reconstrucción y no el recálculo de un filtro activo.

### Ruta «abrir → poblar» derivada

Suma de las medianas de `session_open` y `populate_rows` (sin interacción
humana):

| Caso | Mediana (ms) |
|---|---:|
| 1 000 líneas | 5.234 |
| 5 000 líneas | 8.474 |
| 20 000 líneas | 20.001 |
| ~8 MiB | 186.768 |

## 6. Procedimiento manual de la métrica principal

La métrica del PRD es el tiempo humano para **abrir un archivo conocido,
localizar una clave, editarla y guardar**. Todavía no se ha ejecutado; la tabla
queda pendiente. Se ejecuta con cronómetro, sobre la misma máquina y compilación
`release`.

Preparación (una vez):

```sh
export DATA="$HOME/.cache/envy-t074-manual"
mkdir -p "$DATA"
python3 scripts/gen-synthetic-env.py "$DATA/1k.env"   --lines 1000 --force
python3 scripts/gen-synthetic-env.py "$DATA/5k.env"   --lines 5000 --force
python3 scripts/gen-synthetic-env.py "$DATA/20k.env"  --lines 20000 --force
python3 scripts/gen-synthetic-env.py "$DATA/8mib.env" --bytes 8384512 --force
cargo build --release --locked
```

Para cada tamaño, cinco repeticiones:

1. Restaura el archivo con el generador y `--force` para que todas las
   repeticiones partan del mismo contenido.
2. Arranca `"$CARGO_TARGET_DIR/release/envy" "$DATA/<archivo>.env"` y espera a que la
   ventana muestre las filas. Esta primera apertura es el calentamiento y no
   se cronometra.
3. Cierra la ventana. Arranca de nuevo el mismo archivo.
4. Pon el cronómetro en cero **al pulsar Enter** en la terminal que lanza Envy.
5. Cronometra hasta que el guardado termine: el indicador de estado vuelve a
   «Sin cambios» (o el aviso de guardado desaparece) tras `Ctrl+S`.
6. Dentro de ese intervalo: abre la búsqueda con `Ctrl+F`, escribe un fragmento
   que deje una sola coincidencia, edita el valor de esa fila (doble clic,
   escribe un carácter falso, `Enter` o el botón de aplicar) y guarda con
   `Ctrl+S`.
7. Anota el tiempo total y repite. Descarta la primera repetición de cada
   tamaño si el sistema estaba frío; usa la mediana de las cinco.

| Caso | Repeticiones | Mediana (s) | p95 (s) | Resultado |
|---|---:|---:|---:|---|
| 1 000 líneas | 5 | — | — | Pendiente |
| 5 000 líneas | 5 | — | — | Pendiente |
| 20 000 líneas | 5 | — | — | Pendiente |
| ~8 MiB | 5 | — | — | Pendiente |

Evidencia a guardar: modelo de CPU, versión de Envy (`git rev-parse --short
HEAD`), los cinco tiempos por tamaño y una captura del estado final sin datos
reales. No se cronometra la primera apertura en frío ni se usan archivos con
secretos reales.

## 7. Objetivos propuestos

**Propuesta, pendiente de aprobación.** Cada objetivo parte de una cifra medida
en esta línea base. No son compromisos de esta tarea; los que requieren código
nuevo se marcan como objetivo de una tarea posterior.

| Métrica | Mediana medida | Objetivo propuesto | Justificación |
|---|---:|---:|---|
| Abrir + poblar 1 000 líneas | 5.2 ms | ≤ 30 ms p95 | ≈5× la mediana medida como presupuesto de regresión |
| Abrir + poblar 5 000 líneas | 8.5 ms | ≤ 45 ms p95 | ≈5× la mediana medida |
| Abrir + poblar 20 000 líneas | 20.0 ms | ≤ 100 ms p95 | ≈5× la mediana medida |
| Abrir + poblar ~8 MiB | 186.8 ms | ≤ 400 ms p95 | ≈2× la mediana medida; el archivo está en el límite aceptado |
| Guardar 1 000 / 5 000 / 20 000 líneas | 2.6 / 4.1 / 8.4 ms | ≤ 10 / 15 / 25 ms p95 | ≈2–3× la mediana medida (incluye `fsync`) |
| Guardar ~8 MiB | 54.4 ms | ≤ 150 ms p95 | ≈3× la mediana medida |
| Pulsación de búsqueda con filtro, 1 000 / 5 000 líneas | 5.2 / 7.4 ms | ≤ 16 ms p95 | Un fotograma a 60 Hz; la mediana medida ya lo cumple |
| Pulsación de búsqueda con filtro, 20 000 líneas | 22.3 ms | ≤ 50 ms p95 | ≈2× la mediana; hoy incumple 16 ms pero sigue siendo usable |
| Pulsación de búsqueda con filtro, ~8 MiB | 760.7 ms | ≤ 100 ms p95 | Objetivo de mejora: hoy es 7.6× peor; requiere atacar `filtered_position` |
| Recarga ~8 MiB (instalar + UI) | 489.6 ms (muestra única) | ≤ 750 ms | ≈1.5× la muestra medida; objetivo de mejora posterior ≤ 300 ms. El margen es fino: una muestra de QA con la máquina cargada dio 866 ms. Hay que medirlo con varias muestras y el equipo en reposo antes de aprobarlo. |
| 1 000 ediciones consecutivas, 20 000 líneas | 4.28 s | ≤ 2 s | ≈2× la mediana; requiere límite o compactación del historial |
| 1 000 ediciones consecutivas, ~8 MiB | 46.0 s | ≤ 5 s | Objetivo de mejora: hoy es 9.2× peor; requiere límite de profundidad |

## 8. Puntos calientes detectados (ordenados)

1. **`src/ui/editor.rs::filtered_position`** (recorrido lineal del modelo
   filtrado), invocado desde `select_visible` y `apply_search_query`.
   Evidencia: con ~163 394 filas, la pulsación pasa de 45.3 ms sin selección a
   760.7 ms con selección; el recorrido aporta ~715 ms. Con 16 408 filas aporta
   ~12.8 ms (22.3 − 9.5). Es el peor coste por interacción y el candidato
   prioritario.
2. **Historial: cada edición cuesta O(tamaño del documento).** `src/domain/history.rs::apply_requests` (línea 152) clona el
   documento por edición; `commit` (línea 167) recalcula posiciones y `EditHistory::is_dirty` (línea 112)
   serializa el documento completo; `src/services/document_service.rs::record_edit`
   (línea 687) llama a `is_dirty` tras cada edición. Evidencia: 1 000 ediciones tardan
   4.28 s con 20 000 líneas y 46.0 s con ~8 MiB; el coste por edición no
   crece con `N`, sino con el tamaño.
3. **Recarga.** `src/services/document_service.rs::install_reload` (línea 880) →
   `load_content` (línea 478) (parse + historial) más
   `src/ui/editor.rs::reload_document` (línea 515) → `rebuild_rows` (línea 678) → `apply_rows` (línea 904)
   (reconstrucción de todas las filas). Evidencia: ~8 MiB, 89.9 ms de servicio
   y 399.6 ms de UI; ~490 ms en total.
4. **Población de filas.** `src/ui/editor.rs::rows` (línea 87) y `apply_rows` (línea 904) construyen
   todos los `RowItem` de forma anticipada. Evidencia: 121.3 ms de mediana con
   ~163 394 filas y 14.8 ms con 16 408; la creación de widgets es perezosa y no
   está incluida.
5. **Apertura y parse.** `src/domain/parser.rs::parse`/`build_nodes` y la ruta
   completa de `DocumentSession::open` (lectura + hash + parse + historial).
   Evidencia: 35.8 ms de parse y 65.4 ms de apertura con ~8 MiB; es lineal y no
   parece un defecto, pero marca el suelo de la métrica.
6. **Guardado.** `src/services/document_service.rs::serialize_for_save` (línea 964) y el
   reemplazo con `fsync` del adaptador GIO. Evidencia: 54.4 ms con ~8 MiB,
   dominado por I/O; no es un punto caliente de CPU.

## 9. Lo que no se pudo medir y por qué

- **Pintado real y creación de widgets de fila:** `populate_rows` mide el
  modelo de filas; `GtkListView` crea los widgets visibles de forma perezosa.
  Medir el primer fotograma exigiría presentar la ventana real y aislar el
  reloj de cuadros, algo que no aporta una cifra estable en este equipo.
- **La ventana real (`Window`) y sus acciones:** el ejemplo raíz usa un
  `gtk::Window` normal y un sustituto de `Window` solo para compilar. Los
  banners, menús y el diálogo de guardado quedan fuera de la medición.
- **`install_reload` directo:** es privado. Se mide a través de
  `DocumentSession::reload_if_clean`, que lo invoca, más
  `EditorView::refresh_status` para la parte de UI.
- **Diferencia exacta dentro de `filtered_position`:** se obtiene por
  comparación con y sin selección; instrumentar la función exigiría tocar
  `src/`.
- **Xvfb:** `xvfb-run` no está instalado. Las cifras son de X11 real
  (`DISPLAY=:0`). No se instalaron paquetes para esta tarea.
- **Métrica manual:** pendiente de que una persona ejecute el procedimiento de
  la sección 6 con cronómetro.
- **Perfil `debug`:** no se midió; la tarea pide `release`. La nota heredada de
  QA (22 ms por pulsación con 20 000 filas en debug) es coherente con los
  22.3 ms medidos aquí, pero no son la misma compilación.
