# Registro de defectos de Quick Edit — ENV-T053

Estado a 2026-12-12, tras las correcciones de ENV-T075. Recoge los defectos encontrados en las revisiones de QA y seguridad de ENV-T038 a ENV-T053 y en la redacción del guion manual (ENV-T071).

Prioridades (PRD §5):
- **P0:** condición de seguridad o corrección sin la cual no se lanza.
- **P1:** experiencia esencial.
- **P2:** menor o cosmético.

Los defectos P0 abiertos deben ser cero; los P1 llevan un plan.

## Resumen

| Prioridad | Abiertos | Corregidos en ENV-T053 |
|---|---|---|
| P0 | 0 | 0 |
| P1 | 6 | 7 |
| P2 | 7 | 2 |

## Corregidos en ENV-T053

| ID | Prioridad | Defecto | Origen | Corrección y prueba |
|---|---|---|---|---|
| QE-01 | P1 | Guardar como pedía confirmar dos veces al sobrescribir. | QA ENV-T040 | D-45: una sola confirmación. El destino existente solo se reemplaza si su inodo coincide con el observado; si no, da conflicto. `src/ui/window.rs` (Situación A), `document_service/tests.rs`. |
| QE-02 | P1 | El mismo archivo podía abrirse en dos ventanas por `/home` frente a `/var/home`, una carpeta padre enlazada o un enlace duro. | QA ENV-T052 | D-47: el registro usa (dispositivo, inodo), con la URI como respaldo. `tests/gio_storage.rs`, `session_registry.rs`. |
| QE-03 | P1 | Un `destroy` tardío podía borrar del registro la entrada de una ventana nueva. | QA ENV-T052 | `remove_if` solo borra la entrada de la propia ventana; el id es un contador, no la dirección. `session_registry.rs`. |
| QE-04 | P1 | Recargar, Continuar o Descartar se ignoraban sin aviso con un aviso de permisos pendiente. | QA ENV-T042 | Toast que pide confirmar el aviso. Prueba GTK. |
| QE-05 | P1 | Si el archivo se sustituía por un enlace simbólico, el banner de conflicto desaparecía. | QA ENV-T042 | Banner persistente con Guardar como. Prueba GTK (Situación D). |
| QE-06 | P1 | La clave del registro seguía apuntando a un inodo liberado tras un borrado o una sustitución externa; si se reutilizaba, se enfocaba la ventana equivocada. | Seguridad ENV-T053 | La clave sigue al disco observado y pasa a la URI si el archivo desaparece. `document_service/tests.rs`. |
| QE-07 | P1 | Ctrl+Q con un diálogo de cierre abierto en otra ventana se ignoraba sin aviso. | QA ENV-T044 | Se presenta esa ventana. Prueba GTK. |
| QE-08 | P2 | Cada Ctrl+W durante un guardado largo apilaba otro toast. | QA ENV-T044 | Un solo toast mientras está visible. Prueba GTK. |
| QE-09 | P2 | El aviso de enlace simbólico seguía abierto tras abrir su destino. | ENV-T043 | Se cierra al abrir el destino; se mantiene si se cancela o falla. Prueba GTK. |

Además, en el pegado, «Replace line N» pasa a «occurrence K of M (line N)», y D-46 queda documentado en los README.

## Abiertos

