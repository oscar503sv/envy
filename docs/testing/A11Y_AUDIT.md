# Auditoría de accesibilidad y HIG — ENV-T073

Se revisaron las tres plantillas GTK de Envy, los widgets construidos en Rust, la navegación y los diálogos. Se comprobó el uso de texto junto a iconos y colores, las etiquetas y descripciones accesibles, las respuestas modales y la ausencia de reglas CSS que oculten el foco. La prueba GTK inspecciona las propiedades de los widgets montados y usa recorrido de foco y activación para comprobar acciones desde el teclado. Los controles de ventana y el cierre de toasts que crean GTK y libadwaita quedan fuera de la comprobación, porque libadwaita 1.5 no da ayuda emergente al cierre de toasts. Para el botón de aplicar cambios de las filas de entrada, comprueba la ayuda emergente. El nombre efectivo por AT-SPI se verifica con Orca. La revisión sigue el [PRD §7.4 y §10](../PRD.md), el [diseño técnico §14.3](../TECHNICAL_DESIGN.md) y las convenciones de teclado, botones y diálogos de GNOME.

| Pantalla | Lista de comprobación |
|---|---|
| Bienvenida | Abrir archivo y agregar proyecto tienen texto. El menú de documento tiene nombre accesible y ayuda emergente. Selector nativo con Orca pendiente. |
| Quick Edit | Mostrar, ocultar, copiar y eliminar tienen nombres y ayudas emergentes. La descripción del valor oculto y el recuento de duplicados están disponibles en la fila. Estado del documento con texto y anuncios. El borrado ofrece Deshacer según D-40. |
| Workspace ancho | Acciones de proyecto y servicio con nombre y ayuda emergente. Las filas describen el entorno, «Modified» y «Symbolic link» según corresponda. Se puede elegir un archivo o reintentar un listado con el teclado. |
| Workspace estrecho (360 px) | Se puede pasar al editor y volver a la lista con teclado. El botón Guardar conserva el nombre accesible al pasar a icono. Comprobación de contraste y foco con Orca pendiente. |
| Comparación y diálogos | La comparación presenta solo claves, permite activar las ausentes y vuelve a leer el ejemplo al recuperar el foco. Agregar y renombrar tienen mnemónicos. Escape cierra con la respuesta de cancelación donde corresponde. |

## Hallazgos

| ID | Gravedad | Hallazgo | Estado |
|---|---|---|---|
| A11Y-01 | P1 | El menú de Quick Edit y el botón para cerrar la búsqueda carecían de un nombre accesible explícito. Volver en el Workspace estrecho carecía de ayuda emergente. | Corregido en ENV-T073. |
| A11Y-02 | P1 | Guardado, error de guardado, cambio en disco y solo lectura podían pasar inadvertidos con el foco en el editor. | Corregido en ENV-T073 con anuncios genéricos de GTK. Confirmación auditiva pendiente. |
| A11Y-03 | P2 | Los badges del Workspace y los recuentos de duplicados podían omitirse al enfocar las filas. | Corregido en ENV-T073 con descripciones accesibles y mensajes pluralizables. |
| A11Y-04 | P1 | Un re-listado de la barra lateral podía mover el foco, incluso desde las acciones de una fila. | Corregido en ENV-T073. Se intenta restaurar la acción, la fila o el grupo según el elemento que siga disponible. |
| A11Y-05 | P3 | El panel de comparación retenía un ejemplo desactualizado (WS-06). | Corregido en ENV-T073 para el flujo de volver a enfocar Envy. La lectura sigue fuera del hilo principal. |
| A11Y-06 | P2 | Quick Edit alojaba una fila de entrada fuera de un contenedor de lista. | Corregido en ENV-T073 con un `GtkListBox`. |
| A11Y-07 | P2 | Agregar y renombrar carecían de mnemónicos de campo. El foco inicial de Agregar se configuraba antes de insertar el campo. La vista previa de pegado no fijaba una respuesta predeterminada. | Corregido en ENV-T073. |
| A11Y-08 | P1 | Falta repetir la prueba integral con Orca, teclado físico, selector nativo y capturas de alto contraste sobre estos cambios. | Abierto para verificación de ENV-T073 y regresión nativa de ENV-T075. |
| A11Y-09 | P0 | Un anuncio cerraba la app sin bus de accesibilidad (segfault en GTK 4.14–4.22) o con `GTK_A11Y=none` (pánico del binding). | Corregido en ENV-T073: `Window::announce_status` omite el anuncio en esos casos. Comprobado con libadwaita 1.5, con y sin AT-SPI. |
| A11Y-10 | P3 | La descripción fijada en la fila de Quick Edit no llega por AT-SPI (rol genérico). La reciben el elemento de lista y el campo de texto. | Abierto para ENV-T075. |

## Guion manual con Orca y alto contraste

1. Activa Orca y sigue [MT-052](MANUAL_TESTS.md#mt-052) con datos desechables. Repite en tema claro, oscuro y alto contraste. Usa Tab, Mayús+Tab, flechas, Intro y Espacio. Comprueba que cada foco es visible.
2. Desde la bienvenida, abre un archivo con Ctrl+O. Recorre una fila oculta y otra duplicada. Escucha la descripción y comprueba que Orca no lee el valor oculto. Muestra, oculta, copia, edita y agrega una variable. Elimina una variable, deshaz y vuelve a buscarla con Ctrl+F.
3. Guarda con Ctrl+S. Provoca un error de guardado, un cambio externo y solo lectura. Escucha los anuncios con el foco en la lista. Comprueba que los anuncios no incluyen datos del documento.
4. Abre un Workspace. Recorre filas con insignias de entorno, modificación y enlace. Refresca desde una fila y desde el botón de acciones de un grupo. Prueba «Try Again» en una carpeta inaccesible. Repite a 360 px, elige un archivo y vuelve con el botón Volver y con Alt+Izquierda.
5. Abre la comparación, activa una fila ausente y recorre la confirmación. Modifica el ejemplo desde otra aplicación con el panel abierto y vuelve a Envy. Comprueba que el panel refleja las claves actuales y que el foco se puede seguir con el teclado.
6. Registra las frases anunciadas y las omitidas, la versión de GTK/libadwaita y las capturas de foco y badges en alto contraste. Usa únicamente el material de prueba en la evidencia.
