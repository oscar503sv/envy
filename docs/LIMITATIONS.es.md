# Limitaciones conocidas de Envy 0.1.0

[English](LIMITATIONS.md) · **Español**

## Edición

- El enmascarado solo se aplica a los valores de las variables: los valores dentro de comentarios y de líneas sin analizar quedan visibles.
- Envy no abre archivos de más de 8 MiB ni con más de 200 000 líneas.
- Deshacer guarda los últimos 1000 cambios de cada archivo. Con valores muy grandes, ese historial puede ocupar mucha memoria.
- Envy solo abre archivos locales. Las ubicaciones remotas como `sftp://` o `smb://` se rechazan, así que Envy nunca tiene que vigilar sus cambios.

## Guardado

- La detección de cambios externos es de mejor esfuerzo, no un bloqueo. Envy comprueba el archivo justo antes de reemplazarlo, pero un programa que escriba en el instante entre esa comprobación y el reemplazo puede perder su cambio.
- Envy guarda escribiendo un archivo nuevo y renombrándolo sobre el anterior, así que el archivo cambia de inodo. Se conservan el propietario, el grupo y los permisos. Los demás atributos extendidos no se copian; si un guardado fuera a cambiar la ACL o la etiqueta SELinux del archivo, Envy muestra un error en vez de darlo por bueno.
- Envy no guarda en el sitio cuando no puede hacerlo de forma segura: enlaces simbólicos, archivos con enlaces duros, archivos de otro usuario o grupo y archivos en carpetas en las que otros usuarios pueden escribir (salvo que la carpeta tenga el bit sticky, como `/tmp`). Se bloquea Guardar y se ofrece Guardar como.
- Si otro programa sustituye el archivo renombrando (como hace Vim), volver a abrir esa ruta abre una ventana nueva en lugar de enfocar la que muestra el conflicto.
- El aviso de un archivo abierto a través de un enlace simbólico no dice qué enlace se usó, y abrir otro enlace al mismo archivo sustituye el aviso sin ningún cambio visible.

## Workspace

- El Workspace solo lista los archivos que están directamente dentro de la carpeta del proyecto y de sus carpetas de servicio; nunca recorre subcarpetas.
- Si una carpeta registrada está en un montaje que no responde (por ejemplo, un recurso de red o FUSE desconectado), su listado se abandona a los pocos segundos y muestra un aviso con «Volver a intentar»; el resto de carpetas sigue funcionando. Envy examina como mucho cuatro carpetas a la vez, así que con cuatro montajes que no responden las demás esperan hasta que esos se abandonan.
- La comparación con `.env.example` se actualiza al volver a la ventana de Envy, no mientras sigue enfocada.

## Flatpak

- El sandbox solo ve las carpetas y archivos que eliges. Abrir un archivo suelto no da acceso a los archivos de al lado, así que comparar con `.env.example` exige añadir la carpeta como proyecto.
- Los cambios hechos fuera del sandbox se detectan comprobando el archivo al volver a la ventana y cada cierto tiempo mientras está abierto, no al instante.
- Si la carpeta de un proyecto se borra y se vuelve a crear, o se retira su acceso, Envy no puede distinguir los dos casos: ambos muestran el mismo mensaje, y «Elegir carpeta…» recupera el proyecto. Quitar un proyecto de Envy no retira el acceso del sandbox a esa carpeta; puedes hacerlo en Configuración de GNOME › Aplicaciones.
- La etiqueta SELinux de un archivo no se puede comprobar dentro del sandbox. Un archivo de una carpeta compartida con etiqueta propia (por ejemplo, `container_file_t`) puede quedar con la etiqueta por defecto de la carpeta tras guardarlo desde el Flatpak.
- Un enlace simbólico abierto como archivo suelto llega a Envy ya resuelto por el portal de documentos, así que Envy edita el destino y no muestra el aviso de enlace.

## Otras

- La interfaz solo está traducida al español. Las traducciones a otros idiomas son bienvenidas.