| ID | Prioridad | Defecto | Origen | Plan |
|---|---|---|---|---|
| QE-10 | P1 | Un archivo creado en el hueco de milisegundos entre el selector de Guardar como y la primera comprobación se sobrescribe sin confirmar. GTK no indica si el selector confirmó el reemplazo. | Seguridad ENV-T053 | Riesgo bajo: mismo usuario, publicación atómica y pre-vuelo de D-12. Valorar en ENV-T075 comparar el ctime del destino con el instante en que vuelve el selector y tratar un archivo más nuevo como conflicto. |
| QE-11 | P1 | Al deshacer o rehacer, el borrador de una fila sin foco se descarta sin aviso, porque las filas se reconstruyen. Choca con D-42 (un borrador cuenta como cambio). | QA ENV-T046, ENV-T071 | Corregido en ENV-T075. Deshacer, rehacer y «Deshacer» del aviso de borrado conservan los borradores de las filas cuyo valor no cambian. Si el valor de la fila cambia por debajo del borrador (deshacer, pegar, borrar), el borrador se descarta con el aviso «Edit discarded», porque confirmarlo pisaría ese cambio. Ctrl+Z dentro de un campo con borrador sigue descartando primero ese borrador. |
| QE-12 | P1 | Los borradores de filas que `GtkListView` recicla fuera de pantalla se pierden, y `rows_with_drafts` solo ve las filas realizadas. | QA ENV-T044 | Corregido en ENV-T075. El editor conserva los borradores por identidad de nodo y guardar y cerrar los detectan aunque la fila se haya reciclado. |
| QE-13 | P1 | «Copy value» copia el valor confirmado y no el borrador sin confirmar. El PRD US-04 dice «valor editable actual», que es ambiguo. | ENV-T071 | Corregido en ENV-T075. D-57: «Copy value» copia el texto del borrador sin confirmarlo y usa el valor decodificado cuando no hay borrador. |
| QE-14 | P1 | Las pruebas de teclado físico, Orca, el portapapeles en Wayland y los selectores reales están sin ejecutar. | Notas de ENV-T038 a ENV-T052 | Guion manual `docs/testing/MANUAL_TESTS.md`; piloto en ENV-T071, accesibilidad en ENV-T073 y pasada completa en ENV-T075. |
| QE-15 | P1 | Las URI que no son `file:` no tienen monitor ni sondeo al enfocar. | QA ENV-T042 | La CLI ya rechaza los esquemas que no son `file` (D-19.10). Documentarlo como límite en ENV-T083. |
| QE-16 | P2 | Tras una sustitución externa por rename (al estilo de Vim), reabrir la ruta abre una ventana nueva en vez de enfocar la que tiene el conflicto. Es consecuencia de D-47 y es seguro. | QA ENV-T053 | Aceptado; documentarlo en las limitaciones (ENV-T083). |
| QE-17 | P2 | Si otra apertura reclama el inodo recién publicado entre el guardado y el cambio de clave, puede abrirse una segunda ventana. Las escrituras siguen protegidas. | QA ENV-T053 | Aceptado; vigilar en ENV-T075. |
| QE-18 | P2 | `SaveAsTarget::ReplaceExisting` ya no tiene llamante en producción; solo lo usan las pruebas. | Seguridad y QA ENV-T053 | Integrarlo en `ReplaceObserved` cuando se toque el servicio. |
| QE-19 | P2 | La etiqueta Guardar o Guardar como del diálogo de cierre se fija al abrirlo. | QA ENV-T044 | Aceptado: el siguiente intento ofrece Guardar como y nunca escribe. |
| QE-20 | P2 | Elegir otro enlace desde un aviso de enlace abre un segundo aviso y deja el primero. | QA ENV-T053 | Corregido en ENV-T075. Al pasar a otro aviso se cierra el anterior. Una apertura fallida o cancelada conserva el aviso. |
| QE-21 | P2 | El toast «Wait for the save to finish» reaparece cada cinco segundos si se insiste con Ctrl+W durante un guardado colgado. | QA ENV-T053 | Aceptado por D-43. |
| QE-22 | P2 | El servicio acepta ediciones, deshacer y rehacer en una sesión de solo lectura; solo la interfaz lo impide. | QA ENV-T046 | Corregido en ENV-T075. D-58: `DocumentSession` rechaza editar, pegar, deshacer y rehacer en solo lectura con `SessionError::ReadOnly`, sin tocar el documento ni el historial. |
| QE-23 | P2 | Pulsar con el ratón «Copy value» o «Reveal» en una fila con borrador descarta el borrador y copia el valor confirmado, porque el elemento de la lista toma el foco al pulsar. | Pasada manual ENV-T075 (MT-017) | Corregido en ENV-T075. Un gesto en fase de captura marca la pulsación y la fila devuelve el foco al campo; prueba GTK `check_copy_click_keeps_draft`. |

## Límites documentados (no son defectos)

- D-46: los valores dentro de comentarios y de líneas no interpretadas no se enmascaran.
- D-19.9 en Flatpak: el aviso de carpeta personal o raíz de montaje no puede funcionar con rutas del portal. Pendiente de ENV-T082.
