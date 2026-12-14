# Política de seguridad

[English](SECURITY.md) · **Español**

Envy abre archivos que suelen contener secretos, así que los informes de seguridad se toman en serio.

## Versiones con soporte

Solo la última versión publicada recibe correcciones de seguridad.

| Versión | Con soporte |
| ------- | ----------- |
| 0.1.x   | Sí          |

## Reportar una vulnerabilidad

**No** abras un issue, una discusión ni un pull request público para una vulnerabilidad.

Repórtala en privado mediante el [reporte privado de vulnerabilidades de GitHub](https://github.com/oscar503sv/envy/security/advisories/new). Si no puedes usar GitHub, escribe a [hello@ozkkar.dev](mailto:hello@ozkkar.dev). Incluye:

- la versión de Envy y cómo la instalaste (Flatpak o nativo);
- tu distribución y versión de GNOME;
- los pasos para reproducir el problema y su impacto.

Usa solo valores **inventados**. Nunca adjuntes archivos `.env` reales, tokens, contraseñas ni claves privadas.

## Qué esperar

- Un acuse de recibo en un plazo de 7 días.
- Una evaluación y, si se confirma el informe, un plan de corrección en un plazo de 30 días.
- Reconocimiento en el aviso y en el registro de cambios, salvo que prefieras quedar en el anonimato.

Mantén los detalles en privado hasta que se publique la corrección.

## Alcance

Dentro del alcance, por ejemplo:

- claves, valores, contenido o rutas que se filtran a logs, mensajes de error, salida de fallos o archivos temporales;
- guardados que pierden datos, cambian bytes que no se editaron o alteran permisos, propietario, ACL o etiquetas SELinux;
- ataques con enlaces simbólicos, enlaces duros o carreras al abrir, guardar o vigilar archivos;
- que el sandbox de Flatpak conceda más acceso que los permisos declarados.

Fuera del alcance:

- ataques que necesitan que el atacante ya ejecute código como tu usuario;
- secretos que el usuario muestra en pantalla a propósito;
- vulnerabilidades del propio GTK, libadwaita, GLib o del runtime de GNOME. Repórtalas a sus proyectos.
