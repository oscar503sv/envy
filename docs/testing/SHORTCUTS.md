# Guion manual de atajos — ENV-T072

Usa un archivo de prueba escribible con dos asignaciones, `FIRST=ENVY_TEST_SENTINEL_9F2C` y `SECOND=ENVY_TEST_SENTINEL_9F2C`. Ábrelo primero en Quick Edit y después desde un proyecto del Workspace. Repite las pruebas con foco en una fila, en su campo de valor y, cuando corresponda, en un valor multilínea. Usa el centinela también en el portapapeles y en los borradores. Registra la versión de GTK y libadwaita, el entorno y el resultado de cada fila.

| Resultado | Atajo | Pasos y resultado esperado |
|---|---|---|
| [ ] | Ctrl+O | Desde la bienvenida, una fila o un campo, abre el selector. Esc lo cierra. |
| [ ] | Ctrl+S | Tras editar, guarda desde una fila. Desde el campo, confirma primero un borrador válido y guarda. Ante un borrador inválido, avisa y conserva el archivo. |
| [ ] | Ctrl+Mayús+S | Desde una fila o un campo, confirma antes un borrador válido (D-42) y abre Guardar como. Cancela con Esc. |
| [ ] | Ctrl+F | Desde una fila o un campo, abre la búsqueda y enfoca la consulta. Abrir y cerrar con Esc conserva el borrador; cambiar a una consulta no vacía descarta el borrador y avisa antes de filtrar. |
| [ ] | Ctrl+N | Desde una fila o un campo, abre Agregar variable. Esc conserva el borrador y el historial. Al aceptar, se confirma primero un borrador válido; si requiere resolver la edición, se detiene la inserción. |
| [ ] | Ctrl+Z | Con el campo enfocado y un borrador, la primera pulsación vuelve al valor confirmado. La segunda deshace la última edición confirmada. Con foco en la lista, deshace en el historial del documento. |
| [ ] | Ctrl+Mayús+Z / Ctrl+Y | Ambos rehacen la edición confirmada desde una fila o un campo. Con un borrador en el campo enfocado, no modifican el texto ni el historial. |
| [ ] | Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+A | Selecciona parte del centinela en el campo de valor, la búsqueda o Agregar variable. Copiar o cortar pone la selección en el portapapeles. Pegar y seleccionar todo se aplican al campo. Con foco en la lista, Ctrl+C no copia el documento. Comprueba la copia completa desde el menú y la copia de valor desde el botón de la fila. |
| [ ] | Ctrl+Mayús+V | Copia una asignación de prueba. Desde una fila o un campo válido abre la vista previa de Pegar variables. Comprueba que los valores están ocultos al abrir, que Esc conserva el historial y que Ctrl+V sigue pegando texto en el campo. |
| [ ] | Esc | Cierra la búsqueda, un menú o el diálogo que tenga el foco. Con foco en un borrador de fila, lo descarta. Con el editor colapsado y sin esos elementos abiertos, deja el editor visible. |
| [ ] | Ctrl+R / F5 | En el Workspace, añade un archivo de prueba a la carpeta y comprueba que ambos atajos solicitan actualizar la lista. Repítelos en la vista colapsada. En bienvenida y Quick Edit la acción queda desactivada. |
| [ ] | Izquierda / Derecha / Intro | En la barra lateral, Izquierda pliega un grupo expandido o enfoca el grupo padre desde un hijo. Derecha expande un grupo plegado. Intro alterna el estado del grupo y abre los archivos. Provoca un error de carpeta y comprueba que Tab llega a «Try Again». |
| [ ] | Alt+Izquierda | Estrecha la ventana a 600 sp o menos. Desde el editor, con foco en la lista y en un campo, vuelve a la barra lateral con una sola pulsación. En vista ancha, la acción queda desactivada. |
| [ ] | Ctrl+W / Ctrl+Q | Cierra la ventana o sale de Envy. Con cambios pendientes se muestra el diálogo de confirmación correspondiente. Con un diálogo abierto, la primera pulsación lo descarta (o no hace nada) y la ventana sigue abierta; con el selector de archivos abierto se ignora. |

## Estados y menú

- [ ] Repite Ctrl+F y Ctrl+N sin documento, con un documento protegido o de solo lectura y con la barra lateral como única página visible. Las acciones quedan desactivadas. Durante un guardado, Agregar variable también queda desactivada.
- [ ] Con Agregar variable, Pegar variables o un selector abierto, prueba Abrir, Guardar, Guardar como, Buscar, Agregar variable, Pegar variables y Deshacer/Rehacer. Ninguno actúa sobre la ventana. Esc cierra el diálogo. En los campos del diálogo funcionan las operaciones de edición de texto.
- [ ] Abre el menú del documento en Quick Edit y en el Workspace. Buscar, Agregar variable, Pegar variables y Guardar como muestran sus aceleradores. Copiar documento se activa desde el menú.
