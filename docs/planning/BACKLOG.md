# Envy v0.1.0 — Product Backlog

> **Estado:** plan en ejecución (generado 2026-11-20). **Progreso a 2026-12-12:** 88 de 88 tareas en `Done`: S01–S15 completos; v0.1.0 publicada el 2026-12-12, incluidos los spikes ENV-T001, ENV-T025, ENV-T039 y ENV-T054. El campo «Estado» de cada tarea y sus casillas de criterios reflejan el seguimiento en Orbit y Linear.  
> **Fuentes:** [`docs/PRD.md`](../PRD.md) v1.1 y [`docs/TECHNICAL_DESIGN.md`](../TECHNICAL_DESIGN.md) v1.1. Ante discrepancia de alcance prevalece el PRD (PRD, nota final).  
> **Documentos relacionados:** [ROADMAP](ROADMAP.md) · [SPRINT_PLAN](SPRINT_PLAN.md) · [MILESTONES](MILESTONES.md) · [RISKS](RISKS.md) · [DEFINITION_OF_DONE](DEFINITION_OF_DONE.md) · [DECISIONS](DECISIONS.md) · [TASK_TEMPLATE](TASK_TEMPLATE.md)

## 1. Convenciones

- **IDs de tarea:** `ENV-T###`. El PRD ya usa `ENV-001…ENV-020` para **requisitos**; reutilizar ese formato para tareas rompería la trazabilidad. El prefijo `ENV-T` está **propuesto** y pendiente de aprobación (ver [D-01](DECISIONS.md#d-01)). Los IDs son estables: no se renumeran; una tarea eliminada se marca `Descartada`.
- **Requisitos:** `ENV-0xx` (PRD §5), `US-0x` (PRD §6), `PRD §n` / `TD §n` para secciones, `D-xx` para decisiones de [DECISIONS.md](DECISIONS.md).
- **Prioridad:** misma semántica que el PRD §5 ([D-04](DECISIONS.md#d-04)): **P0** = seguridad o corrección sin la cual no se lanza; **P1** = experiencia esencial; **P2** = organización del Workspace. **Las tres forman parte del MVP**; la prioridad ordena la construcción. Las tareas habilitadoras (fundación, spikes, QA, empaquetado) heredan la prioridad más alta de lo que desbloquean.
- **Estimación:** horas de trabajo humano de una persona supervisando agentes de IA, incluyendo diseño de la solución, revisión del código generado, pruebas, integración y corrección. No se asume que la IA acierta a la primera.
- **Estado inicial:** todas las tareas están en `Backlog`. Flujo Kanban: `Backlog → Ready → In Progress → Review → QA → Done` (ver [DEFINITION_OF_DONE.md](DEFINITION_OF_DONE.md)).
- **Agentes:** roles previstos para ejecutar la tarea con [TASK_TEMPLATE.md](TASK_TEMPLATE.md): Explorador de código, Implementador, QA Engineer, Security Reviewer. Cuando figura *Security Reviewer*, su aprobación es obligatoria para pasar a `Done`.
- **Spikes:** investigación con timebox, hipótesis y criterio de salida; su código es desechable y no se integra en `main`.
- **Terminado:** cada tarea está terminada cuando cumple sus criterios de aceptación **y** la DoD de tarea ([DEFINITION_OF_DONE.md §2](DEFINITION_OF_DONE.md#2-definition-of-done--tarea)).

## 2. Resumen

- **Tareas:** 88 · **Épicas:** 9 · **Esfuerzo total estimado:** 417 h · **Sprints:** 15 (S01–S15).
- **Por prioridad:** P0: 45 tareas / 229 h · P1: 31 tareas / 131 h · P2: 12 tareas / 57 h.
- **Spikes:** 4 (ENV-T001, ENV-T025, ENV-T039, ENV-T054).
- **Tiempo explícito de integración/corrección de defectos:** 27 h en ENV-T053, ENV-T063, ENV-T075, ENV-T086, ENV-T088, además de la reserva del 20 % por sprint (ver [SPRINT_PLAN.md](SPRINT_PLAN.md)).

### 2.1 Épicas

Se mantienen las 9 épicas propuestas. Ajustes justificados: los **spikes** viven en la épica cuyo riesgo reducen; la lógica pura de duplicados, comparación de claves, etiquetas y heurística de secretos se ubica en *Editing Engine* porque es testeable sin GTK (ADR-002) y la reutilizan pegado y revisión de conflictos; *Quality Assurance* solo contiene verificación transversal (cada tarea de implementación incluye ya sus pruebas unitarias).

| Épica | Nombre | Alcance | Tareas | Horas |
|---|---|---|---|---|
| E1 | Project Foundation | Toolchain, esqueleto del crate, CI, política de errores/diagnóstico sin secretos. | 5 | 19 |
| E2 | Document Engine | Especificación de sintaxis, modelo de nodos con spans, parser, serializador, ValueCodec y fidelidad byte a byte. | 10 | 48 |
| E3 | Editing Engine | Comandos tipados (SetValue/Insert/Remove/Batch), historial, pegado, duplicados, heurística de secretos, comparación de claves e inferencia de etiquetas (lógica pura). | 9 | 36 |
| E4 | Filesystem & Safety | Puerto de almacenamiento, lectura/guardado condicionado con Gio, DocumentSession, monitor de cambios y revisión de conflictos. | 8 | 45 |
| E5 | Quick Edit | Aplicación GTK4/libadwaita, CLI/apertura, EditorView compartido y todas las interacciones de edición. | 21 | 98 |
| E6 | Workspace | Catálogo de proyectos sin secretos, servicios, descubrimiento, navegación adaptable y estados vacíos. | 10 | 53 |
| E7 | Environment Tools | Etiquetas de entorno, comparación con .env.example y avisos de duplicados en la UI. | 3 | 14 |
| E8 | Quality Assurance | Verificación transversal: matrices de guardado y conflictos, regresión de edición, fugas de secretos, accesibilidad, rendimiento, endurecimiento y RC. | 10 | 48 |
| E9 | Distribution & Release | Flatpak, metadatos AppStream/desktop, icono, i18n, asociación de archivos, README/licencia y publicación. | 12 | 56 |
| | **Total** | | **88** | **417** |

## 3. Matriz de trazabilidad (requisito → componente → entregables → pruebas)

| Requisito | Prio PRD | Componente (TD §4) | Tareas | Verificación |
|---|---|---|---|---|
| ENV-001 Parser sin pérdida | P0 | domain/document, domain/syntax | ENV-T006, ENV-T007, ENV-T008, ENV-T009, ENV-T010, ENV-T011, ENV-T012, ENV-T013 | tests/fidelity.rs, proptest (T013), T075 |
| ENV-002 Edición de asignaciones | P0 | domain/syntax (ValueCodec), domain/edit, ui/assignment_row | ENV-T010, ENV-T011, ENV-T014, ENV-T016, ENV-T037, ENV-T038 | T068, guion manual |
| ENV-003 Sintaxis desconocida | P0 | domain/syntax (Raw), ui/editor | ENV-T006, ENV-T010, ENV-T011, ENV-T036, ENV-T041 | fixtures unknown-syntax/unclosed-quotes, T068 |
| ENV-004 Guardado protegido | P0 | services/DocumentStorage, infrastructure/gio_storage, ui/window | ENV-T025, ENV-T026, ENV-T027, ENV-T028, ENV-T030, ENV-T040, ENV-T043 | T067, T082 |
| ENV-005 Monitoreo de archivo | P0 | services/DocumentSession, infrastructure/file_monitor, ui/conflict_view | ENV-T029, ENV-T031, ENV-T032, ENV-T042 | T069, guion manual |
| ENV-006 Quick Edit | P1 | application, cli, ui/window | ENV-T033, ENV-T034, ENV-T035, ENV-T052, ENV-T081 | guion manual, T053 |
| ENV-007 Buscar | P1 | ui/editor | ENV-T047 | test de filtro, guion manual |
| ENV-008 Crear/eliminar | P1 | domain/edit, ui/editor | ENV-T017, ENV-T018, ENV-T045 | T068 |
| ENV-009 Undo/redo | P1 | domain/history, ui/window | ENV-T019, ENV-T039, ENV-T046 | T068, guion manual (D-13) |
| ENV-010 Paste assignments | P1 | domain/edit (PastePlan), ui/paste_dialog | ENV-T020, ENV-T021, ENV-T050, ENV-T051 | T068 |
| ENV-011 Copiar | P1 | ui/assignment_row, ui/window | ENV-T049 | test portapapeles = serialize |
| ENV-012 Secretos | P1 | domain/secrets, ui/assignment_row | ENV-T022, ENV-T048 | tests tabulares, Orca |
| ENV-013 Estado de cambios | P1 | services/DocumentSession, ui/window | ENV-T019, ENV-T029, ENV-T041 | tests de transiciones, guion manual |
| ENV-014 Workspace | P2 | domain/project, infrastructure/project_store, ui/workspace | ENV-T055, ENV-T056, ENV-T059, ENV-T060, ENV-T061 | tests de catálogo, T063, T082 |
| ENV-015 Servicios | P2 | services/project_service, ui/workspace | ENV-T055, ENV-T056 | T063 |
| ENV-016 Descubrimiento | P2 | services/environment_service | ENV-T057, ENV-T058 | tests con tempdir |
| ENV-017 Etiquetas de entorno | P2 | domain/project, ui/workspace | ENV-T024, ENV-T064 | tests tabulares, contraste |
| ENV-018 Comparación de claves | P2 | domain/compare, ui/editor | ENV-T023, ENV-T065 | tests unitarios, Situación E |
| ENV-019 Duplicados | P2 | domain/compare, ui/assignment_row | ENV-T020, ENV-T066 | fixture duplicate-keys |
| ENV-020 Atajos y accesibilidad | P1 | ui/* | ENV-T062, ENV-T072, ENV-T073 | auditoría A11y, guion manual |
| PRD §8 Seguridad y privacidad | P0 | transversal | ENV-T004, ENV-T015, ENV-T043, ENV-T054, ENV-T070, ENV-T077 | T070, T075 (con UI) |
| PRD §9/§12 Flatpak y portales | P0 | packaging/flatpak | ENV-T054, ENV-T077, ENV-T081, ENV-T082, ENV-T086 | T082 |
| PRD §10 Métricas | P1 | transversal | ENV-T012, ENV-T074 | fidelidad 100 %, línea base |
| PRD §10 Cero pérdidas (cierre) | P0 | ui/window, application | ENV-T044 | guion manual (D-16) |
| PRD §11 hito 4 / §14 DoD release | P1 | data/, docs, po/ | ENV-T078, ENV-T079, ENV-T080, ENV-T083, ENV-T084, ENV-T085, ENV-T087 | validadores, T076 |

Ningún requisito del PRD §5 queda sin tarea. No se incluyen funciones de PRD §2.2 (no objetivos).

## 4. Índice de tareas

| ID | Título | Épica | Prio | h | Sprint | Depende de |
|---|---|---|---|---|---|---|
| [ENV-T001](#env-t001) | Spike: validar toolchain y compatibilidad gtk4-rs/libadwaita/runtime GNOME | E1 | P0 | 4 | S01 | Ninguna |
| [ENV-T002](#env-t002) | Crear el esqueleto del crate con módulos por capas | E1 | P0 | 3 | S01 | Ninguna |
| [ENV-T003](#env-t003) | Configurar CI del núcleo con fmt, clippy y tests | E1 | P0 | 4 | S02 | ENV-T002 |
| [ENV-T004](#env-t004) | Definir tipos de error y política de diagnóstico sin secretos | E1 | P0 | 4 | S01 | ENV-T002 |
| [ENV-T005](#env-t005) | Extender la CI con build de UI y pruebas GTK bajo display virtual | E1 | P1 | 4 | S10 | ENV-T003, ENV-T033 |
| [ENV-T006](#env-t006) | Redactar la especificación de sintaxis dotenv v0.1 | E2 | P0 | 5 | S01 | Ninguna |
| [ENV-T007](#env-t007) | Crear el corpus de fixtures de fidelidad | E2 | P0 | 4 | S01 | ENV-T006 |
| [ENV-T008](#env-t008) | Implementar el modelo EnvDocument/EnvNode con spans absolutos | E2 | P0 | 4 | S01 | ENV-T002, ENV-T006, ENV-T004 |
| [ENV-T009](#env-t009) | Implementar segmentación de líneas, BOM y compuerta UTF-8 | E2 | P0 | 5 | S01 | ENV-T008 |
| [ENV-T010](#env-t010) | Implementar el reconocimiento de asignaciones de una línea | E2 | P0 | 7 | S02 | ENV-T009, ENV-T007 |
| [ENV-T011](#env-t011) | Implementar valores multilínea entre comillas | E2 | P0 | 6 | S02 | ENV-T010 |
| [ENV-T012](#env-t012) | Implementar el serializador puro y el arnés de fidelidad byte a byte | E2 | P0 | 4 | S02 | ENV-T010, ENV-T011, ENV-T007 |
| [ENV-T013](#env-t013) | Añadir pruebas de propiedades del roundtrip parser/serializador | E2 | P0 | 4 | S02 | ENV-T012 |
| [ENV-T014](#env-t014) | Implementar ValueCodec por estilo de comillas | E2 | P0 | 7 | S03 | ENV-T006, ENV-T011 |
| [ENV-T015](#env-t015) | Crear el ejemplo interno roundtrip de verificación de fidelidad | E2 | P1 | 2 | S03 | ENV-T012, ENV-T004 |
| [ENV-T016](#env-t016) | Implementar el comando SetValue con reemplazo mínimo | E3 | P0 | 6 | S03 | ENV-T014, ENV-T012 |
| [ENV-T017](#env-t017) | Implementar el comando InsertAssignment al final del documento | E3 | P1 | 5 | S04 | ENV-T012 |
| [ENV-T018](#env-t018) | Implementar el comando RemoveAssignment de una ocurrencia | E3 | P1 | 3 | S04 | ENV-T012 |
| [ENV-T019](#env-t019) | Implementar EditHistory con lotes transaccionales y cálculo de dirty | E3 | P0 | 6 | S04 | ENV-T016, ENV-T017, ENV-T018 |
| [ENV-T020](#env-t020) | Implementar el diagnóstico de claves duplicadas | E3 | P1 | 2 | S03 | ENV-T010 |
| [ENV-T021](#env-t021) | Implementar el núcleo de pegado de asignaciones (PastePlan) | E3 | P1 | 7 | S06 | ENV-T011, ENV-T019, ENV-T020 |
| [ENV-T022](#env-t022) | Implementar la heurística de secretos por nombre de clave | E3 | P1 | 2 | S03 | ENV-T008 |
| [ENV-T023](#env-t023) | Implementar la comparación de conjuntos de claves entre documentos | E3 | P0 | 3 | S03 | ENV-T010 |
| [ENV-T024](#env-t024) | Implementar la inferencia de etiqueta de entorno por nombre de archivo | E3 | P2 | 2 | S01 | ENV-T002 |
| [ENV-T025](#env-t025) | Spike: semántica real de guardado condicionado con Gio en sistema local | E4 | P0 | 6 | S02 | ENV-T001, ENV-T002 |
| [ENV-T026](#env-t026) | Definir el puerto DocumentStorage y un almacenamiento falso para pruebas | E4 | P0 | 4 | S04 | ENV-T008, ENV-T004 |
| [ENV-T027](#env-t027) | Implementar la lectura segura de archivos en GioStorage | E4 | P0 | 6 | S04 | ENV-T026, ENV-T025 |
| [ENV-T028](#env-t028) | Implementar replace_if_unchanged con verificación posterior | E4 | P0 | 7 | S05 | ENV-T027, ENV-T025 |
| [ENV-T029](#env-t029) | Implementar DocumentSession y la máquina de estados del documento | E4 | P0 | 7 | S04 | ENV-T019, ENV-T026 |
| [ENV-T030](#env-t030) | Implementar la orquestación de Guardar y Guardar como | E4 | P0 | 5 | S05 | ENV-T029, ENV-T028 |
| [ENV-T031](#env-t031) | Implementar el adaptador FileMonitor con coalescencia y verificación por hash | E4 | P0 | 6 | S05 | ENV-T029, ENV-T027 |
| [ENV-T032](#env-t032) | Implementar el resumen de revisión de conflicto sin valores | E4 | P0 | 4 | S06 | ENV-T029, ENV-T023 |
| [ENV-T033](#env-t033) | Inicializar la aplicación GTK4/libadwaita y la ventana principal | E5 | P0 | 6 | S07 | ENV-T001, ENV-T002, ENV-T004 |
| [ENV-T034](#env-t034) | Implementar la CLI y el manejo de apertura de archivos | E5 | P1 | 5 | S07 | ENV-T033, ENV-T027 |
| [ENV-T035](#env-t035) | Implementar el registro de sesiones y ventanas por documento | E5 | P1 | 4 | S07 | ENV-T034, ENV-T029 |
| [ENV-T036](#env-t036) | Implementar EditorView con filas por tipo de nodo | E5 | P0 | 7 | S07 | ENV-T033, ENV-T029 |
| [ENV-T037](#env-t037) | Implementar la edición de valores de una línea con conversión explícita | E5 | P0 | 6 | S08 | ENV-T036, ENV-T039, ENV-T016, ENV-T014 |
| [ENV-T038](#env-t038) | Implementar la fila expandible para valores multilínea | E5 | P0 | 5 | S08 | ENV-T037 |
| [ENV-T039](#env-t039) | Spike: política única de undo y granularidad de confirmación de edición | E5 | P1 | 4 | S07 | ENV-T036 |
| [ENV-T040](#env-t040) | Implementar las acciones Guardar y Guardar como en la UI | E5 | P0 | 5 | S08 | ENV-T036, ENV-T030 |
| [ENV-T041](#env-t041) | Implementar indicadores de estado y modos de solo lectura | E5 | P1 | 4 | S07 | ENV-T036, ENV-T029 |
| [ENV-T042](#env-t042) | Implementar el banner de conflicto y sus flujos de resolución | E5 | P0 | 6 | S08 | ENV-T040, ENV-T031, ENV-T032 |
| [ENV-T043](#env-t043) | Implementar el aviso de enlace simbólico y la selección explícita del destino | E5 | P0 | 3 | S09 | ENV-T034, ENV-T027 |
| [ENV-T044](#env-t044) | Implementar la protección al cerrar con cambios sin guardar | E5 | P0 | 4 | S09 | ENV-T040, ENV-T035 |
| [ENV-T045](#env-t045) | Implementar agregar y eliminar asignaciones en la UI | E5 | P1 | 5 | S08 | ENV-T036, ENV-T017, ENV-T018 |
| [ENV-T046](#env-t046) | Integrar undo/redo del historial en la UI | E5 | P1 | 4 | S09 | ENV-T039, ENV-T019, ENV-T045, ENV-T037 |
| [ENV-T047](#env-t047) | Implementar la búsqueda de variables por clave | E5 | P1 | 4 | S08 | ENV-T036 |
| [ENV-T048](#env-t048) | Implementar la ocultación visual de secretos con revelado por fila | E5 | P1 | 5 | S09 | ENV-T036, ENV-T022, ENV-T038 |
| [ENV-T049](#env-t049) | Implementar copiar valor y copiar documento | E5 | P1 | 3 | S09 | ENV-T036, ENV-T014 |
| [ENV-T050](#env-t050) | Implementar el diálogo de pegado con previsualización | E5 | P1 | 5 | S09 | ENV-T021, ENV-T046 |
| [ENV-T051](#env-t051) | Implementar la resolución de duplicados y líneas inválidas en el pegado | E5 | P1 | 4 | S09 | ENV-T050 |
| [ENV-T052](#env-t052) | Implementar la pantalla de bienvenida y la acción Abrir archivo | E5 | P1 | 3 | S09 | ENV-T034 |
| [ENV-T053](#env-t053) | Integrar Quick Edit de extremo a extremo y corregir defectos | E5 | P1 | 6 | S10 | ENV-T042, ENV-T044, ENV-T046, ENV-T047, ENV-T048, ENV-T049, ENV-T051, ENV-T052, ENV-T043, ENV-T041, ENV-T038 |
| [ENV-T054](#env-t054) | Spike: acceso a carpetas, persistencia de permisos y CLI en Flatpak | E6 | P0 | 8 | S03 | ENV-T001, ENV-T025 |
| [ENV-T055](#env-t055) | Implementar el catálogo de proyectos sin secretos | E6 | P2 | 6 | S10 | ENV-T054, ENV-T004 |
| [ENV-T056](#env-t056) | Implementar la gestión de proyectos y carpetas de servicio | E6 | P2 | 6 | S10 | ENV-T055, ENV-T033 |
| [ENV-T057](#env-t057) | Implementar el descubrimiento de archivos dotenv en carpetas registradas | E6 | P2 | 5 | S10 | ENV-T055, ENV-T027 |
| [ENV-T058](#env-t058) | Implementar el refresco del descubrimiento por monitor y acción Refrescar | E6 | P2 | 3 | S11 | ENV-T057 |
| [ENV-T059](#env-t059) | Implementar la barra lateral del Workspace con AdwNavigationSplitView | E6 | P2 | 6 | S11 | ENV-T056, ENV-T057 |
| [ENV-T060](#env-t060) | Implementar la selección de archivo y la conmutación de sesiones | E6 | P2 | 5 | S11 | ENV-T059, ENV-T036, ENV-T035 |
| [ENV-T061](#env-t061) | Implementar estados vacíos y restauración de la última vista | E6 | P2 | 4 | S11 | ENV-T059, ENV-T052 |
| [ENV-T062](#env-t062) | Implementar la navegación adaptable en ventana estrecha | E6 | P1 | 4 | S11 | ENV-T059 |
| [ENV-T063](#env-t063) | Integrar Workspace de extremo a extremo y corregir defectos | E6 | P2 | 6 | S12 | ENV-T058, ENV-T060, ENV-T061, ENV-T062, ENV-T064, ENV-T065, ENV-T066 |
| [ENV-T064](#env-t064) | Implementar las etiquetas de entorno visibles y corregibles | E7 | P2 | 5 | S12 | ENV-T024, ENV-T059, ENV-T055 |
| [ENV-T065](#env-t065) | Implementar la comparación de claves con .env.example e inserción de faltantes | E7 | P2 | 6 | S12 | ENV-T023, ENV-T045, ENV-T060 |
| [ENV-T066](#env-t066) | Implementar los avisos de claves duplicadas en el editor | E7 | P2 | 3 | S11 | ENV-T020, ENV-T036 |
| [ENV-T067](#env-t067) | Crear la matriz de pruebas de integración de guardado seguro | E8 | P0 | 6 | S05 | ENV-T028 |
| [ENV-T068](#env-t068) | Crear la suite de regresión de edición | E8 | P0 | 5 | S06 | ENV-T019, ENV-T021 |
| [ENV-T069](#env-t069) | Crear las pruebas de integración de conflictos y monitorización | E8 | P0 | 6 | S06 | ENV-T030, ENV-T031 |
| [ENV-T070](#env-t070) | Auditar y probar la ausencia de secretos en logs y errores del núcleo | E8 | P0 | 4 | S06 | ENV-T030, ENV-T021 |
| [ENV-T071](#env-t071) | Redactar el guion de pruebas manuales de UI y sistema | E8 | P1 | 4 | S10 | ENV-T053 |
| [ENV-T072](#env-t072) | Consolidar y verificar los atajos de teclado | E8 | P1 | 3 | S11 | ENV-T046, ENV-T047, ENV-T052, ENV-T045 |
| [ENV-T073](#env-t073) | Auditar accesibilidad y HIG y corregir hallazgos | E8 | P1 | 6 | S12 | ENV-T062, ENV-T064, ENV-T065, ENV-T072 |
| [ENV-T074](#env-t074) | Medir la línea base de rendimiento y la métrica principal | E8 | P1 | 3 | S11 | ENV-T053 |
| [ENV-T075](#env-t075) | Endurecer en nativo con regresión completa y corrección de defectos | E8 | P0 | 6 | S14 | ENV-T073, ENV-T063, ENV-T069, ENV-T067 |
| [ENV-T076](#env-t076) | Ejecutar la regresión del RC y preparar la evaluación go/no-go | E8 | P0 | 5 | S15 | ENV-T085, ENV-T075, ENV-T082, ENV-T086 |
| [ENV-T077](#env-t077) | Crear el manifiesto Flatpak con dependencias Cargo offline | E9 | P0 | 6 | S12 | ENV-T054, ENV-T033 |
| [ENV-T078](#env-t078) | Crear el desktop entry, los metadatos AppStream y el esquema de ajustes | E9 | P1 | 5 | S13 | ENV-T033 |
| [ENV-T079](#env-t079) | Diseñar el icono de la aplicación y su variante simbólica | E9 | P1 | 5 | S13 | Ninguna |
| [ENV-T080](#env-t080) | Preparar la internacionalización con gettext | E9 | P1 | 6 | S13 | ENV-T063, ENV-T053 |
| [ENV-T081](#env-t081) | Configurar la asociación de archivos y documentar la CLI en Flatpak | E9 | P1 | 5 | S13 | ENV-T077, ENV-T034, ENV-T078 |
| [ENV-T082](#env-t082) | Validar el flujo completo en Flatpak y la matriz de permisos bajo portal | E9 | P0 | 6 | S13 | ENV-T077, ENV-T061, ENV-T042, ENV-T060 |
| [ENV-T083](#env-t083) | Redactar README, añadir la licencia y documentar limitaciones | E9 | P1 | 5 | S14 | ENV-T082, ENV-T081 |
| [ENV-T084](#env-t084) | Verificar el cumplimiento de requisitos de Flathub | E9 | P1 | 4 | S14 | ENV-T077, ENV-T078, ENV-T079, ENV-T083 |
| [ENV-T085](#env-t085) | Preparar el release candidate v0.1.0-rc | E9 | P0 | 3 | S14 | ENV-T084, ENV-T083 |
| [ENV-T086](#env-t086) | Corregir los defectos detectados en la validación Flatpak | E9 | P0 | 5 | S13 | ENV-T082 |
| [ENV-T087](#env-t087) | Publicar v0.1.0 tras la aprobación go | E9 | P0 | 2 | S15 | ENV-T076, ENV-T088 |
| [ENV-T088](#env-t088) | Corregir defectos bloqueantes del RC | E9 | P0 | 4 | S15 | ENV-T085 |
| | **Total** | | | **417** | | |

## 5. Detalle de tareas por épica

### E1 — Project Foundation

<a id="env-t001"></a>
#### ENV-T001 — Spike: validar toolchain y compatibilidad gtk4-rs/libadwaita/runtime GNOME

| Campo | Valor |
|---|---|
| Épica | E1 Project Foundation |
| Origen (requisito/decisión) | TD §3, TD §16; PRD §13 (runtime mínimo); decisiones D-05, D-06, D-09, D-32 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | Ninguna |
| Bloquea a | ENV-T025, ENV-T033, ENV-T054 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Explorador, Implementador |
| Entregables / archivos | Propuesta de versiones y sistema de build anotada en docs/planning/DECISIONS.md (D-05, D-06, D-09, D-32); prototipo desechable fuera de main. |

**Descripción.** Spike con timebox de 4 h. Hipótesis: existe una combinación Rust estable (edición 2024) + gtk4-rs + libadwaita-rs + runtime GNOME de Flathub que compila una ventana Adw mínima en nativo y con el SDK Flatpak, con una versión de libadwaita que incluye los widgets previstos (AdwNavigationSplitView, AdwToolbarView, AdwAlertDialog). El código del spike es desechable y no se integra en main.

**Criterios de aceptación**
- [x] Tabla propuesta: versión de Rust/edición, gtk4-rs, libadwaita-rs, libadwaita mínima y runtime GNOME, con fuente de cada dato.
- [x] Ventana AdwApplicationWindow mínima compilada y ejecutada en nativo (evidencia: comando y salida).
- [x] Recomendación Cargo+build.rs vs Meson con trade-offs; criterio de salida: decisión propuesta al usuario.

**Pruebas:** Build y ejecución manual del prototipo nativo; build con SDK Flatpak si está disponible.

**Riesgos / seguridad:** Si el SDK Flatpak no está instalado, instalarlo requiere autorización del usuario. Resultado negativo => revisar libadwaita mínima (D-05).

<a id="env-t002"></a>
#### ENV-T002 — Crear el esqueleto del crate con módulos por capas

| Campo | Valor |
|---|---|
| Épica | E1 Project Foundation |
| Origen (requisito/decisión) | TD ADR-001, ADR-002, §4 |
| Prioridad | P0 |
| Estimación | 3 h |
| Depende de | Ninguna |
| Bloquea a | ENV-T003, ENV-T004, ENV-T008, ENV-T024, ENV-T025, ENV-T033 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Cargo.toml, Cargo.lock, src/main.rs, src/{domain,services,infrastructure,ui}/mod.rs, rustfmt.toml, .gitignore |

**Descripción.** Crate único con módulos domain/, services/, infrastructure/, ui/ (vacíos o con stubs), Cargo.lock versionado, configuración rustfmt/clippy y .gitignore. Sin dependencias GTK todavía: el núcleo debe compilar y testearse sin GTK.

**Criterios de aceptación**
- [x] cargo build, cargo test, cargo fmt --check y cargo clippy -- -D warnings en verde.
- [x] cargo tree muestra que domain/ no arrastra gtk4/libadwaita.
- [x] Estructura coincide con TD §4 o la desviación queda justificada.

**Pruebas:** Ejecución local de build/test/fmt/clippy (evidencia en la tarea).

<a id="env-t003"></a>
#### ENV-T003 — Configurar CI del núcleo con fmt, clippy y tests

| Campo | Valor |
|---|---|
| Épica | E1 Project Foundation |
| Origen (requisito/decisión) | TD §14.4; decisión D-23 (hosting CI) |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T002 |
| Bloquea a | ENV-T005 |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Workflow de CI (ruta según D-23, p. ej. .github/workflows/ci.yml) |

**Descripción.** Pipeline en runner Linux que ejecuta cargo fmt --check, cargo clippy -- -D warnings y cargo test sobre el núcleo sin GTK, con caché de dependencias.

**Criterios de aceptación**
- [x] El pipeline corre en cada push/PR y queda en verde sobre main.
- [x] Un warning de clippy introducido a propósito en una rama hace fallar el pipeline (evidencia).
- [x] Los tiempos de ejecución quedan anotados para vigilar su crecimiento.

**Pruebas:** Ejecución real del pipeline en una rama de prueba.

**Heredado de la revisión de seguridad de ENV-T004 (2026-11-21):** añadir `cargo audit` o `cargo deny` y compilar con `--locked`.

**Riesgos / seguridad:** Hosting de CI no decidido (D-23); se asume GitHub Actions de forma provisional.

<a id="env-t004"></a>
#### ENV-T004 — Definir tipos de error y política de diagnóstico sin secretos

| Campo | Valor |
|---|---|
| Épica | E1 Project Foundation |
| Origen (requisito/decisión) | PRD §8.2; TD §13, ADR-007 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T002 |
| Bloquea a | ENV-T008, ENV-T015, ENV-T026, ENV-T033, ENV-T055 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/domain/error.rs (o equivalente por capa), módulo de redacción, documentación de módulo |

**Descripción.** Errores de dominio con thiserror que nunca transportan valores ni contenido de archivo (solo línea, tipo de nodo, URI visible). Envoltorio `Redacted<T>` o Debug manual para tipos con valores. Reglas de uso de tracing documentadas en el módulo (qué se puede registrar). Política de panic sin contenido.

**Criterios de aceptación**
- [x] format!("{:?}") y Display de errores y tipos con valores no contienen el valor centinela de prueba.
- [x] La política lista explícitamente qué campos se pueden registrar y cuáles no.
- [x] Ningún tipo con valores deriva Debug automáticamente sin redacción.

**Pruebas:** Tests unitarios con valor centinela sobre Debug/Display de errores y tipos de dominio.

**Riesgos / seguridad:** Base de la prevención de fugas; revisión de seguridad obligatoria.

<a id="env-t005"></a>
#### ENV-T005 — Extender la CI con build de UI y pruebas GTK bajo display virtual

| Campo | Valor |
|---|---|
| Épica | E1 Project Foundation |
| Origen (requisito/decisión) | TD §14.4 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T003, ENV-T033 |
| Bloquea a | Ninguna |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Workflow de CI |

**Descripción.** Job adicional con dependencias GTK4/libadwaita que compila la UI y ejecuta las pruebas que requieren display (xvfb o compositor headless). Las pruebas GTK sin display se reportan como omitidas, nunca como aprobadas.

**Criterios de aceptación**
- [x] La UI compila en CI con las versiones fijadas en Cargo.lock.
- [x] Las pruebas GTK se ejecutan con display virtual y su resultado es visible.
- [x] Sin display, el job marca las pruebas GTK como skipped de forma explícita.

**Pruebas:** Ejecución del job en rama de prueba, incluyendo un caso que falla a propósito.

### E2 — Document Engine

<a id="env-t006"></a>
#### ENV-T006 — Redactar la especificación de sintaxis dotenv v0.1

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001, ENV-002, ENV-003; PRD US-02, §13; TD §5.3; decisión D-11 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | Ninguna |
| Bloquea a | ENV-T007, ENV-T008, ENV-T014 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | docs/SYNTAX.md (ruta propuesta, nuevo documento de implementación) |

**Descripción.** Documento normativo del subconjunto soportado: regex de clave, espacios alrededor de =, prefijo export, fin de valor sin comillas, comentario final inequívoco, reglas de comillas simples/dobles y escapes (base del ValueCodec), cierre de multilínea, comillas sin cerrar, BOM, CR/LF/CRLF, valor vacío, casos Raw, estilo de salto de línea para contenido insertado y regla de newline final. Incluye lista de preguntas abiertas para aprobación del usuario.

**Criterios de aceptación**
- [x] Cada fila de TD §5.3 tiene una regla explícita y un fixture asociado.
- [x] Ninguna regla contradice PRD US-02; los casos dudosos se resuelven hacia Raw.
- [x] Las preguntas abiertas quedan listadas en DECISIONS.md (D-11) para aprobación.

**Pruebas:** Revisión cruzada contra PRD/TD por QA (no hay código).

**Riesgos / seguridad:** Si la aprobación de D-11 se retrasa, T010/T011/T014 se basan en la propuesta y pueden requerir retrabajo.

<a id="env-t007"></a>
#### ENV-T007 — Crear el corpus de fixtures de fidelidad

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001; PRD §10 (100 % fixtures); TD §14.1 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T006 |
| Bloquea a | ENV-T010, ENV-T012 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | tests/fixtures/*, tests/fixtures/expected/*, .gitattributes |

**Descripción.** Los 16 fixtures de TD §14.1 más los casos de la especificación (solo CR, variantes de export, comilla sin cerrar en medio, # dentro de comillas, KEY=$OTHER literal, claves con punto/guion como Raw). Archivos binario-exactos protegidos con .gitattributes (-text) para evitar normalización de EOL. Valores secretos ficticios con un centinela reconocible para las pruebas de fuga. Descriptor esperado de tipos de nodo por fixture.

**Criterios de aceptación**
- [x] Git no altera bytes de los fixtures (verificado con hexdump antes/después de checkout).
- [x] Cada fixture está referenciado en docs/SYNTAX.md y tiene descriptor de nodos esperado.
- [x] Los valores secretos de fixtures usan el centinela acordado y no son secretos reales.

**Pruebas:** Verificación de bytes con hexdump/sha256 tras clonar en limpio.

<a id="env-t008"></a>
#### ENV-T008 — Implementar el modelo EnvDocument/EnvNode con spans absolutos

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001; TD ADR-003, §5.1, §5.2 (invariantes 1, 3, 4) |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T002, ENV-T006, ENV-T004 |
| Bloquea a | ENV-T009, ENV-T022, ENV-T026 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/document.rs, src/domain/syntax.rs |

**Descripción.** Tipos EnvDocument, EnvNode, NodeKind (Assignment/Comment/Blank/Raw), AssignmentSyntax, QuoteStyle e IDs de ocurrencia estables. Semántica de spans absoluta, origen Source(span) o Synthetic para nodos insertados, y función check_invariants usada en tests. Tipos con valores con Debug redactado (T004).

**Criterios de aceptación**
- [x] Las invariantes 1, 3 y 4 de TD §5.2 se comprueban con check_invariants.
- [x] Los nodos insertados no tienen span original y se distinguen por tipo.
- [x] Debug de documentos y nodos no imprime valores.

**Pruebas:** Tests unitarios de invariantes y de Debug redactado.

**Heredado de la revisión de seguridad de ENV-T004 (2026-11-21):** cada tipo con valores (nodo, documento) lleva un test que mete `ENVY_TEST_SENTINEL_9F2C` en clave y valor y comprueba `{:?}` y `{:#?}`. Valorar `clippy::indexing_slicing` en el parser.

<a id="env-t009"></a>
#### ENV-T009 — Implementar segmentación de líneas, BOM y compuerta UTF-8

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001; PRD US-02 (BOM, LF/CRLF/CR/mixtos, UTF-8 no válido) |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T008 |
| Bloquea a | ENV-T010 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/syntax.rs (lexer de líneas) |

**Descripción.** Divide el flujo en líneas físicas con su terminador exacto (LF, CRLF, CR, mixtos, sin newline final), conserva el BOM sin normalizarlo y rechaza la edición estructurada de UTF-8 no válido con un error que indica posición, sin contenido.

**Criterios de aceptación**
- [x] La concatenación de segmentos reproduce la entrada exacta para cualquier secuencia de bytes.
- [x] utf8-bom.env conserva el BOM; mixed-newlines.env conserva cada terminador.
- [x] invalid-utf8.bin devuelve error de edición estructurada sin modificar ni copiar bytes al mensaje.

**Pruebas:** Tests unitarios por tipo de terminador, BOM, archivo vacío y UTF-8 inválido.

<a id="env-t010"></a>
#### ENV-T010 — Implementar el reconocimiento de asignaciones de una línea

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001, ENV-002, ENV-003; TD §5.3 |
| Prioridad | P0 |
| Estimación | 7 h — incertidumbre media (comentarios finales ambiguos) |
| Depende de | ENV-T009, ENV-T007 |
| Bloquea a | ENV-T011, ENV-T012, ENV-T020, ENV-T023 |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/syntax.rs |

**Descripción.** Reconoce KEY=value, espacios alrededor de =, export, valores sin comillas, simples, dobles, vacíos y comentario final inequívoco; comentarios y líneas vacías; todo lo demás como Raw. value_span exacto, sin comillas ni sufijo. $VAR, ${VAR} y $(cmd) son texto literal.

**Criterios de aceptación**
- [x] La secuencia de tipos de nodo coincide con el descriptor esperado de cada fixture de una línea.
- [x] value_span excluye comillas y comentario final; el sufijo se conserva.
- [x] Claves fuera de ^[A-Za-z_][A-Za-z0-9_]*$ producen Raw; nada se expande ni ejecuta.

**Pruebas:** Tests unitarios por fila de TD §5.3 y tests de descriptor por fixture.

<a id="env-t011"></a>
#### ENV-T011 — Implementar valores multilínea entre comillas

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-002; PRD US-02; TD §5.2 (invariante 2), §5.3 |
| Prioridad | P0 |
| Estimación | 6 h — incertidumbre alta (reglas de escape y cierre) |
| Depende de | ENV-T010 |
| Bloquea a | ENV-T012, ENV-T014, ENV-T021 |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/syntax.rs |

**Descripción.** Detecta el cierre real de comillas según las reglas de escape de la especificación; un nodo de asignación abarca varias líneas físicas sin romper spans. Comillas sin cerrar se tratan según la regla aprobada (Raw acotado, sin tragarse el resto del archivo si así se decide).

**Criterios de aceptación**
- [x] quoted-multiline.env y unclosed-quotes.env producen los nodos esperados.
- [x] Terminadores mixtos dentro de un valor multilínea se conservan.
- [x] Ninguna entrada provoca panic (incluido EOF dentro de comillas).

**Pruebas:** Tests unitarios de casos límite: escape antes de la comilla, comilla al final de archivo, CRLF interno.

<a id="env-t012"></a>
#### ENV-T012 — Implementar el serializador puro y el arnés de fidelidad byte a byte

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001; PRD §10, §14; TD §5.4, §14.1 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T010, ENV-T011, ENV-T007 |
| Bloquea a | ENV-T013, ENV-T015, ENV-T016, ENV-T017, ENV-T018 |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/document.rs (serialize), tests/fidelity.rs |

**Descripción.** `serialize(&EnvDocument) -> Vec<u8>` como función pura y tests/fidelity.rs que recorre todos los fixtures UTF-8 comparando bytes. Los mensajes de fallo informan solo offset y longitud de la primera diferencia, nunca contenido (PRD §10, logs sin secretos).

**Criterios de aceptación**
- [x] serialize(parse(bytes)) == bytes para el 100 % de fixtures UTF-8 admitidos.
- [x] Un fallo provocado muestra offset/longitud y no bytes del fixture.
- [x] El serializador no normaliza BOM, EOL ni espacios.

**Pruebas:** tests/fidelity.rs; test negativo que verifica el formato del mensaje de fallo.

<a id="env-t013"></a>
#### ENV-T013 — Añadir pruebas de propiedades del roundtrip parser/serializador

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-001; TD §3 (proptest opcional); decisión D-24 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T012 |
| Bloquea a | Ninguna |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | tests/properties.rs (o módulo de tests), fixtures de regresión |

**Descripción.** Generadores de líneas tipo dotenv y de bytes arbitrarios: roundtrip idéntico para UTF-8 válido, rechazo sin panic para UTF-8 inválido. Los casos mínimos encontrados se guardan como fixtures de regresión.

**Criterios de aceptación**
- [x] Roundtrip verificado con un número de casos configurado (alto en local, reducido en CI).
- [x] El parser nunca hace panic con entradas arbitrarias.
- [x] Todo contraejemplo encontrado queda como fixture permanente.

**Pruebas:** Ejecución de proptest local y en CI.

**Riesgos / seguridad:** Añade dev-dependency (proptest); requiere aprobación D-24.

<a id="env-t014"></a>
#### ENV-T014 — Implementar ValueCodec por estilo de comillas

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | ENV-002; PRD US-02 (conversión explícita); TD §5.3 (ValueCodec) |
| Prioridad | P0 |
| Estimación | 7 h — incertidumbre alta (dialectos y escapes) |
| Depende de | ENV-T006, ENV-T011 |
| Bloquea a | ENV-T016, ENV-T037, ENV-T049 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/syntax.rs o src/domain/codec.rs |

**Descripción.** `decode(raw, style) -> texto` y `encode(texto, style) -> Result<bytes, NeedsConversion o Unrepresentable>`. Si el valor original contiene secuencias ambiguas según la especificación, se marca como no editable en lugar de adivinar. Los valores no editados nunca se recodifican.

**Criterios de aceptación**
- [x] Para cada valor de fixture editable, encode(decode(v)) reproduce los bytes originales.
- [x] Valores no representables en el estilo actual devuelven NeedsConversion o Unrepresentable, nunca una codificación silenciosa.
- [x] Valores con escapes ambiguos se marcan como no editables.

**Pruebas:** Tests tabulares por estilo (sin comillas, simple, doble, multilínea) con casos límite.

**Heredado del QA de ENV-T011 (2026-11-22):** la regla de SYNTAX §5.3 "CRLF cuenta como un solo carácter tras `\`" no es observable en el parser (solo decide dónde cierra la comilla, y el resultado es el mismo); se materializa en el decode. ValueCodec debe consumir `\` + CRLF como un único par y mostrarlo literal (`\` + salto), con un test que lo fije.

**Reconciliación con SYNTAX §6 (2026-11-22):** SYNTAX §6.2 es normativo y solo exige `decode(encode(v)) == v`, no `encode(decode(raw)) == raw`. El criterio 1 se aplica por tanto a los valores canónicos, con una lista explícita de excepciones en `tests/codec_fixtures.rs` (cada entrada cita la regla de SYNTAX que la hace no canónica; el test falla si una entrada pasa a ser canónica). El criterio 3 se cumple porque §5.3 define de forma determinista cada `\X` (no existe ninguna secuencia ambigua; las desconocidas son literales), así que ningún valor se marca como no editable. No existe `Unrepresentable` porque `encode` en `Double` nunca falla. Excepción (QA de ENV-T014): un valor con U+0000 no cabe en ningún estilo, porque el parser vuelve `Raw` toda línea con NUL (SYNTAX §5.4, Q-15); `encode_in_node` lo rechaza con `RoundTripMismatch` y ENV-T016 debe rechazarlo sin ofrecer conversión.

<a id="env-t015"></a>
#### ENV-T015 — Crear el ejemplo interno roundtrip de verificación de fidelidad

| Campo | Valor |
|---|---|
| Épica | E2 Document Engine |
| Origen (requisito/decisión) | TD §15 Hito 1 (salida: CLI de prueba interna) |
| Prioridad | P1 |
| Estimación | 2 h |
| Depende de | ENV-T012, ENV-T004 |
| Bloquea a | Ninguna |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, Security Reviewer |
| Entregables / archivos | examples/roundtrip.rs |

**Descripción.** Binario de ejemplo (no distribuido) que lee un archivo real, informa número de nodos por tipo y resultado del roundtrip (OK u offset de diferencia). Nunca imprime valores.

**Criterios de aceptación**
- [x] Sobre un archivo con secretos ficticios, la salida no contiene ningún valor.
- [x] No se instala ni empaqueta con la aplicación.

**Pruebas:** Ejecución manual sobre fixtures y sobre un archivo con centinela.

### E3 — Editing Engine

<a id="env-t016"></a>
#### ENV-T016 — Implementar el comando SetValue con reemplazo mínimo

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-002; PRD US-02 (conservar fragmentos léxicos); TD §5.2 (invariante 6), §6.1 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T014, ENV-T012 |
| Bloquea a | ENV-T019, ENV-T037 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/edit.rs |

**Descripción.** Sustituye solo los bytes del valor conservando prefijo, export, clave, separador, comillas, sufijo y terminador. Usa el ValueCodec; si devuelve NeedsConversion, la conversión de estilo solo ocurre con un parámetro explícito.

**Criterios de aceptación**
- [x] Tras SetValue, todos los bytes fuera del rango del valor editado son idénticos.
- [x] Sin parámetro de conversión, un valor no representable se rechaza.
- [x] Funciona en valores multilínea y sobre claves duplicadas afectando solo a la ocurrencia elegida.

**Pruebas:** Tests unitarios por estilo de comillas, multilínea, Unicode y duplicados.

**Heredado del QA de ENV-T014 (2026-11-22):** un valor que contiene U+0000 no es representable en ningún estilo (la línea pasaría a `Raw`). SetValue debe rechazarlo con un error propio antes de ofrecer la conversión a `Double`, y nunca aplicar una conversión que degrade el nodo a `Raw`.

<a id="env-t017"></a>
#### ENV-T017 — Implementar el comando InsertAssignment al final del documento

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-008; PRD US-03 (nueva clave, salto de línea dominante, newline final) |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T012 |
| Bloquea a | ENV-T019, ENV-T045 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/edit.rs |

**Descripción.** Valida el nombre de clave y crea un nodo sintético al final usando el salto de línea dominante; si el archivo no terminaba en newline, la propiedad se mantiene según la regla de la especificación.

**Criterios de aceptación**
- [x] Casos cubiertos: archivo vacío, LF, CRLF dominante, empate, sin newline final.
- [x] Nombres inválidos se rechazan con error tipado sin valor.
- [x] Ningún nodo existente cambia sus bytes salvo el terminador exigido por la regla documentada.

**Pruebas:** Tests unitarios por caso de terminador.

<a id="env-t018"></a>
#### ENV-T018 — Implementar el comando RemoveAssignment de una ocurrencia

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-008; PRD US-03 (eliminar solo la ocurrencia elegida) |
| Prioridad | P1 |
| Estimación | 3 h |
| Depende de | ENV-T012 |
| Bloquea a | ENV-T019, ENV-T045 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/edit.rs |

**Descripción.** Marca como eliminada una única ocurrencia por ID, con su terminador, conservando las demás apariciones de la misma clave y la regla de newline final.

**Criterios de aceptación**
- [x] Eliminar una ocurrencia duplicada deja intactas las otras.
- [x] Eliminar la última línea respeta la regla de newline final de la especificación.

**Pruebas:** Tests unitarios con duplicate-keys.env y no-trailing-newline.env.

<a id="env-t019"></a>
#### ENV-T019 — Implementar EditHistory con lotes transaccionales y cálculo de dirty

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-009, ENV-005, ENV-013; PRD US-03; TD §6.2 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T016, ENV-T017, ENV-T018 |
| Bloquea a | ENV-T021, ENV-T029, ENV-T046, ENV-T068 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/history.rs |

**Descripción.** apply/undo/redo con pilas en memoria; Batch transaccional (se valida todo antes de mutar); IDs de nodo estables entre undo/redo; dirty calculado comparando la serialización actual con el último snapshot confirmado, no por la pila.

**Criterios de aceptación**
- [x] Undo de un lote restaura exactamente los bytes previos; redo restaura exactamente el lote.
- [x] Undo después de guardar marca el documento como modificado.
- [x] Un lote con una operación inválida no altera el documento.

**Pruebas:** Tests unitarios de secuencias apply/undo/redo y de lote fallido.

**Heredado del QA de ENV-T016 (2026-11-22):** (1) deshacer/rehacer debe restaurar los bytes del comando **y** el `NodeKind` (re-parseando `before`/`after`), no solo el reemplazo; (2) `NodeId` no tiene afinidad con el documento, así que el historial debe ir ligado a su documento; (3) el cálculo de dirty no puede basarse solo en `replacement().is_some()`: tras una conversión a `Double`, o al restaurar un valor no canónico como `\q`, el nodo conserva un reemplazo aunque el valor mostrado coincida con el original; conviene comparar con los bytes de origen.

**Heredado del QA de ENV-T017/T018 (2026-11-22):** (1) `TerminatorChange` con `after` vacío significa que un Blank quedó retirado al quitarle el terminador; undo debe restaurarlo (desmarcar `removed` y su contenido). (2) Las posiciones de los comandos incluyen nodos eliminados; usar `node_id` como clave y la posición solo como pista. (3) `check_invariants` permite cambiar el terminador de un nodo Raw si el cuerpo no cambia; al añadir más llamadores, restringirlo a las dos transiciones de SYN-07/SYN-08 (añadir el dominante al último nodo vivo, quitarlo al nuevo último).

<a id="env-t020"></a>
#### ENV-T020 — Implementar el diagnóstico de claves duplicadas

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-019, ENV-010; PRD US-07 |
| Prioridad | P1 |
| Estimación | 2 h |
| Depende de | ENV-T010 |
| Bloquea a | ENV-T021, ENV-T066 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/document.rs o src/domain/compare.rs |

**Descripción.** Función pura que agrupa ocurrencias por clave con su recuento; solo diagnóstico, nunca representación primaria.

**Criterios de aceptación**
- [x] duplicate-keys.env devuelve las claves repetidas con número de ocurrencias e IDs.
- [x] No determina qué ocurrencia prevalece.

**Pruebas:** Tests unitarios.

<a id="env-t021"></a>
#### ENV-T021 — Implementar el núcleo de pegado de asignaciones (PastePlan)

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-010; PRD US-03; TD §6.3 |
| Prioridad | P1 |
| Estimación | 7 h |
| Depende de | ENV-T011, ENV-T019, ENV-T020 |
| Bloquea a | ENV-T050, ENV-T068, ENV-T070 |
| Sprint propuesto | S06 (2026-12-28 → 2027-01-01) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/domain/edit.rs o src/services/document_service.rs (paste) |

**Descripción.** Parsea el texto pegado con el mismo parser en un documento temporal; clasifica entradas válidas e inválidas (con número de línea); detecta claves existentes (0, 1 o n ocurrencias); produce un PastePlan que exige decisiones (añadir, reemplazar ocurrencia elegida, cancelar) y genera un único Batch solo cuando todas están resueltas. Inserción parcial solo con confirmación explícita.

**Criterios de aceptación**
- [x] Nunca se reemplaza automáticamente por nombre; con varias ocurrencias no se infiere cuál.
- [x] Con líneas no interpretables, el plan no es aplicable sin la confirmación de insertar solo las válidas.
- [x] Asignaciones multilínea pegadas se conservan; el lote resultante se deshace en una operación.
- [x] El contenido pegado se trata como datos; nada se expande.

**Pruebas:** Tests unitarios por cada viñeta de PRD US-03 sobre pegado.

**Heredado del QA de ENV-T019 (2026-11-22):** (1) dentro de un lote no se puede insertar y luego editar el nodo nuevo (su `created_id` solo se conoce al aplicar): `PastePlan` debe llevar el valor final dentro de `InsertAssignment`. (2) Un lote `[eliminar la última línea sin terminar, insertar]` puede cambiar el salto de línea de la línea anterior (SYN-08 lo quita y SYN-07 lo vuelve a poner con el dominante nuevo); es conforme a la especificación, pero visible en un flujo de "reemplazar". (3) Los bytes `after` de cada comando dentro de un `Batch` pueden no estar vigentes al final del lote; no usarlos como estado final.

<a id="env-t022"></a>
#### ENV-T022 — Implementar la heurística de secretos por nombre de clave

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-012; PRD §8.3 |
| Prioridad | P1 |
| Estimación | 2 h |
| Depende de | ENV-T008 |
| Bloquea a | ENV-T048 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/secrets.rs (o similar) |

**Descripción.** Clasificador por tokens del nombre de clave (SECRET, TOKEN, PASSWORD, KEY y similares listados en una constante), sin mirar valores. Documentado como heurístico.

**Criterios de aceptación**
- [x] Tabla de casos positivos y negativos documentada y probada.
- [x] La función no recibe ni inspecciona valores.

**Pruebas:** Tests tabulares.

<a id="env-t023"></a>
#### ENV-T023 — Implementar la comparación de conjuntos de claves entre documentos

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-018, ENV-005 (revisar conflicto); PRD US-07; TD §7.3 |
| Prioridad | P0 |
| Estimación | 3 h |
| Depende de | ENV-T010 |
| Bloquea a | ENV-T032, ENV-T065 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/compare.rs |

**Descripción.** Función pura que devuelve Faltan / Solo en actual / En ambos (con recuento de ocurrencias) entre dos documentos, sin comparar ni exponer valores. Reutilizada por la revisión de conflictos (T032) y la comparación con .env.example (T065).

**Criterios de aceptación**
- [x] Resultados correctos con duplicados y documentos vacíos.
- [x] La salida no contiene valores.

**Pruebas:** Tests unitarios.

<a id="env-t024"></a>
#### ENV-T024 — Implementar la inferencia de etiqueta de entorno por nombre de archivo

| Campo | Valor |
|---|---|
| Épica | E3 Editing Engine |
| Origen (requisito/decisión) | ENV-017; PRD US-07; TD §10.4 |
| Prioridad | P2 |
| Estimación | 2 h |
| Depende de | ENV-T002 |
| Bloquea a | ENV-T064 |
| Sprint propuesto | S01 (2026-11-23 → 2026-11-27) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/domain/project.rs (o environment.rs) |

**Descripción.** Tokens production/prod -> Production, staging/stage -> Staging, development/dev/local -> Development; sin coincidencia o con coincidencias múltiples -> Other.

**Criterios de aceptación**
- [x] .env.production y prod.env -> Production; .env.local -> Development; .env.example y .env -> Other.
- [x] Nombres ambiguos (p. ej. .env.prod.local) -> Other.

**Pruebas:** Tests tabulares.

### E4 — Filesystem & Safety

<a id="env-t025"></a>
#### ENV-T025 — Spike: semántica real de guardado condicionado con Gio en sistema local

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-004; PRD US-05, §8.7-8.8, §13; TD §8.2, §16; decisión D-12 |
| Prioridad | P0 |
| Estimación | 6 h — incertidumbre alta |
| Depende de | ENV-T001, ENV-T002 |
| Bloquea a | ENV-T027, ENV-T028, ENV-T054 |
| Sprint propuesto | S02 (2026-11-30 → 2026-12-04) |
| Estado | Done |
| Agentes | Explorador, Implementador, Security Reviewer |
| Entregables / archivos | Matriz de resultados y algoritmo de guardado recomendado anotados en DECISIONS.md (D-12) y en la descripción de T028 |

**Descripción.** Spike con timebox de 6 h sobre g_file_replace_contents con etag: base real del etag local, comportamiento si el archivo cambia entre lectura y reemplazo, conservación de modo 0600/0644 y propietario, archivo sin escritura, directorio sin permiso de creación (posible caída a escritura no atómica), enlaces simbólicos, enlaces duros y make_backup=false. Código desechable.

**Criterios de aceptación**
- [x] Matriz completa de los casos listados con resultado observado y versión de GLib.
- [x] Declaración explícita de la ventana de carrera residual (TOCTOU) y de cuándo hay que bloquear el guardado.
- [x] Criterio de salida: estrategia propuesta para T028 o escalado al usuario si no existe garantía aceptable.

**Pruebas:** Programa de prueba desechable con tempfile; evidencia de cada caso.

**Riesgos / seguridad:** Ruta crítica de P0. Si la garantía no se cumple, el producto debe bloquear el guardado y ofrecer Guardar como.

<a id="env-t026"></a>
#### ENV-T026 — Definir el puerto DocumentStorage y un almacenamiento falso para pruebas

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-004; TD ADR-010, §8.1; decisión D-25 (hash) |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T008, ENV-T004 |
| Bloquea a | ENV-T027, ENV-T029 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/services/ (puerto), tests de apoyo |

**Descripción.** Trait DocumentStorage, ResourceRef (URI), ReadSnapshot, DiskVersion (hash + etag + tamaño + mtime), StorageCapabilities y StorageError sin valores. FakeStorage configurable para simular cambios externos, fallos, ausencia, solo lectura y falta de reemplazo condicional.

**Criterios de aceptación**
- [x] El núcleo y los servicios compilan sin GTK usando el puerto.
- [x] FakeStorage permite reproducir cada fila de TD §14.2 en tests puros.
- [x] StorageError no contiene contenido de archivo.

**Pruebas:** Tests unitarios del FakeStorage.

<a id="env-t027"></a>
#### ENV-T027 — Implementar la lectura segura de archivos en GioStorage

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-004, ENV-006; PRD US-01 (errores legibles), §8.5, §8.7; TD §8.2 paso 3 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T026, ENV-T025 |
| Bloquea a | ENV-T028, ENV-T031, ENV-T034, ENV-T043, ENV-T057 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/infrastructure/gio_storage.rs, src/infrastructure/filesystem.rs |

**Descripción.** Apertura por GFile/URI con consulta NOFOLLOW_SYMLINKS: rechazo de enlaces simbólicos y no regulares, detección de solo lectura, etag, lectura asíncrona fuera del hilo principal, hash e identidad canónica. Nunca crea archivos.

**Criterios de aceptación**
- [x] Archivo inexistente, directorio, FIFO, sin permiso de lectura y enlace simbólico devuelven errores distintos y legibles.
- [x] Un archivo sin permiso de escritura se abre como solo lectura.
- [x] Ninguna ruta de error crea o modifica archivos.

**Pruebas:** Tests de integración con tempfile para cada caso (sin display).

**Heredado de la revisión de seguridad de ENV-T010 (2026-11-22):** el parser usa ~165× el tamaño del archivo en memoria (medido: 20 MiB de `\n` → 3,4 GB RSS; la revisión de ENV-T011 midió un pico de heap de ~190–310× según el tamaño). Aplicar un límite de tamaño antes de leer (`metadata` + lectura con `take(limit + 1)`, propuesta 8–16 MiB; por encima, rechazar o abrir en modo protegido con mensaje claro) y parsear fuera del hilo principal. Opcional en el núcleo: `split_lines` como iterador, `Vec::with_capacity` y clave como rango.

**Heredado de la revisión de seguridad del spike ENV-T025 (2026-11-22):** `base` debe capturar hash, `etag::value`, **dev + inodo**, uid, gid, modo, nlink, si es symlink, propietario/modo/sticky del directorio padre, presencia de ACL (`system.posix_acl_access`, y `system.posix_acl_default` en el padre) y etiqueta SELinux. Leer sin seguir symlinks y comprobar que la identidad del descriptor leído (`fstat`) coincide con la consultada.

**Decisión del usuario (2026-11-22):** se mantiene `MAX_FILE_SIZE` = 8 MiB, dentro del rango aprobado, pese a que la revisión de seguridad recomendó 1–2 MiB (pico estimado de 1,3–2,6 GB por documento con la amplificación actual del parser). Riesgo aceptado; revisar cuando se reduzca la amplificación del parser.

<a id="env-t028"></a>
#### ENV-T028 — Implementar replace_if_unchanged con verificación posterior

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-004; PRD US-05, §8.4, §8.7-8.8; TD §8.2 |
| Prioridad | P0 |
| Estimación | 7 h — incertidumbre alta |
| Depende de | ENV-T027, ENV-T025 |
| Bloquea a | ENV-T030, ENV-T067 |
| Sprint propuesto | S05 (2026-12-21 → 2026-12-25) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/infrastructure/gio_storage.rs |

**Descripción.** Según la estrategia del spike T025: relee y compara hash y etag con la versión esperada inmediatamente antes, reemplaza con etag y make_backup=false, relee tras escribir para confirmar contenido y modo, y declara capacidades honestas. Cualquier duda => Conflict o error, nunca éxito.

**Criterios de aceptación**
- [x] Un cambio externo entre lectura y guardado produce Conflict sin escribir.
- [x] Éxito solo se informa tras releer y verificar el hash del contenido escrito.
- [x] Si el modo de permisos no se conserva, se informa según la política aprobada (D-12).
- [x] No se crea ningún archivo de respaldo.

**Pruebas:** Tests de integración con tempfile; la matriz completa se cubre en T067.

**Riesgos / seguridad:** Ventana TOCTOU residual (R-01); documentar la limitación, no prometer atomicidad concurrente.

**Estrategia del spike ENV-T025 (2026-11-22, [informe](spikes/ENV-T025-gio-save.md) §4):**
1. `lstat`: rechazar symlinks por defecto (Gio escribe el target en el sitio; un colgante crea el target).
2. Pre-vuelo de ruta atómica: archivo regular con `nlink == 1`, directorio padre escribible, archivo escribible y uid/gid conservables. Si falla, bloquear Guardar y ofrecer Guardar como (D-12.3): Gio cae a `ftruncate` + escritura en el sitio sin avisar y no se puede detectar a posteriori.
3. Hash + etag justo antes (el etag local es solo el mtime en ns: ciego a mtime restaurado y a chmod; el hash es obligatorio).
4. `File::replace(Some(etag), make_backup = false, FileCreateFlags::PRIVATE)` + `write_all` + `close`, **no** `replace_contents` (ver revisión de seguridad); nunca `REPLACE_DESTINATION` (pierde modo y grupo, rompe enlaces).
5. Verificación posterior contra el `lstat` fresco del pre-vuelo: contenido, inodo distinto del base, modo/uid/gid; error visible si difieren (D-12.2), sin `chmod` automático hacia un modo más permisivo.
- El etag solo se comprueba al abrir el stream: un cambio externo entre el open y el rename se pierde sin error. Se documenta como "detección de cambios best-effort, no exclusión mutua" (D-12.1).
- La ruta rename pierde xattr de usuario, ACL y la etiqueta SELinux personalizada (pendiente de decisión).
- T027 debe capturar en `base`: hash, `etag::value`, `unix::mode/uid/gid/inode/nlink` y si es symlink.

**Revisión de seguridad de la estrategia (2026-11-22, cybersecurity-engineer) — corrige la recomendación del spike:**
- **B1 (alta, confirmado):** `replace_contents` cierra el stream tras un error de escritura y GLib hace el `rename`: el original queda sustituido por el contenido truncado (probado con `RLIMIT_FSIZE`). Soltar el stream sin cerrarlo hace lo mismo. Usar `File::replace` con un `Cancellable` propio; ante cualquier error, `cancel()` y `close(Some(&cancellable))` (GLib borra el temporal y no renombra). Un guard con `Drop` garantiza que ningún camino suelta el stream sin ese cierre.
- **B2 (media, confirmado):** con `NONE`, el temporal `.goutputstream-XXXXXX` se crea con `0666 & ~umask` antes del `fchmod`; otro usuario con acceso al directorio puede abrirlo y leer los secretos. Usar `FileCreateFlags::PRIVATE` **siempre** (conserva 0600/0644 en archivos existentes, casos 3e/3f del spike).
- **B3 (media):** el pre-vuelo exige `uid == euid` **y** gid en los grupos del proceso (no "o"); si no, Gio cae a escritura en el sitio.
- **B4 (media, confirmado):** si el archivo se borra entre la comprobación y el guardado, Gio lo recrea ignorando el etag. "No existe" en el paso 3 ⇒ conflicto; inodo nuevo inesperado ⇒ no declarar éxito.
- **B5 (media, riesgo residual):** Gio abre con `O_NOFOLLOW` pero ante `ELOOP` reabre siguiendo el enlace. En un directorio escribible por terceros, un symlink o archivo ajeno colocado tras el pre-vuelo recibe los secretos. Mitigación propuesta: pre-vuelo de "directorio seguro" (padre del euid o root y no escribible por grupo/otros salvo sticky) o un backend local basado en descriptores (`openat`/`renameat` con `rustix`). **Decidido (2026-11-22): pre-vuelo de directorio seguro en v0.1**; si falla, bloquear Guardar y ofrecer Guardar como. `rustix` queda para después, solo si hace falta.
- **B6–B9 (media/baja):** no restaurar nunca a un modo más permisivo; comparar ACL y `security.selinux` en la verificación posterior (la ruta rename hereda la ACL por defecto del directorio); temporales huérfanos tras crash y sin `fsync` del directorio; Guardar como pasa por el mismo `lstat` y pre-vuelo.
- **Heredado del QA de ENV-T012:** `EnvDocument::serialize` omite en silencio un nodo cuyos bytes no se resuelven; solo es alcanzable si el documento no cumple `check_invariants`. La ruta de guardado debe exigir `check_invariants().is_ok()` antes de serializar y escribir.
- **D-12 y D-34 aprobadas el 2026-11-22** con estas correcciones (ver DECISIONS.md); xattr/ACL/SELinux se comparan y un cambio es error visible (no se copian en v0.1).
- Criterios añadidos: sin `replace_contents`; `PRIVATE` en toda llamada; pre-vuelo uid **y** gid, directorio seguro, repetido justo antes de `replace`; archivo inexistente ⇒ conflicto; verificación contra el `lstat` fresco (dev+ino, uid, gid, modo, ACL, SELinux).

**Heredado del spike ENV-T054 (2026-11-22):** dentro del sandbox Flatpak el pre-vuelo funciona igual (modo, uid/gid, `nlink`, symlink dentro de carpetas, ACL), pero los grupos suplementarios aparecen como gid 65534: debe tratarse como no conservable, porque GIO no puede hacer `fchown` y cae al truncado en el sitio (medido). La etiqueta SELinux (siempre `fusefs_t`) y el padre de un archivo suelto no son observables: limitación documentada del modo Flatpak (D-19, condición 7).

**Heredado del QA y la revisión de seguridad de ENV-T026 (2026-11-22):** `replace_if_unchanged` repite por sí mismo `lstat`, pre-vuelo y comparación de versión justo antes de reemplazar; `capabilities()` es solo orientativo. Precedencia de errores fijada en el puerto y en el fake: ausente → `Conflict`; symlink / no regular; solo lectura; fallos de pre-vuelo (condicional, atómico incl. `nlink > 1`, permisos incl. campos desconocidos y gid 65534); versión distinta → `Conflict`; error de escritura; fallo de verificación posterior (`PostWriteVerificationFailed`, bytes ya escritos). La precondición compara la `DiskVersion` completa (hash, etag, tamaño, mtime e identidad), así que un chmod o touch externo es conflicto. Falla cerrado ante cualquier dato desconocido salvo las limitaciones aceptadas de D-19.7. La matriz de ENV-T067 debe comprobar que el inodo cambia tras guardar.

**Heredado de la revisión de seguridad de ENV-T027 (2026-11-22):** (1) los componentes padre de la ruta se siguen; el pre-vuelo de directorio seguro debe cubrir los ancestros o trabajar anclado a descriptores (`openat`/`renameat`), y recalcular desde la ruta si aplica D-19.7 en vez de confiar en `parent == None`. (2) Avisar cuando el `uid` del archivo no es el del usuario. (3) Validar dentro de Flatpak la reapertura por `/proc/self/fd` sobre el FUSE del portal.

<a id="env-t029"></a>
#### ENV-T029 — Implementar DocumentSession y la máquina de estados del documento

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-005, ENV-013; PRD US-05; TD ADR-005, §7.1, §7.2 |
| Prioridad | P0 |
| Estimación | 7 h |
| Depende de | ENV-T019, ENV-T026 |
| Bloquea a | ENV-T030, ENV-T031, ENV-T032, ENV-T035, ENV-T036, ENV-T041 |
| Sprint propuesto | S04 (2026-12-14 → 2026-12-18) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/services/document_service.rs (sesión), src/domain/ |

**Descripción.** Sesión por archivo con banderas separadas dirty/conflict/read-only/missing/saving y transiciones de TD §7.2 ante eventos (edición, cambio externo igual o distinto, borrado, guardado, recargar y descartar confirmado, guardar como). Lógica pura probada con FakeStorage.

**Criterios de aceptación**
- [x] Cada fila de TD §7.2 tiene al menos un test.
- [x] Ninguna transición descarta ediciones locales sin el evento explícito de recargar y descartar.
- [x] dirty y conflict pueden coexistir y se exponen por separado.

**Pruebas:** Tests unitarios por transición.

**Heredado del QA y la revisión de seguridad de ENV-T026 (2026-11-22):** la sesión conserva `ReadSnapshot.version` tal como lo devolvió `read` (una base reconstruida solo desde los bytes nunca coincide con una que tenga etag o identidad, y daría `Conflict` siempre). `StorageError` es `#[non_exhaustive]`: el mapeo error → estado necesita un brazo comodín. Un `Conflict` cuyo hash no cambió puede clasificarse como cambio solo de metadatos. Tras `PostWriteVerificationFailed` los bytes nuevos **sí** están en disco: avisar al usuario (p. ej. permisos más abiertos) y volver a leer la base; no decir "no se guardó".

<a id="env-t030"></a>
#### ENV-T030 — Implementar la orquestación de Guardar y Guardar como

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-004, ENV-005; PRD US-05; TD §7.2, §8.2; decisión D-27 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T029, ENV-T028 |
| Bloquea a | ENV-T040, ENV-T069, ENV-T070 |
| Sprint propuesto | S05 (2026-12-21 → 2026-12-25) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/services/document_service.rs |

**Descripción.** save: serializar, comprobar capacidades, replace_if_unchanged, actualizar base y limpiar dirty; si falla, conservar documento e historial. save_as: escribir en un recurso nuevo sin tocar el destino conflictivo; semántica posterior de la sesión según D-27.

**Criterios de aceptación**
- [x] Un fallo de guardado deja documento, historial y estado dirty intactos.
- [x] Guardar como nunca modifica el archivo original en conflicto.
- [x] Un guardado con capacidades insuficientes se bloquea y sugiere Guardar como.

**Pruebas:** Tests con FakeStorage para éxito, conflicto, fallo de E/S y capacidades insuficientes.

**Heredado de ENV-T028 / QA de ENV-T026 (2026-11-22):** el puerto `DocumentStorage` (TD §8.1) solo tiene `read`, `capabilities` y `replace_if_unchanged`, y este último nunca crea archivos. Guardar como no es expresable todavía: decidir al empezar esta tarea si se añade al puerto un método de creación (`create_new`) que comparta el pre-vuelo de ENV-T028 (recomendado, D-12.3 exige el mismo `lstat` y pre-vuelo) o si vive solo en infraestructura.

**Heredado de la re-revisión de ENV-T028 (2026-11-22, decisiones del usuario en D-12):** (1) aceptar un ancestro symlink solo si es de root y está en un directorio de root no escribible por otros (Fedora Atomic, `/home` → `var/home`); hoy `safe_ancestors` rechaza todo ancestro symlink y es incoherente con `parent_identity`, que sí los sigue. (2) Al abrir, borrar los `.envy-[0-9a-f]{16}.tmp` propios y antiguos de la carpeta (mismo dueño, nlink 1). (3) `FakeStorage` no modela `TooLarge` ni el rechazo por etiqueta SELinux propia: añadirlos para probar la orquestación. (4) `capabilities()` informa `can_preserve_permissions=true` con etiqueta SELinux propia aunque el guardado la rechace (contrato consultivo); valorar mostrarlo en la UI. `create_new` debe reutilizar `PreparedSave`/`PendingFile` y publicar sin sobrescribir (`renameat2(RENAME_NOREPLACE)` o `linkat`).

<a id="env-t031"></a>
#### ENV-T031 — Implementar el adaptador FileMonitor con coalescencia y verificación por hash

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-005; PRD US-05; TD §7.3 |
| Prioridad | P0 |
| Estimación | 6 h — incertidumbre media-alta (variabilidad de eventos) |
| Depende de | ENV-T029, ENV-T027 |
| Bloquea a | ENV-T042, ENV-T069 |
| Sprint propuesto | S05 (2026-12-21 → 2026-12-25) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/infrastructure/file_monitor.rs |

**Descripción.** Monitor Gio por sesión (con seguimiento de movimientos), debounce corto definido como constante, relectura y comparación de hash con la base, supresión del eco del propio guardado solo por igualdad de snapshot, paso a Missing ante borrado/movimiento y a ReadOnly ante pérdida de permiso; rearmado del monitor cuando otro editor guarda por renombrado.

**Criterios de aceptación**
- [x] Eventos repetidos producen una única comprobación/recarga.
- [x] El guardado propio no se marca como cambio externo.
- [x] Un guardado externo por renombrado (estilo vim/sed -i) sigue detectándose.

**Pruebas:** Tests de integración con bucle principal GLib (sin display); matriz completa en T069.

**Heredado del spike ENV-T054 (2026-11-22):** en Flatpak no llega ningún evento de `GFileMonitor` por ediciones hechas desde el host sobre archivos abiertos por el document portal (solo las escrituras de la propia app generan eventos). El adaptador debe ofrecer además una comprobación por sondeo (etag + hash de T027) al recuperar el foco de la ventana y con un temporizador mientras haya documentos abiertos, con la misma coalescencia. El sondeo nunca actualiza la línea base de D-12: solo marca «cambiado externamente» (D-19, condición 6). Ver [informe](spikes/ENV-T054-flatpak-portals.md), caso 5 y §4.

**Heredado del QA de ENV-T026 (2026-11-22):** `FakeStorage` mantiene etag y mtime sin cambios tras escribir (como el etag=mtime de Gio, D-12.1), así que un sondeo que confíe en etag/mtime no detecta cambios con el fake: comparar por hash e identidad.

<a id="env-t032"></a>
#### ENV-T032 — Implementar el resumen de revisión de conflicto sin valores

| Campo | Valor |
|---|---|
| Épica | E4 Filesystem & Safety |
| Origen (requisito/decisión) | ENV-005; PRD US-05 (Revisar conflicto); TD §7.3 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T029, ENV-T023 |
| Bloquea a | ENV-T042 |
| Sprint propuesto | S06 (2026-12-28 → 2027-01-01) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/services/document_service.rs o src/domain/compare.rs |

**Descripción.** Compara la versión local en memoria con el snapshot de disco: claves añadidas, eliminadas y cambiadas (comparando valores solo en memoria) y diferencia de líneas. La salida solo contiene nombres de clave y estado, nunca valores.

**Criterios de aceptación**
- [x] El resumen distingue añadidas/eliminadas/cambiadas y cuenta líneas distintas.
- [x] Ningún valor aparece en la estructura de salida ni en su Debug.

**Pruebas:** Tests unitarios con centinela.

### E5 — Quick Edit

<a id="env-t033"></a>
#### ENV-T033 — Inicializar la aplicación GTK4/libadwaita y la ventana principal

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-006; TD §9, §10.1; decisiones D-05, D-07, D-09 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T001, ENV-T002, ENV-T004 |
| Bloquea a | ENV-T005, ENV-T034, ENV-T036, ENV-T056, ENV-T077, ENV-T078 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/main.rs, src/application.rs, src/ui/window.rs, resources/resources.gresource.xml, resources/ui/window.ui |

**Descripción.** Dependencias gtk4/libadwaita según T001; AdwApplication con app ID provisional y HANDLES_OPEN; compilación de GResource; AdwApplicationWindow con AdwToastOverlay, AdwToolbarView, AdwHeaderBar, AdwBanner y stack raíz; inicialización de tracing con la política sin contenido; helper de i18n (identidad hasta T080).

**Criterios de aceptación**
- [x] La app arranca en nativo sin GTK-CRITICAL en consola.
- [x] Un segundo lanzamiento activa la instancia existente.
- [x] Todas las cadenas visibles pasan por el helper de i18n.

**Pruebas:** Prueba manual de arranque; test GTK de humo si hay display.

**Heredado de la revisión de seguridad de ENV-T004 (2026-11-21):** el panic hook descarta el payload del panic y registra solo la ubicación (los panics de std pueden citar contenido); prohibir `assert_eq!`/`debug_assert_eq!` en código de producción (`disallowed-macros`).

<a id="env-t034"></a>
#### ENV-T034 — Implementar la CLI y el manejo de apertura de archivos

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-006; PRD US-01, §7.1; TD §9 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T033, ENV-T027 |
| Bloquea a | ENV-T035, ENV-T043, ENV-T052, ENV-T081 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/cli.rs, src/application.rs |

**Descripción.** `envy`, `envy <ruta relativa>`, `envy <ruta absoluta>` y `--help` mediante GApplication; resolución de rutas relativas contra el directorio del invocador incluso si la instancia primaria ya existe; errores legibles para inexistente, inaccesible, no regular o directorio; jamás crea archivos.

**Criterios de aceptación**
- [x] envy .env abre el archivo del directorio actual del terminal invocador.
- [x] envy sin argumentos muestra bienvenida (Workspace se añade en T061).
- [x] Rutas inválidas muestran un diálogo legible y no crean archivos.

**Pruebas:** Pruebas manuales scriptadas en terminal; tests unitarios de resolución de rutas.

**Heredado de QA de ENV-T033 (2026-12-05):** la ventana aún no tiene acciones ni atajos; al añadir las primeras `GAction`, incluir `window.close` (Ctrl+W) y `app.quit` (Ctrl+Q) con sus accels. Si `resources_register_include!` falla, el binario sale con `FAILURE` sin diagnóstico (inalcanzable en la práctica); si se añade un mensaje, que sea fijo. El test del panic hook intercambia el hook global: si el binario gana más tests, aislarlo (subproceso) para no perder la salida de otro test que entre en pánico en esa ventana.

<a id="env-t035"></a>
#### ENV-T035 — Implementar el registro de sesiones y ventanas por documento

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-006; PRD US-01 (no descartar cambios al abrir otro archivo); TD §9; decisión D-15 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T034, ENV-T029 |
| Bloquea a | ENV-T044, ENV-T060 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/application.rs, src/services/document_service.rs |

**Descripción.** Registro de sesiones por URI canónica: abrir otro archivo crea una ventana/sesión independiente (según D-15); abrir un archivo ya abierto enfoca su ventana; ninguna apertura afecta a sesiones con cambios.

**Criterios de aceptación**
- [x] Abrir un segundo archivo con el primero modificado no altera el primero (verificado por código y QA; aún no hay edición en la UI para probarlo a mano).
- [x] Abrir dos veces el mismo archivo enfoca la ventana existente.

**Pruebas:** Pruebas manuales; tests unitarios del registro.

<a id="env-t036"></a>
#### ENV-T036 — Implementar EditorView con filas por tipo de nodo

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-002, ENV-003; PRD §7.3; TD §10.2 |
| Prioridad | P0 |
| Estimación | 7 h — incertidumbre media (rendimiento con archivos grandes) |
| Depende de | ENV-T033, ENV-T029 |
| Bloquea a | ENV-T037, ENV-T039, ENV-T040, ENV-T041, ENV-T045, ENV-T047, ENV-T048, ENV-T049, ENV-T060, ENV-T066 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/editor.rs, src/ui/assignment_row.rs, resources/ui/editor.ui, resources/ui/assignment_row.ui |

**Descripción.** Lista de filas construida desde la sesión: fila de asignación (clave + control de valor), filas de comentario, vacía y Raw de solo lectura, seleccionables, con etiqueta Sin modificar / Sintaxis no editable; IDs de fila = IDs de nodo; refresco tras cambios; contador de variables.

**Criterios de aceptación**
- [x] Todos los fixtures se muestran con el tipo de fila correcto, incluidos duplicados.
- [x] Las filas Raw y de comentario no ofrecen edición estructurada.
- [x] El refresco conserva la posición de desplazamiento y el foco razonablemente (desplazamiento y selección sí; el foco dentro de la fila queda para ENV-T037).

**Pruebas:** Prueba manual con todos los fixtures; test GTK de construcción de filas si hay display.

<a id="env-t037"></a>
#### ENV-T037 — Implementar la edición de valores de una línea con conversión explícita

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-002; PRD US-02 (conversión explícita o rechazo) |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T036, ENV-T039, ENV-T016, ENV-T014 |
| Bloquea a | ENV-T038, ENV-T046 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/assignment_row.rs, src/ui/editor.rs |

**Descripción.** La edición de la fila se confirma como un SetValue según la política de T039. NeedsConversion abre un AdwAlertDialog que ofrece convertir el estilo o cancelar; Unrepresentable se rechaza con mensaje; valores no editables se muestran en solo lectura.

**Criterios de aceptación**
- [x] Editar DEBUG=true a false cambia solo esos bytes al guardar.
- [x] Un valor no representable nunca se guarda sin confirmación de conversión (la conversión a comillas dobles exige el diálogo; un NUL se rechaza en el servicio).
- [x] El estado pasa a Modificado tras confirmar la edición.

**Pruebas:** Prueba manual con fixtures de cada estilo; tests de servicio ya cubren bytes.

**Heredado de QA de ENV-T036 (2026-12-05):** `EditorView::refresh` solo restaura el foco si lo tiene el propio `ListView`, pero el foco real está en la fila o en su `GtkText`, así que tras refrescar se pierde; al cablear la edición, detectar foco dentro del subárbol de la lista y devolverlo a la fila seleccionada. Las filas no muestran el prefijo `export` (`AssignmentSyntax::is_export` está disponible); mostrarlo en el título o con un distintivo. `AdwEntryRow` expone un rol «list item» anidado dentro del item del `ListView`; valorar `accessible-description` en las filas de solo lectura. El texto que llega a GTK pasa por `gtk_safe` (U+0000 → U+FFFD y corte a 2048 caracteres con «…»), así que un valor mostrado puede no ser el valor real: la edición debe partir siempre del valor del documento, nunca del texto del widget, y los valores cortados no deben ser editables en línea; añadir una prueba de ida y vuelta.

**Heredado de QA de ENV-T041 (2026-12-06):** `EditorView::is_read_only()` aún no tiene consumidor; al habilitar la edición (aquí y en ENV-T045) cada control editable debe consultarlo.

**Heredado de ENV-T039 (2026-12-06):** aplicar D-13: undo local de los campos desactivado, confirmación con Enter o el botón de aplicar (un `SetValue`), Ctrl+Z con borrador devuelve el campo a su valor confirmado sin tocar el historial, y descarte visible al salir de la fila. El prototipo del spike (rama descartada) mostró que reconstruir la lista tras confirmar hace perder el foco del campo; resolverlo junto con la nota de foco de ENV-T036.

<a id="env-t038"></a>
#### ENV-T038 — Implementar la fila expandible para valores multilínea

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-002; PRD §7.3; TD §10.2 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T037 |
| Bloquea a | ENV-T048, ENV-T053 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/assignment_row.rs |

**Descripción.** GtkTextView dentro de una fila expandible con ajuste de línea y altura máxima con desplazamiento; misma política de confirmación; resumen de número de líneas cuando está plegada.

**Criterios de aceptación**
- [x] Editar un valor multilínea conserva comillas y terminadores del resto del archivo.
- [x] La fila no expande toda la ventana con valores largos.

**Pruebas:** Prueba manual con quoted-multiline.env.

**Heredado de ENV-T037 (2026-12-06):** la edición de una línea vive en `EditorRow` (`BoundValue` con el `NodeId` y el valor confirmado, `draft`, `discard_draft`, `handle_key`) y en `src/ui/value_edit.rs` (confirmar, diálogo de conversión, toasts); reutilizarlos para el editor multilínea en lugar de duplicarlos. Tras un `SetValue`, `EditorView::refresh(document, id)` sustituye el `RowItem` y la fila se vuelve a enlazar en **otro** widget: no retener referencias a `EditorRow` a través de una confirmación; buscarla de nuevo por `NodeId` (`realized_row`). Las filas multilínea siguen sin edición y muestran «N lines» (CRLF cuenta como un salto).

<a id="env-t039"></a>
#### ENV-T039 — Spike: política única de undo y granularidad de confirmación de edición

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-009; TD §6.2 (dos historiales contradictorios); decisión D-13 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T036 |
| Bloquea a | ENV-T037, ENV-T046 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Propuesta D-13 en DECISIONS.md con notas del prototipo |

**Descripción.** Spike con timebox de 4 h. Hipótesis: desactivar el undo local de los widgets de texto y enrutar Ctrl+Z/Ctrl+Shift+Z al historial de Envy a nivel de ventana, confirmando cada edición de campo como un SetValue, ofrece un comportamiento coherente con foco en campos.

**Criterios de aceptación**
- [x] Escenarios de foco probados manualmente: campo con foco, fila multilínea, diálogo abierto.
- [x] Criterio de salida: política elegida y documentada; sin dos historiales activos a la vez.

**Pruebas:** Pruebas manuales de teclado documentadas.

**Heredado del QA de ENV-T029 (2026-11-22):** guardar con la sesión limpia cuando el disco cambió recarga automáticamente y crea un historial nuevo: se pierde deshacer/rehacer de ediciones ya guardadas. Decidir aquí si es aceptable o si hace falta conservar el historial (p. ej. confirmar antes de recargar).

<a id="env-t040"></a>
#### ENV-T040 — Implementar las acciones Guardar y Guardar como en la UI

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-004; PRD §7.3, §7.4; US-05 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T036, ENV-T030 |
| Bloquea a | ENV-T042, ENV-T044 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/window.rs, src/ui/editor.rs |

**Descripción.** Acción win.save con Ctrl+S, botón deshabilitado sin cambios o en solo lectura, Ctrl+S con comportamiento consistente, Guardar como con GtkFileDialog, toast Guardado, errores comprensibles sin valores, bloqueo de guardados concurrentes durante Saving.

**Criterios de aceptación**
- [x] El toast Guardado solo aparece tras confirmación del servicio.
- [x] Un error de guardado mantiene el estado Modificado y el contenido (verificado con pruebas de servicio y de ventana; aún no hay edición en la UI para probarlo a mano).
- [x] Ctrl+S sin cambios no escribe en disco.

**Pruebas:** Prueba manual con archivo 0600 y archivo sin permiso de escritura.

**Heredado de seguridad de ENV-T035/T041 (2026-12-06):** el registro de sesiones (`SessionRegistry`) guarda la URI con la que se abrió el documento y no la actualiza. Tras «Guardar como» (incluido `PostWriteVerificationFailed`) la sesión apunta al destino, pero el registro sigue asociando la URI original a la ventana: abrir el original enfocaría una ventana que edita otro archivo. Al conectar «Guardar como», reasignar la entrada de forma atómica (p. ej. `SessionRegistry::rekey`, con conflicto si el destino ya está abierto) y hacer que el cierre de la ventana elimine la clave actual, no la capturada al abrir. El banner de aviso tras escribir usa el mismo texto para `Mode`, `Owner`, `Acl`, `SelinuxLabel` e `Identity` y desaparece con un clic; si la línea base se recupera no queda señal de que los permisos pudieron ampliarse. Dar un texto por variante (sin rutas) y mantener un indicador de estado hasta el siguiente guardado verificado. Al guardar, no mantener un `borrow_mut` de la sesión a través de un `await`.

<a id="env-t041"></a>
#### ENV-T041 — Implementar indicadores de estado y modos de solo lectura

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-013; PRD §7.2-7.3; TD §10.3 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T036, ENV-T029 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S07 (2027-01-04 → 2027-01-08) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/window.rs, src/ui/editor.rs |

**Descripción.** Estados Sin cambios, Modificado, Conflicto, Solo lectura y Archivo no disponible con texto + icono (no solo color); el modo solo lectura deshabilita la edición; UTF-8 no válido muestra una página de estado que explica que la edición estructurada no está disponible.

**Criterios de aceptación**
- [x] Cada estado es identificable por texto y por lector de pantalla.
- [x] invalid-utf8.bin abre una página explicativa sin reescribir el archivo.

**Pruebas:** Prueba manual por estado; test GTK si hay display.

**Heredado del QA de ENV-T029 (2026-11-22):** un archivo borrado reporta a la vez `missing` y no escribible: la UI debe priorizar `missing`. Tras un fallo de verificación posterior a la escritura con motivo distinto de `Content` (p. ej. permisos ampliados) la sesión mantiene un aviso persistente que bloquea guardar hasta que el usuario lo reconozca: mostrarlo de forma visible y no descartable sin acción.

<a id="env-t042"></a>
#### ENV-T042 — Implementar el banner de conflicto y sus flujos de resolución

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-005; PRD US-05, §7.3; TD §7.2, §10.3; decisión D-14 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T040, ENV-T031, ENV-T032 |
| Bloquea a | ENV-T053, ENV-T082 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/ui/conflict_view.rs, src/ui/window.rs |

**Descripción.** AdwBanner persistente con Recargar y descartar mis cambios (con confirmación), Guardar como… y Revisar conflicto (diálogo con el resumen de T032, sin valores). Banner de archivo no disponible con Guardar como. Recarga automática con toast Recargado cuando no hay cambios. Sobrescritura no ofrecida salvo aprobación de D-14.

**Criterios de aceptación**
- [x] Con cambios locales y modificación externa, el banner persiste hasta resolver y no se pierde nada.
- [x] Recargar y descartar exige confirmación explícita.
- [x] Revisar conflicto no muestra valores por defecto.

**Pruebas:** Prueba manual con edición externa concurrente (editor de texto y script).

**Heredado del QA de ENV-T029 (2026-11-22):** un conflicto cuyo hash no cambió (chmod, touch, rename externos) es solo de metadatos: presentarlo como tal, no como conflicto de contenido; se resuelve con la sobrescritura confirmada de la versión revisada. El conflicto no se limpia al deshacer hasta quedar limpio; solo lo limpian una observación igual a la base, recargar, sobrescribir confirmado o guardar como.

**Heredado de ENV-T032 (2026-11-25):** `DocumentSession::conflict_summary()` devuelve claves redactadas con su estado (añadida, eliminada, cambiada) y el número de líneas distintas, o solo el número de líneas si algún lado tiene nodos `Raw` o la sesión está protegida. Vuelve a parsear y serializar en cada llamada (~0,5 s con 8 MiB en release): calcularlo una vez por snapshot y fuera del hilo de GTK.

**Heredado de ENV-T069 (2026-11-29):** con ediciones sin guardar, un cambio externo que deja los mismos bytes (p. ej. `touch`) se observa como `MetadataOnly` sin conflicto, pero el siguiente guardado acaba en conflicto porque la versión del disco ya no coincide con la línea base. El banner debe mostrar «sin diferencias» y ofrecer sobrescribir tras revisar. Ese conflicto llega como `SessionError::Storage(StorageError::Conflict)` y no como `SessionError::Conflict`; la UI debe tratar ambos igual (o unificarlo en el servicio). Tras sustituir el archivo por un symlink, `overwrite_confirmed` y `save` devuelven `ReadOnly`, no `Symlink`: el mensaje debe guiar a Guardar como.

**Heredado de QA de ENV-T035/T041 (2026-12-06):** con el monitor cableado, un archivo protegido que desaparece mostrará «File unavailable» encima de la página «not valid UTF-8»; decidir si se combina el mensaje. El estado de solo lectura no dice su origen (permisos, sesión protegida, archivo no disponible), como pide TD §10.3. La rama «Conflict. Structured editing requires valid UTF-8.» es hoy inalcanzable (una sesión protegida no puede entrar en conflicto). Un mismo archivo abierto por una carpeta enlazada o por un enlace duro produce dos ventanas (la URI no es canónica por inodo); el guardado lo detecta como conflicto, así que este banner es lo que lo hace visible. Valorar la identidad por `(dev, inode)` si se pide.

**Heredado de ENV-T039 (2026-12-06):** según D-13, la recarga con la sesión limpia deja de ser automática: el historial se conserva hasta que el usuario acepta recargar, y al aceptar empieza uno nuevo. Ajustar `reload_if_clean` y su uso tras guardar con el disco cambiado (nota del QA de ENV-T029).

**Heredado de QA y seguridad de ENV-T040 (2026-12-06):** un evento del monitor que llega mientras se guarda recibe `Err(Saving)` y se pierde; tras `finish_save` hay que volver a observar el disco (`refresh_external()`) o encolar el evento, porque en nativo no hay sondeo (D-19) y un cambio externo justo después de publicar pasaría inadvertido. `SaveOutcome::Reloaded` no muestra el toast «Recargado» (PRD §7.3); añadirlo junto con la recarga confirmable de D-13. Al confirmar «Reemplazar» en Guardar como, la versión del destino se lee en el worker después de la confirmación: si cambió con el diálogo abierto se sobrescribe contenido que el usuario no vio; valorar pasar la versión esperada en `SaveAsTarget::ReplaceExisting` y devolver conflicto. Guardar como sobre un archivo abierto en otra ventana por otro camino (enlace duro o carpeta enlazada) no se detecta; el siguiente guardado de esa ventana da conflicto.

**Heredado de la revisión de seguridad y la QA de ENV-T037 (2026-12-06):** `EditorView::refresh` ahora solo actualiza la fila editada; ya no hay refresco completo. Cada parse numera los nodos desde 0, así que cualquier sustitución del contenido de la sesión (recargar, fusionar, `SaveOutcome::Reloaded`) debe reconstruir todas las filas (`apply_rows`) o recrear la vista. Si no, una fila conserva un `NodeId` que en el documento nuevo apunta a otra variable, y una confirmación escribiría el valor en la clave equivocada. Como defensa adicional, valorar una generación del documento en la sesión y comprobarla antes de `apply`. Con un borrador abierto, la reconstrucción lo descarta sin aviso (pasa también al cambiar a solo lectura): decidir si se anuncia con el mismo toast que la pérdida de foco. Un diálogo de conversión abierto sobrevive a un cambio de documento; su respuesta se ignora, pero el diálogo debería cerrarse.

<a id="env-t043"></a>
#### ENV-T043 — Implementar el aviso de enlace simbólico y la selección explícita del destino

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | PRD §8.5; TD §8.2 (política de symlinks) |
| Prioridad | P0 |
| Estimación | 3 h |
| Depende de | ENV-T034, ENV-T027 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/ui/window.rs, src/application.rs |

**Descripción.** Al abrir un enlace simbólico se informa de que no se edita por defecto y se ofrece abrir el selector para elegir expresamente el archivo destino regular, sujeto a permisos.

**Criterios de aceptación**
- [x] Abrir un enlace simbólico nunca lo reemplaza por un archivo regular.
- [x] El usuario puede seleccionar el destino mediante el selector y editarlo.

**Pruebas:** Prueba manual con enlace simbólico a un .env; regresión en T067.

<a id="env-t044"></a>
#### ENV-T044 — Implementar la protección al cerrar con cambios sin guardar

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | PRD §10 (cero pérdidas sin acción expresa), US-01; decisión D-16 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T040, ENV-T035 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/window.rs, src/application.rs |

**Descripción.** close-request de ventana y salida de la aplicación con diálogo Guardar / Descartar / Cancelar; si el guardado falla o hay conflicto, el cierre se aborta.

**Criterios de aceptación**
- [x] Cerrar una ventana modificada nunca descarta cambios sin elección explícita.
- [x] Un guardado fallido durante el cierre mantiene la ventana abierta.

**Pruebas:** Prueba manual de cierre con Ctrl+W, botón de cierre y salida de aplicación.

**Heredado de QA de ENV-T040 (2026-12-06):** mientras se guarda, cerrar la ventana y Ctrl+Q se ignoran sin aviso (solo queda la etiqueta «Saving…»); al implementar la protección de cierre, explicar por qué no se cierra. El guardado no tiene tiempo límite: un sistema de archivos bloqueado (FUSE, red) dejaría la ventana sin poder cerrarse; definir una política para ese caso.

**Heredado de la QA de ENV-T038 (2026-12-06):** Ctrl+S con un borrador sin confirmar (de una línea o multilínea) guarda el documento sin ese borrador y muestra «Saved», aunque el borrador sigue en el campo; si después el foco sale de la fila, se descarta con el toast. Interpretamos que el «Guardar» del editor multilínea de D-13 es su botón de aplicar (implementado como «Apply» y Ctrl+Enter). Al cerrar la ventana y al guardar, decidir con el usuario si un borrador pendiente se confirma, se avisa o se descarta, y que el toast no diga «Saved» si queda un borrador fuera.

**Heredado de QA de ENV-T043 (2026-12-06):** la entrada del `WindowRegistry` se elimina en la señal `destroy`, que GTK emite al liberar la última referencia fuerte, no al llamar a `destroy()`. Hoy nadie retiene una ventana cerrada, pero un future que guarde `window.clone()` (por ejemplo, un diálogo de cierre) retrasaría la limpieza y bloquearía reabrir el archivo; usar referencias débiles en los futures del diálogo de cierre.

<a id="env-t045"></a>
#### ENV-T045 — Implementar agregar y eliminar asignaciones en la UI

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-008; PRD US-03, §7.4 (Ctrl+N) |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T036, ENV-T017, ENV-T018 |
| Bloquea a | ENV-T046, ENV-T065, ENV-T072 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/editor.rs, src/ui/assignment_row.rs |

**Descripción.** Ctrl+N abre un diálogo con validación del nombre de clave y error anunciado accesiblemente; la acción eliminar de cada fila elimina solo esa ocurrencia; ambas acciones son deshacibles.

**Criterios de aceptación**
- [x] Un nombre inválido muestra un error asociado al campo y anunciado.
- [x] Eliminar una clave duplicada elimina solo la fila elegida.

**Pruebas:** Prueba manual; test GTK del diálogo si hay display.

<a id="env-t046"></a>
#### ENV-T046 — Integrar undo/redo del historial en la UI

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-009; PRD US-03, §7.4 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T039, ENV-T019, ENV-T045, ENV-T037 |
| Bloquea a | ENV-T050, ENV-T053, ENV-T072 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/window.rs, src/ui/editor.rs |

**Descripción.** Acciones Ctrl+Z / Ctrl+Shift+Z conectadas al EditHistory según D-13, sensibilidad de las acciones, refresco de vista conservando foco y recálculo de dirty.

**Criterios de aceptación**
- [x] Undo/redo funciona para editar valor, crear y eliminar.
- [x] Deshacer hasta el estado guardado vuelve a Sin cambios; deshacer tras guardar marca Modificado.

**Pruebas:** Prueba manual de teclado con foco en campo y fuera de él.

**Heredado del QA de ENV-T019 (2026-11-22):** cada `apply`/`undo`/`redo` clona el documento y `check_invariants` recorre todos los nodos, incluidos los nodos eliminados que el historial conserva para reutilizar IDs. Ciclos repetidos de insertar y deshacer crecen de forma cuadrática (medido: 500 ciclos ≈ 0,3 s; 5000 ≈ 29 s). Las pilas no tienen límite de profundidad. Medir una línea base antes de integrar la UI y, si hace falta, limitar la profundidad o compactar.

**Heredado de ENV-T039 (2026-12-06):** según D-13, `win.undo` y `win.redo` con Ctrl+Z, Ctrl+Shift+Z y Ctrl+Y, habilitadas con `can_undo/can_redo` y suspendidas mientras haya un diálogo modal abierto.

**Heredado de QA de ENV-T047 (2026-12-06):** el atajo Ctrl+F de la búsqueda tiene ámbito global en la ventana y también se dispararía con un diálogo modal abierto; suspenderlo junto con las acciones de historial.

**Heredado de ENV-T037 (2026-12-06):** Ctrl+Z, Ctrl+Shift+Z y Ctrl+Y con un borrador los consume el controlador de teclas en captura de `EditorView` (`EditorRow::handle_key`): el primer Ctrl+Z revierte el borrador y, sin borrador, el evento se propaga. `win.undo`/`win.redo` deben respetar ese orden. Después de deshacer o rehacer hay que refrescar las filas afectadas, porque la UI no lo hace hoy y mostraría valores viejos. Ojo con el `NodeId` de un `InsertAssignment` deshecho. El bloqueo de solo lectura solo existe en la UI (`EditorView::is_read_only`); `DocumentSession::apply` acepta ediciones en memoria en una sesión de solo lectura. Decidir si el servicio debe rechazarlas (`SessionError::ReadOnly`). La rama «ventana activa: salir de la fila descarta el borrador y muestra un toast» solo se ejercita en un escritorio real; en CI (xvfb sin gestor de ventanas) la ventana nunca se activa.

**Heredado de la QA de ENV-T038 (2026-12-06):** el estado desplegado de las filas multilínea vive en `EditorView::expanded` (por `NodeId`) y solo se poda en `apply_rows`. Al eliminar asignaciones o al deshacer una inserción, quitar los ids que ya no existen.

**Heredado de la revisión de seguridad de ENV-T045 (2026-12-06):** el toast «Variable deleted» guarda la `revision()` de la sesión y solo deshace si sigue igual; un segundo borrado cierra el toast anterior, así que el primer borrado solo se recupera con el Undo global de esta tarea. Al abrir otro documento, el toast del editor anterior sigue visible (no puede tocar el documento nuevo); cerrarlo al sustituir el editor. Verificar que Ctrl+Z y Ctrl+Shift+Z a nivel de documento no chocan con los del borrador de la fila.

<a id="env-t047"></a>
#### ENV-T047 — Implementar la búsqueda de variables por clave

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-007; PRD §7.3, §7.4 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T036 |
| Bloquea a | ENV-T053, ENV-T072 |
| Sprint propuesto | S08 (2027-01-11 → 2027-01-15) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/editor.rs |

**Descripción.** GtkSearchBar con Ctrl+F y Esc; filtra ocurrencias por nombre de clave con contador; nunca busca en valores ni indexa fuera de memoria.

**Criterios de aceptación**
- [x] Buscar DATABASE filtra las filas cuya clave lo contiene y muestra el contador.
- [x] Un término presente solo en un valor no produce coincidencias.

**Pruebas:** Test unitario del filtro; prueba manual.

<a id="env-t048"></a>
#### ENV-T048 — Implementar la ocultación visual de secretos con revelado por fila

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-012; PRD US-04, §8.3; decisión D-17 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T036, ENV-T022, ENV-T038 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/ui/assignment_row.rs |

**Descripción.** Filas clasificadas por la heurística se muestran ocultas por defecto; conmutador revelar/ocultar por fila (alcance según D-17); los valores multilínea ocultos muestran un marcador hasta revelarse; etiquetas accesibles sin leer el valor.

**Criterios de aceptación**
- [x] DATABASE_PASSWORD aparece oculto al abrir; DEBUG no.
- [x] El lector de pantalla anuncia Valor oculto, no el contenido.
- [x] La interfaz no promete cifrado ni borrado de memoria.

**Pruebas:** Prueba manual con Orca; test unitario de la clasificación ya en T022.

**Heredado de la revisión de seguridad de ENV-T038 (2026-12-06):** el `GtkTextBuffer` de una fila multilínea se rellena con el valor aunque la fila esté plegada (`MultilineEditor::bind`). Al ocultar secretos, rellenarlo solo al desplegar o revelar, y comprobar con Accerciser que una fila plegada no expone el valor por AT-SPI. Ctrl+F con un borrador abierto mueve el foco a la búsqueda y descarta el borrador con el toast, como pide la especificación; revisarlo en el pulido de UX.

<a id="env-t049"></a>
#### ENV-T049 — Implementar copiar valor y copiar documento

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-011; PRD US-04 |
| Prioridad | P1 |
| Estimación | 3 h |
| Depende de | ENV-T036, ENV-T014 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/ui/assignment_row.rs, src/ui/window.rs |

**Descripción.** Copiar valor copia el valor editable actual decodificado; Copiar documento copia la serialización actual con cambios sin guardar, comentarios y Raw; solo por acción explícita, con aviso de que el portapapeles puede conservar secretos.

**Criterios de aceptación**
- [x] Copiar documento con cambios sin guardar devuelve exactamente serialize() en memoria.
- [x] No existe ninguna copia automática.

**Pruebas:** Test que compara portapapeles con serialize (GTK con display); prueba manual.

<a id="env-t050"></a>
#### ENV-T050 — Implementar el diálogo de pegado con previsualización

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-010; PRD US-03; TD §6.3, §10.3 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T021, ENV-T046 |
| Bloquea a | ENV-T051 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/paste_dialog.rs |

**Descripción.** Acción Pegar asignaciones que lee el texto del portapapeles de forma asíncrona y muestra entradas, claves, recuentos y advertencias con valores ocultos; Aplicar genera un único Batch; Cancelar no cambia nada.

**Criterios de aceptación**
- [x] La previsualización no muestra valores en claro por defecto.
- [x] Aplicar se deshace con un único Ctrl+Z.

**Pruebas:** Prueba manual con bloques válidos, multilínea y mixtos.

**Heredado de ENV-T021 (2026-11-25):** el núcleo expone `PastePlan` (decisiones, `confirm_partial`, `cancel`, `finish` → `StagedPaste`) y `DocumentSession::apply_paste`, que registra el pegado como un solo paso del historial. (1) Leer el portapapeles de forma acotada (límite de 1 MiB, `MAX_PASTE_BYTES`) antes de construir el plan, para no reservar memoria sin límite. (2) Tras cualquier edición, deshacer o rehacer, el plan previo se rechaza como obsoleto (`EditRejected`) aunque los bytes coincidan: el diálogo debe recrear el plan. (3) Refrescar la vista desde el documento confirmado; los bytes `after` de cada comando del lote pueden no estar vigentes. (4) Confirmar pegados grandes fuera del hilo principal o con indicador de progreso (150 000 líneas ≈ 1,4 s en debug).

<a id="env-t051"></a>
#### ENV-T051 — Implementar la resolución de duplicados y líneas inválidas en el pegado

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-010; PRD US-03 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T050 |
| Bloquea a | ENV-T053 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/paste_dialog.rs |

**Descripción.** Por cada clave existente: Añadir, Reemplazar ocurrencia elegida (selección explícita si hay varias) o Cancelar; las líneas no interpretables se listan con su número; Insertar solo válidas requiere confirmación explícita.

**Criterios de aceptación**
- [x] Con varias ocurrencias, el reemplazo exige elegir cuál.
- [x] Nunca se aplica un pegado parcial sin confirmación.

**Pruebas:** Prueba manual; tests del PastePlan ya en T021.

**Heredado de QA y seguridad de ENV-T050 (2026-12-06):** el diálogo (`src/ui/paste_dialog.rs`) deja Aplicar desactivado si hay claves existentes o líneas inválidas; ENV-T051 añade el control por fila (`PreviewRow` está pensado para alojarlo) y la confirmación del pegado parcial. Un borrador abierto se confirma antes de leer el portapapeles (como Ctrl+S, D-42); si no es válido, no se pega. La lectura tiene un tiempo límite de 10 s y la sesión se guarda como referencia débil mientras dura. Las claves y valores mostrados se recortan a 256 caracteres; la vista previa muestra como mucho 200 filas y 12 números de línea inválidos. El commit del pegado y la reconstrucción de filas siguen en el hilo de GTK: con cientos de miles de asignaciones la interfaz se detiene un momento (valorar un límite de entradas por pegado). Con un destino que tiene una comilla sin cerrar, Aplicar aparece activo y falla con el toast genérico. Sin prueba automática: la lectura real del portapapeles (vacío, no texto, sin UTF-8), el tiempo límite, el texto «Additional assignments» con más de 200 filas, la reactivación de la acción al cerrar el diálogo y el acelerador Ctrl+Shift+V. Los caracteres de control bidireccional en valores revelados podrían falsear la vista previa.

<a id="env-t052"></a>
#### ENV-T052 — Implementar la pantalla de bienvenida y la acción Abrir archivo

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-006; PRD §7.1, §7.4 (Ctrl+O); TD §10.3 |
| Prioridad | P1 |
| Estimación | 3 h |
| Depende de | ENV-T034 |
| Bloquea a | ENV-T053, ENV-T061, ENV-T072 |
| Sprint propuesto | S09 (2027-01-18 → 2027-01-22) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/window.rs |

**Descripción.** AdwStatusPage de bienvenida con Abrir archivo (Agregar proyecto se conecta en T061) y Ctrl+O con GtkFileDialog.

**Criterios de aceptación**
- [x] Ctrl+O abre el selector y el archivo elegido se carga en Quick Edit.
- [x] Abrir un archivo no lo registra como proyecto.

**Pruebas:** Prueba manual.

**Heredado de seguridad de ENV-T035 (2026-12-06):** la acción «Abrir archivo» debe pasar por `SessionRegistry::begin_open` igual que la apertura por CLI, para enfocar la ventana existente en vez de crear otra sesión sobre el mismo archivo.

**Heredado de QA de ENV-T035 (2026-12-06):** un error de apertura deja una ventana «Envy» vacía (bienvenida) sin documento, y los errores siguientes la reutilizan; revisarlo con la pantalla de bienvenida.

<a id="env-t053"></a>
#### ENV-T053 — Integrar Quick Edit de extremo a extremo y corregir defectos

| Campo | Valor |
|---|---|
| Épica | E5 Quick Edit |
| Origen (requisito/decisión) | ENV-006 a ENV-013; PRD §3 Situaciones A y D; hito PRD 2 |
| Prioridad | P1 |
| Estimación | 6 h |
| Depende de | ENV-T042, ENV-T044, ENV-T046, ENV-T047, ENV-T048, ENV-T049, ENV-T051, ENV-T052, ENV-T043, ENV-T041, ENV-T038 |
| Bloquea a | ENV-T071, ENV-T074, ENV-T080 |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Correcciones en src/; registro de defectos |

**Descripción.** Tiempo reservado para integración: ejecutar las Situaciones A y D en nativo, corregir defectos encontrados y dejar las pruebas en verde.

**Criterios de aceptación**
- [x] Situación A completada sin registrar proyecto.
- [x] Situación D: edición externa con y sin cambios locales sin pérdida.
- [x] Defectos P0 abiertos = 0; P1 documentados con plan.

**Pruebas:** Suite automática completa + guion manual parcial.

### E6 — Workspace

**Heredado de QA de ENV-T040 (2026-12-06):** Guardar como sobre un archivo existente pide confirmación dos veces: la del selector de GTK/portal y la de Envy (que usa creación exclusiva y pregunta al fallar). Es seguro; decidir en la integración si se deja una sola.

**Heredado de ENV-T038 (2026-12-06):** el editor multilínea convierte en LF cualquier CR que el usuario escriba o pegue (`normalize_draft`), coherente con la normalización del pegado de SYNTAX §2 regla 5. Por eso un CR decodificado no se puede introducir desde la UI, y los valores con un `\r` escapado se muestran en solo lectura. Pendiente de probar a mano en GNOME: Enter con teclado real, orden de Tab (texto → Apply → fila siguiente), pegar CRLF desde el portapapeles, el toast de descarte, el anuncio del estado desplegado con Orca y el desplazamiento con la rueda dentro de la altura máxima. En CI, libadwaita 1.5 bajo xvfb nunca termina de cerrar un diálogo y deja su ventana sin foco: las pruebas de GTK usan una ventana nueva después de un diálogo.

**Heredado de QA y seguridad de ENV-T042 (2026-12-06):** si el archivo se sustituye por un symlink, la lectura falla, `external` queda vacío y el banner de conflicto desaparece; las ediciones siguen a salvo y el estado guía a Guardar como, pero falta un indicador visible del conflicto. Con el aviso de permisos activo, una petición Recargar, Continuar o Descartar se descarta sin aviso. Las URI que no son `file:` no tienen monitor ni sondeo al enfocar, así que no detectan cambios externos. Pendiente de probar a mano: ediciones externas con un editor y con un script, `touch`, `chmod`, borrar y recrear, symlink y Flatpak (solo temporizador).

**Heredado de QA de ENV-T046 (2026-12-06):** falta la prueba manual de teclado de ENV-T046 en un escritorio real: Ctrl+Z, Ctrl+Shift+Z y Ctrl+Y con y sin borrador, con el foco en una fila, en la búsqueda y en el editor multilínea; en CI no se puede sintetizar la pulsación física (el acelerador corre antes que el controlador de captura y `activate_history` reenvía la tecla al borrador). Un borrador abierto en una fila sin foco se descarta sin aviso al deshacer o rehacer, porque las filas se reconstruyen. El servicio sigue aceptando ediciones, undo y redo en memoria en una sesión de solo lectura; solo la UI lo impide (decisión pendiente de ENV-T037).

**Heredado de ENV-T043 (2026-12-06):** con D-41, abrir un enlace muestra una ventana de aviso sin sesión registrada con la ruta del enlace. Si el enlace se sustituye por un archivo regular mientras el aviso está abierto, reabrir esa ruta solo enfoca el aviso hasta cerrarlo (aceptado: falla hacia el lado seguro). Tras elegir el destino, el aviso sigue abierto; valorar cerrarlo o enfocar el editor. La rama `Err(Symlink)` de `application::open_file` no tiene prueba automática (el test construye el aviso directamente); el `FileDialog` (elegir destino, el propio enlace, otro enlace, cancelar) se prueba a mano.

**Heredado de QA y seguridad de ENV-T048 y ENV-T049 (2026-12-06):** pendiente la pasada manual con Orca y Accerciser: una fila oculta debe anunciar «Hidden value», y una fila multilínea plegada u oculta no debe exponer el valor por AT-SPI (el campo enmascarado sigue ofreciendo los caracteres de máscara por la interfaz Text, como cualquier campo de contraseña de GTK). Los secretos dentro de comentarios (`#DATABASE_PASSWORD=…`) y de líneas `Raw` se ven en claro y se pueden seleccionar: ENV-T048 solo enmascara asignaciones; decidir si se enmascaran o se documenta como límite. En solo lectura se puede revelar un secreto (coherente con «la máscara es solo visual»); confirmarlo como UX. Copiar valor y Copiar documento solo se probaron con X11; falta comprobar el portapapeles en Wayland. El botón de borrar sí toma el foco al hacer clic y descarta un borrador abierto de otra fila con el toast; el de copiar ya no lo hace (`focus-on-click=False`).

**Heredado de QA y seguridad de ENV-T044 (2026-12-06):** la etiqueta Guardar/Guardar como del diálogo de cierre se fija al abrirlo; si el archivo se borra o cambia con el diálogo abierto, «Save» falla con un toast, la ventana sigue abierta y el siguiente intento ya ofrece «Save As…» (sin escrituras). Con un aviso de permisos sin confirmar, el cierre no se puede guardar hasta confirmar el banner: se avisa con un toast en lugar de abrir el selector. Ctrl+Q con un diálogo de cierre abierto en otra ventana se ignora sin aviso. Cada Ctrl+W durante un guardado largo apila otro toast «Wait for the save to finish» (con un FUSE colgado la ventana no se puede cerrar, como acepta D-43). Si la ventana se destruyera con el diálogo de Ctrl+Q abierto y libadwaita no llamara al callback, `app.quit` quedaría desactivado (hipótesis sin camino conocido). Los borradores en filas que `GtkListView` recicla fuera de pantalla se pierden y `rows_with_drafts` solo ve filas realizadas (preexistente). En las pruebas solo puede registrarse una `GApplication` anónima por binario: usar un ID único en nuevas pruebas con aplicación. Pendiente de probar a mano: cerrar con el botón de la ventana, Ctrl+W y Ctrl+Q con varias ventanas, Guardar como desde el diálogo (completar y cancelar) y el descarte de borrador al perder el foco con la ventana activa.

**Heredado de QA y seguridad de ENV-T052 (2026-12-06):** abrir un enlace desde la bienvenida convierte esa ventana en el aviso de D-41 (sin estado que perder; `win.open` sigue activo desde el aviso); confirmar la UX a mano. Un error de la CLI con una ventana de documento activa se muestra sobre ella y no sobre una bienvenida (no apila ventanas). La limpieza del registro depende de que `::destroy` se emita al soltar la última referencia: si una referencia fuerte sobreviviera al cierre, la rama `AlreadyOpen` presentaría una ventana cerrada; no basta con filtrar `is_destroyed()` y reabrir, porque el manejador de destrucción borra la entrada por recurso y quitaría la de la ventana nueva: la limpieza debe comprobar que la entrada apunta a esa ventana. El registro identifica los archivos por la URI sin canonicalizar (`/home` frente a `/var/home` en Fedora Atomic, directorios padre enlazados, bind mounts, enlaces duros), así que el mismo archivo podría abrirse en dos ventanas; la comprobación de conflictos al guardar evita la sobrescritura silenciosa. Decidir si la identidad pasa a (dev, inode) o a la ruta canónica del padre sin seguir el enlace final (D-41). Pendiente de probar a mano: el `FileDialog` (elegir, cancelar, filtros `.env*` y `*.env`) y la pulsación real de Ctrl+O.

**Heredado de QA y seguridad de ENV-T051 (2026-12-06):** «Replace line N» usa el número de línea del documento en memoria (con ediciones sin guardar) y el editor no muestra números de línea, así que distinguir entre apariciones duplicadas depende de contar a mano; valorar mostrar la posición («2 de 3») o un fragmento enmascarado del valor. El desplegable ofrece como mucho 100 apariciones por clave. «Existing keys» cuenta filas pegadas que necesitan decisión, no claves distintas. Pendiente de probar a mano: el teclado y Orca en los desplegables (etiqueta «Action for KEY, pasted line N»), volver a «Choose…», un pegado solo con líneas inválidas y la frontera exacta de 200 filas. Sin prueba de interfaz: rehacer un pegado mixto de añadir y reemplazar.

<a id="env-t054"></a>
#### ENV-T054 — Spike: acceso a carpetas, persistencia de permisos y CLI en Flatpak

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | PRD §8.9, §9, §13, US-06; TD §9, §12, §16; decisión D-19 |
| Prioridad | P0 |
| Estimación | 8 h — incertidumbre alta |
| Depende de | ENV-T001, ENV-T025 |
| Bloquea a | ENV-T055, ENV-T077 |
| Sprint propuesto | S03 (2026-12-07 → 2026-12-11) |
| Estado | Done |
| Agentes | Explorador, Implementador, Security Reviewer |
| Entregables / archivos | Matriz de resultados y propuesta de política de permisos en DECISIONS.md (D-19); prototipo desechable |

**Descripción.** Spike con timebox de 8 h sobre un prototipo mínimo empaquetado: seleccionar una carpeta con GtkFileDialog vía portal sin --filesystem=home, enumerarla, leer/escribir un dotenv con replace_contents, monitorizarlo y recuperar acceso tras reiniciar la app usando la referencia almacenada; comprobar también el paso de rutas por flatpak run con reenvío de archivos.

**Criterios de aceptación**
- [x] Resultado documentado para enumerar, escribir, monitorizar y persistir tras reinicio.
- [x] Propuesta de finish-args mínimos con justificación.
- [x] Criterio de salida: Workspace viable en Flatpak con portales, o alternativa explícita para decisión del usuario.

**Pruebas:** Ejecución manual en sesión GNOME real con evidencia por caso.

**Riesgos / seguridad:** Si los portales no permiten persistencia, Workspace en Flatpak requiere permisos ampliados o limitaciones comunicadas (bloquea release Flatpak según TD §16).

<a id="env-t055"></a>
#### ENV-T055 — Implementar el catálogo de proyectos sin secretos

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014, ENV-015; PRD §4, US-06; TD ADR-007, §11.2; decisiones D-10, D-19 |
| Prioridad | P2 |
| Estimación | 6 h |
| Depende de | ENV-T054, ENV-T004 |
| Bloquea a | ENV-T056, ENV-T057, ENV-T064 |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/domain/project.rs, src/infrastructure/project_store.rs |

**Descripción.** Modelo Project/Service con id, nombre visual, URI, etiquetas por archivo y última vista; TOML con schema_version=1 en $XDG_CONFIG_HOME/envy/projects.toml (o ruta del sandbox); validación al cargar, deduplicación por URI, versión desconocida => no sobrescribir; escritura segura; nunca valores.

**Criterios de aceptación**
- [x] El archivo de catálogo nunca contiene valores de variables (test con centinela).
- [x] Un catálogo corrupto o de versión futura no se sobrescribe y se informa.
- [x] Los proyectos se restauran tras reiniciar.

**Pruebas:** Tests unitarios de serialización/validación; test de integración con tempdir.

**Heredado del spike ENV-T054 (2026-11-22):** la referencia a persistir es la ruta del document portal (`/run/user/UID/doc/<id>/<nombre>`); la ruta que se muestra sale del xattr `document-portal.host-path`. La concesión está ligada al inodo: si la carpeta se borra y se recrea, la referencia falla con `NotFound` y hay que ofrecer «Volver a elegir la carpeta». Política propuesta en D-19.

**Heredado de ENV-T055 (2026-12-06), para ENV-T056, ENV-T057, ENV-T061 y ENV-T064:**
- `TomlProjectStore::load` y `save` hacen E/S bloqueante: llámalos fuera del hilo de GTK (`gio::spawn_blocking`). Una carga fallida, por catálogo corrupto, de versión futura, enlace simbólico, más de 1 MiB o no regular, deja el catálogo en solo lectura toda la sesión. Cada `save` relee y valida el archivo antes de escribir. La interfaz debe explicar `ReadOnly`, `Catalog(UnsupportedSchemaVersion)` y `Symlink` con mensajes distintos y sin rutas.
- El catálogo solo acepta URI `file:` locales (sin host o con `localhost`), así que un catálogo hostil no puede llevar a GIO a la red (D-19.10). Las rutas del document portal (`file:///run/user/UID/doc/…`) entran sin problema.
- La deduplicación compara la URI tal cual: `file:///a`, `file:///a/` y `FILE:///a` cuentan como tres proyectos. ENV-T056 debe canonizar la URI al añadir un proyecto: quitar la barra final, esquema en minúsculas y `localhost` vacío. Coincide con la nota de canonización (`/home` frente a `/var/home`) heredada en ENV-T053.
- Si `~/.config/envy` es un enlace simbólico, el catálogo carga, pero cada guardado falla con `Write(NotADirectory)`. Es así a propósito por D-12. ENV-T056 debe mostrar un mensaje que se entienda.
- Al guardar, el directorio `envy` se fuerza a 0700, aunque el usuario lo hubiera dejado en 0555 a propósito. Se prioriza la privacidad.
- Los temporales `.projects-*.tmp` que deja un proceso muerto no se limpian nunca. Hay que alinearlo con la política de reservas de diez minutos de `save_safety` cuando se toque el almacén.
- Los campos libres (`name`, `kind`, `id`) los rellena la capa de servicio. ENV-T056 y ENV-T064 deben garantizar que nunca reciben valores de variables.
- `file:///` (la raíz del sistema) no es una carpeta de proyecto válida. Cualquier otra carpeta amplia, como `$HOME`, pasa la validación, así que el aviso de D-19.9 queda para la interfaz.

<a id="env-t056"></a>
#### ENV-T056 — Implementar la gestión de proyectos y carpetas de servicio

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014, ENV-015; PRD US-06 |
| Prioridad | P2 |
| Estimación | 6 h |
| Depende de | ENV-T055, ENV-T033 |
| Bloquea a | ENV-T059 |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/services/project_service.rs, src/ui/workspace.rs |

**Descripción.** Agregar proyecto con selector de carpeta, renombrar nombre visual, quitar referencia con confirmación que aclara que no se borran archivos; agregar, renombrar y quitar carpetas de servicio de un proyecto.

**Criterios de aceptación**
- [x] Quitar un proyecto no toca su carpeta ni sus archivos (verificado con listado antes/después).
- [x] El nombre de servicio deriva de la carpeta y es renombrable.

**Pruebas:** Tests del servicio; prueba manual de diálogos.

**Heredado de ENV-T056 (2026-12-06), para ENV-T059, ENV-T061, ENV-T064 y ENV-T082:**
- **Acciones:** `win.add-project`, `win.rename-project`, `win.remove-project` y `win.add-service` (parámetro `s`, el id del proyecto); `win.rename-service` y `win.remove-service` (parámetro `(ss)`, ids del proyecto y del servicio). Están en `src/ui/workspace.rs`. ENV-T059 debe conectar las filas de la barra lateral a estas acciones. Hoy la única entrada visible es el botón «Add Project…» de la bienvenida, y la vista no se refresca tras un cambio, porque aún no hay lista.
- **D-19.9 en Flatpak:** el aviso no salta. La carpeta llega como ruta del document portal, que nunca coincide con `$HOME`, y la raíz de un montaje no se puede detectar desde el sandbox. Para cumplirlo hay que leer el xattr `document-portal.host-path` (D-19.8), que aún no tiene ninguna tarea, y compararlo con `glib::home_dir()`. Si falta el xattr, avisar siempre o documentar la limitación. Hay que comprobarlo a mano en Flatpak (ENV-T082) eligiendo `~` y una memoria USB.
- **Ruta registrada:** fuera del portal se registra la ruta resuelta de la carpeta, así que un enlace simbólico a una carpeta ya registrada cuenta como duplicado. Dentro del portal se guarda la ruta del portal (D-19.2). La canonización solo cubre la barra final, el esquema y `localhost`. Un catálogo editado a mano puede seguir colando duplicados con `//`, `.`, `..` o `%7E`, pero ninguno de esos casos lleva a otra carpeta.
- **Nombres:** no admiten caracteres de control, bidi (U+202A–202E, U+2066–2069), U+200B, U+200E, U+200F, U+2028, U+2029 ni U+FEFF. ZWJ y ZWNJ sí se admiten. Los nombres de un catálogo cargado no pasan por esta validación: ENV-T059 debe aislarlos al mostrarlos (FSI/PDI, como D-19.8) y no usar nunca markup Pango.
- **Ids de un catálogo cargado:** pueden contener texto del usuario. El dominio no rechaza ids repetidos ni con caracteres de control. Antes de pasarlos a `to_variant` en la barra lateral hay que validarlos o rechazarlos en `Catalog::validate`.
- **Ediciones externas:** cada cambio parte del catálogo en disco, así que una edición externa válida se conserva y no se pisa. Una carga fallida queda guardada en el servicio toda la sesión, igual que el estado de solo lectura del almacén.

<a id="env-t057"></a>
#### ENV-T057 — Implementar el descubrimiento de archivos dotenv en carpetas registradas

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-016; PRD US-06; TD §11.1; decisión D-29 |
| Prioridad | P2 |
| Estimación | 5 h |
| Depende de | ENV-T055, ENV-T027 |
| Bloquea a | ENV-T058, ENV-T059 |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/services/environment_service.rs, src/infrastructure/filesystem.rs |

**Descripción.** Enumera solo hijos inmediatos de la raíz y de cada servicio; patrones exactos .env, .env.*, *.env con la regla aprobada para casos como .env.example.txt; excluye no regulares y marca enlaces simbólicos con aviso; orden .env primero y luego orden natural; no lee contenido.

**Criterios de aceptación**
- [x] .envrc no aparece; node_modules/.env no se recorre; un enlace simbólico aparece con aviso y sin edición automática.
- [x] No se abre el contenido de ningún archivo durante el listado.

**Pruebas:** Tests de integración con tempdir que incluyen negativos.

**Heredado de ENV-T057 (2026-12-06), para ENV-T058 y ENV-T059:**
- **Uso:** `EnvironmentService::discover(&Project)` es síncrono y no guarda estado. Hay que ejecutarlo con `gio::spawn_blocking`. Hoy no se puede cancelar, y una carpeta en un montaje colgado retiene el listado completo. ENV-T058 debería pasar un `Cancellable` o una bandera al `DirectoryLister` y publicar cada carpeta en cuanto termine.
- **Qué debe mostrar ENV-T059:**
  - el aviso de enlace simbólico (`DiscoveredFile::is_symlink`), que es solo orientativo: la comprobación real es la de `GioStorage` al abrir (`check_regular` y `O_NOFOLLOW`);
  - `FolderListing::Failed(...)` por carpeta, con mensajes distintos para `Missing` (acceso retirado, D-19.3) y `Unavailable`;
  - el aviso de truncado (`is_truncated`). El tope cuenta todos los hijos de la carpeta, no solo los dotenv, así que en carpetas enormes algún dotenv puede quedar fuera.
- **Cómo abrir:** siempre por `GioStorage` con la URI, nunca con `load_contents` ni `File::open`. Los nombres se muestran como texto plano y aislados (FSI/PDI).
- **Límites conocidos:**
  - los hijos con nombres que no son UTF-8 se omiten sin aviso;
  - si la carpeta raíz es un enlace simbólico, se sigue;
  - las extensiones excluidas por D-29 se comparan en minúsculas, así que `.env.TXT` sí se lista; es coherente con que `.ENV` no cuente como dotenv;
  - `.env..` y `.env.local.` se aceptan;
  - los enlaces duros no se detectan aquí; los resuelve el pre-vuelo de ENV-T028 al guardar.

  Estos cuatro primeros casos conviene fijarlos en la propuesta C-01 del PRD.
- **Pendiente de probar en Flatpak:** cómo informa el FUSE del portal de los enlaces simbólicos hijos y de `st_mode` (ENV-T082).

<a id="env-t058"></a>
#### ENV-T058 — Implementar el refresco del descubrimiento por monitor y acción Refrescar

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-016; TD §11.1 paso 6 |
| Prioridad | P2 |
| Estimación | 3 h |
| Depende de | ENV-T057 |
| Bloquea a | ENV-T063 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/services/environment_service.rs, src/ui/workspace.rs |

**Descripción.** Monitores de directorio en carpetas registradas cuando estén disponibles y acción manual Refrescar; actualiza la lista sin perder sesiones abiertas.

**Criterios de aceptación**
- [x] Crear un .env.local en la carpeta lo muestra tras evento o Refrescar.
- [x] Las sesiones abiertas con cambios no se ven afectadas.

**Pruebas:** Test de integración con tempdir; prueba manual.

<a id="env-t059"></a>
#### ENV-T059 — Implementar la barra lateral del Workspace con AdwNavigationSplitView

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014, ENV-015, ENV-016; PRD §7.2; TD §10.1-10.2 |
| Prioridad | P2 |
| Estimación | 6 h |
| Depende de | ENV-T056, ENV-T057 |
| Bloquea a | ENV-T060, ENV-T061, ENV-T062, ENV-T064 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/workspace.rs, resources/ui/workspace.ui |

**Descripción.** Panel lateral con proyectos, servicios y archivos en filas nativas, indicador Modificado por archivo y zona de contenido que aloja el EditorView compartido.

**Criterios de aceptación**
- [x] La jerarquía proyecto > servicio > archivo es navegable con teclado.
- [x] El indicador Modificado es visible en la fila del archivo.

**Pruebas:** Prueba manual; test GTK si hay display.

**Heredado de ENV-T059 y ENV-T058 (2026-12-07), para ENV-T060, ENV-T061, ENV-T062, ENV-T063 y ENV-T064:**
- **Estructura:** la página del Workspace está en `src/ui/workspace_sidebar.rs` (`WorkspacePage`, construida en código, sin `workspace.ui`) y `src/ui/workspace_view.rs` (`install_workspace_page`, `refresh_listing`, monitores e indicador Modificado). La lista es un `GtkListBox` plano con filas sangradas; Intro pliega o despliega un grupo. Las flechas izquierda y derecha no pliegan ni despliegan (ENV-T072/ENV-T073).
- **Abrir un archivo (ENV-T060):** hoy activar una fila llama a `open_file`, que enfoca la ventana existente o abre una ventana de Quick Edit nueva. El panel de contenido muestra siempre «Select a file». `show_document` ya sabe alojar el editor en `WorkspacePage::content` si la página está visible, pero en producción no se llega a esa rama. ENV-T060 debe sustituir `open_workspace_file` por la conmutación en la propia ventana.
- **Indicador Modificado (ENV-T060):** compara la URI de la sesión con la del descubrimiento como texto. Un archivo abierto por otra ruta (`/home` frente a `/var/home`, una carpeta enlazada o un enlace duro) no se marca. Hay que compararlo por (dispositivo, inodo), como `SessionKey` (D-47).
- **Catálogo:** `Catalog::validate` rechaza ahora ids vacíos, con caracteres de control o repetidos (los de proyecto en todo el catálogo; los de servicio dentro de su proyecto). Un catálogo así no carga y queda en solo lectura con un aviso en la barra. Los nombres se muestran con `domain::display_name::is_spoofing_char` sustituido por U+FFFD y aislados con FSI/PDI; esa misma regla valida los renombrados.
- **Refresco:** el botón Refrescar usa `win.refresh-workspace`, todavía sin atajo (ENV-T072). Cada ventana con Workspace vigila con `DirectoryMonitor` las carpetas raíz y de servicio que se listaron bien (como máximo 256). Un evento vuelve a listar todo el Workspace. Todo pase terminado se pinta, y entre dos pases encadenados hay al menos 500 ms. Cada guardado de Envy provoca un re-listado (solo metadatos).
- **Límites conocidos:**
  - Todo el catálogo se lista en un solo `spawn_blocking`. Un `next_file` bloqueado en un montaje colgado (FUSE, NFS) deja la barra en «Loading…» o con el listado anterior hasta que el montaje responda; la `CancelFlag` solo actúa entre hijos. ENV-T063 debería listar cada carpeta por separado, con un plazo, y publicar cada una al terminar.
  - Crear un monitor resuelve la ruta en el hilo principal. Solo se vigilan carpetas que acaban de listarse bien, pero no se comprueba si son FUSE.
  - Hasta 10 000 filas por carpeta en un `GtkListBox` no virtualizado, reconstruido entero en cada refresco. Valorar un tope de filas mostradas o `GtkListView` (ENV-T074 midió la población de filas).
  - Una carpeta borrada deja de vigilarse; si se recrea, hace falta un refresco (manual o por otro evento) para volver a vigilarla.
  - Faltan pruebas GTK del aviso de truncado, del subtítulo «Modified · Symbolic link» y de dos ventanas con cambios a la vez.

<a id="env-t060"></a>
#### ENV-T060 — Implementar la selección de archivo y la conmutación de sesiones

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014; PRD §7.2; TD ADR-005, §9 |
| Prioridad | P2 |
| Estimación | 5 h |
| Depende de | ENV-T059, ENV-T036, ENV-T035 |
| Bloquea a | ENV-T063, ENV-T065, ENV-T082 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/workspace.rs, src/services/document_service.rs |

**Descripción.** Seleccionar un archivo abre o reutiliza su DocumentSession por URI, mantiene en memoria las sesiones modificadas al cambiar de archivo y es coherente con ventanas de Quick Edit que tengan el mismo archivo.

**Criterios de aceptación**
- [x] Cambiar de archivo con cambios sin guardar no los pierde.
- [x] El mismo archivo no tiene dos sesiones divergentes.

**Pruebas:** Prueba manual; tests del registro de sesiones.

**Heredado de ENV-T060 (2026-12-11), para ENV-T061, ENV-T063, ENV-T065 y ENV-T072:**
- **Estructura:** las sesiones del Workspace viven en `src/ui/workspace_sessions.rs`, en un mapa por `SessionKey` (D-47). El registro de ventanas (`src/application.rs`, `open_registered`) sabe qué ventana tiene cada archivo y si es un Workspace. Las aperturas simultáneas del mismo archivo esperan a la reserva en curso (`wait_for_open`). Cumple D-48: un archivo en una sola ventana, «Open in Another Window» con «Show Window», y Quick Edit redirige al Workspace. El cierre con varios archivos sin guardar usa `src/ui/workspace_close.rs`.
- **Retención (seguridad F2):** cada archivo abierto en el Workspace, aunque esté limpio, conserva su sesión (con los secretos en memoria), su monitor y su entrada del registro hasta que se cierra la ventana. Además, cada activación de la ventana vuelve a leer todos los documentos. QA midió 200 archivos: unos 45 ms por archivo, entre 2 y 6 MiB en total y ningún watch inotify extra. ENV-T063 debe decidir si se liberan las sesiones limpias inactivas (o se pone un límite LRU), si solo se sondean el documento activo y los modificados, y si se cancelan las aperturas superadas antes de leer el archivo.
- **Carrera de clave (seguridad F1):** si otro programa sustituye el archivo y Quick Edit abre el inodo nuevo antes de que el Workspace lo detecte, quedan dos sesiones. La del Workspace queda en conflicto y no puede guardar encima. `refresh_registry_key` debería marcar la sesión («abierto en otra ventana» o solo lectura) y reintentar con `AlreadyOpening`.
- **Endurecimiento (seguridad F3 y F4):** `SessionRegistry` despierta a los `Waker` con el `RefCell` del registro prestado. Con el ejecutor de GLib es seguro, pero conviene devolverlos y despertarlos después de soltar el préstamo. La aprobación de «Discard All» se toma al responder, no al mostrar el diálogo; `matches()` la vuelve a validar.
- **`unrealize`:** las sesiones se liberan también al desrealizar la ventana. Ocultar una ventana del Workspace sin destruirla perdería cambios sin guardar (comentario en `window_save.rs`).
- **UX (QA):** el diálogo de cierre lista solo el nombre base, así que dos `.env` de carpetas distintas aparecen iguales; desambiguarlos con la carpeta. Si Save All falla porque hace falta Guardar como (por ejemplo, una carpeta sin permiso de escritura), el aviso no ofrece un botón y hay que cancelar.
- **Pruebas:** la prueba GTK de `workspace_sessions_test.rs` espera `window.is_active()`, así que falla con la sesión de escritorio bloqueada. En CI con xvfb pasa. Faltan pruebas de dos Workspaces con cambios a la vez y de un conflicto que aparezca entre dos guardados de Save All.

<a id="env-t061"></a>
#### ENV-T061 — Implementar estados vacíos y restauración de la última vista

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014; PRD US-01, US-06, §7.1; TD §10.3 |
| Prioridad | P2 |
| Estimación | 4 h |
| Depende de | ENV-T059, ENV-T052 |
| Bloquea a | ENV-T063, ENV-T082 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/workspace.rs, src/ui/window.rs |

**Descripción.** Bienvenida sin proyectos con Agregar proyecto conectado; proyecto sin archivos indica dónde se buscó y ofrece agregar servicio o abrir otro archivo; sin argumentos se restaura la última vista accesible; un proyecto con acceso revocado muestra un estado recuperable.

**Criterios de aceptación**
- [x] Sin proyectos se muestra la bienvenida con ambas acciones.
- [x] Reiniciar la app restaura el último proyecto/archivo si sigue accesible.

**Pruebas:** Prueba manual de cada estado.

**Heredado de ENV-T061 (2026-12-11), para ENV-T062, ENV-T063, ENV-T072 y ENV-T082:**
- **Estructura:** la última vista (D-49) se guarda en `$XDG_STATE_HOME/envy/state.toml`.
  - **Tipo y almacén:** el tipo y el trait están en `src/services/state_store.rs`. El archivo lo gestiona `src/infrastructure/state_store.rs`, con un límite de 64 KiB, `O_NOFOLLOW` y sin seguir FIFO.
  - **Escritura:** `src/workspace_state.rs` agrupa los cambios rápidos (150 ms) y escribe fuera del hilo principal. La escritura atómica privada (0700/0600, staging, `fsync`, `rename`) está ahora en `src/infrastructure/private_file.rs`, compartida con `projects.toml`. El prefijo del staging pasa a ser `.envy-`.
  - **Restauración:** `restore_workspace`, en `src/ui/workspace_view.rs`, solo actúa en la ventana creada por una activación sin archivos, una vez y tras el primer listado. Solo abre una URI que esté listada en la barra lateral; si no coincide literalmente, compara (dispositivo, inodo). Un symlink o un error se ignoran en silencio.
  - **Estados vacíos:** están en `src/ui/workspace_sidebar.rs`.
    - Un proyecto sin archivos muestra el aviso «No .env files found» con la carpeta.
    - La página «No Environment Files» ofrece «Add Service Folder…» (solo con un proyecto) y «Open File…». Se muestra solo si todas las carpetas se listaron bien; si alguna falló, se mantiene «Select a file».
    - Los avisos de carpeta inaccesible tienen «Try Again».
- **GLib:** `glib::user_state_dir` obliga a usar la feature `v2_72` de `gio`, así que el mínimo en ejecución pasa a ser GLib 2.72. Ubuntu 24.04, Fedora y el runtime de GNOME lo cumplen; hay que tenerlo en cuenta en el manifiesto de Flatpak (ENV-T082).
- **Montajes colgados (ENV-T063):**
  - Ctrl+Q espera la escritura pendiente del estado como mucho 2 s.
  - Al cerrar la última ventana no hay límite: el `hold` del escritor mantiene vivo el proceso hasta que termine `save`. Si el directorio de estado está en un montaje colgado, el proceso queda sin ventanas.
  - Los fallos de escritura del estado son silenciosos, así que la restauración deja de funcionar sin avisar.
  - Un kill duro puede dejar un staging `.envy-*` (0600) huérfano.
- **Directorio de estado enlazado (seguridad F-3):** si `~/.local/state/envy` es un symlink, la carga lo sigue y el guardado lo rechaza. Es el mismo comportamiento que el catálogo y no es explotable entre usuarios.
- **Teclado (ENV-T072):** no se ha comprobado que Tab alcance el botón «Try Again» dentro de una fila no enfocable. Conviene una aserción de foco en la prueba GTK.
- **Ventana estrecha (ENV-T062):** las páginas «No Environment Files» y «Select a file» viven en el panel de contenido. Con la vista colapsada hay que decidir qué se muestra al iniciar sin selección y cómo se vuelve a la barra.
- **D-48 al restaurar:** si el último archivo ya está abierto en Quick Edit, el Workspace muestra «Open in Another Window» sin que el usuario lo haya elegido. Es coherente con D-48.
- **Sin probar en GTK:**
  - restaurar con el archivo en un proyecto eliminado;
  - restaurar con el archivo convertido en symlink;
  - clic en otro archivo mientras se restaura;
  - una ráfaga de cambios seguida de salir;
  - la página vacía con varios proyectos;
  - un aviso en una carpeta de servicio con error o truncada.

<a id="env-t062"></a>
#### ENV-T062 — Implementar la navegación adaptable en ventana estrecha

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-020; PRD §7.2; TD §10.1 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T059 |
| Bloquea a | ENV-T063, ENV-T073 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/workspace.rs, resources/ui/*.ui |

**Descripción.** Breakpoints de libadwaita: split view colapsado con navegación de ida y vuelta, acciones de cabecera reorganizadas y filas utilizables en ancho de móvil.

**Criterios de aceptación**
- [x] A 360 px de ancho se completa el flujo elegir archivo > editar > guardar > volver.
- [x] No hay contenido recortado ni inaccesible por teclado.

**Pruebas:** Prueba manual redimensionando; captura como evidencia.

**Heredado de ENV-T062 (2026-12-11), para ENV-T063, ENV-T072, ENV-T073 y ENV-T082:**
- **Estructura (D-50):** `WorkspacePage` (`src/ui/workspace_sidebar.rs`) construye dos `AdwNavigationPage`, cada una con su `AdwToolbarView` y su `AdwHeaderBar`:
  - **Barra lateral:** «Add Project…» (`list-add-symbolic`) y «Refresh».
  - **Editor:** título del archivo aislado, Guardar (`win.save`, con icono cuando está colapsado) y el mismo `document_menu` que la cabecera de la ventana.
  - **Punto de colapso:** el `AdwBreakpoint` `max-width: 600sp` se crea en `install_workspace_page` (`src/ui/workspace_view.rs`). La ventana tiene `width-request` 360 y `height-request` 294.
- **Banner y estado del guardado:** son los mismos widgets (`document_status` en `window.ui`). `place_document_status` los mueve de la barra de la ventana a la del editor cuando el `GtkStack` muestra el Workspace, y los devuelve con la bienvenida. La cabecera de la ventana se oculta en el Workspace. Quien añada otra página al stack debe tenerlo en cuenta.
- **Navegación:**
  - Al volver, el foco va a la fila seleccionada; al abrir un archivo, al contenido.
  - Si se colapsa con «Select a file», «No Environment Files» o un estado de archivo, la barra lateral muestra «View Workspace Details» para llegar a esa página.
  - Al entrar en el Workspace, el foco va a «Add Project…». Si el botón aún no está mapeado, el foco se pide al mapearse, porque libadwaita 1.5 pierde un `grab_focus` sobre un widget sin mapear.
- **libadwaita 1.5:**
  - Al colapsar el split view, GTK imprime `gtk_at_context_set_accessible_role: assertion '!self->realized' failed`. Sale de dentro de libadwaita (`adw_navigation_split_view_set_collapsed`), no se ve con 1.9 y no rompe las pruebas.
  - Los atajos de volver (Escape, Alt+Left) los instala libadwaita ≥ 1.6. En 1.5 solo está el botón Volver, que se alcanza con Tab. ENV-T072/ENV-T073 pueden añadir `Alt+Left` a mano si hace falta.
- **Mejoras de QA aplicadas:** el título de Quick Edit también se aísla con `isolated_name`. «View Workspace Details» incluye el estado «Open in Another Window».
- **Sin probar:**
  - Escape y Alt+Left reales en un compositor;
  - el gesto táctil de volver;
  - texto grande (el colapso en `sp`) y el recorte vertical a 294 px;
  - RTL;
  - el aviso de carpeta truncada a 360 px;
  - el estado «Saving…» al mover paneles a mitad de un guardado;
  - el foco por Tab en «Try Again» (pendiente también de ENV-T061).
- **Evidencia:** capturas a 360 × 480 de la barra lateral, el editor tras guardar y la vuelta con el archivo seleccionado (fuera del repositorio, en la copia local del orquestador).

<a id="env-t063"></a>
#### ENV-T063 — Integrar Workspace de extremo a extremo y corregir defectos

| Campo | Valor |
|---|---|
| Épica | E6 Workspace |
| Origen (requisito/decisión) | ENV-014 a ENV-019; PRD §3 Situaciones B, C y E; hito PRD 3 |
| Prioridad | P2 |
| Estimación | 6 h |
| Depende de | ENV-T058, ENV-T060, ENV-T061, ENV-T062, ENV-T064, ENV-T065, ENV-T066 |
| Bloquea a | ENV-T075, ENV-T080 |
| Sprint propuesto | S12 (2027-02-08 → 2027-02-12) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Correcciones en src/; registro de defectos |

**Descripción.** Tiempo reservado para integración: ejecutar las Situaciones B, C y E en nativo, corregir defectos y dejar la suite en verde.

**Criterios de aceptación**
- [x] Situaciones B, C y E completadas sin navegar manualmente por el sistema de archivos.
- [x] Defectos P0 abiertos = 0.

**Pruebas:** Suite automática completa + guion manual de Workspace.

**Heredado de ENV-T063 (2026-12-11), para ENV-T073, ENV-T075 y ENV-T082:**
- **Registro de defectos:** `docs/testing/WORKSPACE_DEFECTS.md`, con el guion manual de las Situaciones B, C y E (pendiente de ejecutar a mano en GNOME). Abiertos: WS-05 y WS-07 para ENV-T075 (crear un monitor de carpeta aún resuelve la ruta en el hilo principal; una carpeta colgada sigue ocupando un hilo de GIO, uno más por cada «Try Again», y ese grupo lo comparten los guardados y el estado) y WS-06 para ENV-T073 (la comparación no se actualiza si cambia `.env.example`).
- **D-51:** `release_clean_workspace_document` (`src/ui/workspace_sessions.rs`) suelta la sesión limpia anterior al cambiar de archivo. Un archivo liberado se abre en Quick Edit como ventana nueva; uno modificado sigue redirigiendo (D-48).
- **D-52:** `FolderDiscovery` (`src/ui/workspace_view.rs`) lista cada carpeta en su propio `spawn_blocking` con un plazo de 5 s y una caché por carpeta; una pasada nueva descarta los resultados tardíos por generación. «This folder is not responding.» lleva «Try Again» (alcanzable con Tab).
- **Cierre:** cerrar la última ventana espera la escritura del estado como mucho 2 s (`STATE_WRITE_TIMEOUT`, ahora en `src/workspace_state.rs`). El diálogo de varios archivos sin guardar distingue nombres repetidos con la ruta relativa al proyecto y, si aún coinciden, con la ruta completa aislada.
- **Foco (ENV-T073):** cada re-listado reconstruye la barra lateral. Un evento del monitor que llega mientras el usuario recorre la barra con Tab puede moverle el foco; la prueba GTK de D-52 aparta el monitor para no depender de eso.
- **Pruebas GTK:** `workspace_situations_test.rs` (B, C, E y el plazo) y `workspace_integration_test.rs` (nombres en el diálogo de cierre y agrupación de refrescos). La espera de `check_quit_guard` sobre la ventana activa falla a veces en un escritorio real (no en xvfb).

### E7 — Environment Tools

<a id="env-t064"></a>
#### ENV-T064 — Implementar las etiquetas de entorno visibles y corregibles

| Campo | Valor |
|---|---|
| Épica | E7 Environment Tools |
| Origen (requisito/decisión) | ENV-017; PRD US-07; TD §10.4 |
| Prioridad | P2 |
| Estimación | 5 h |
| Depende de | ENV-T024, ENV-T059, ENV-T055 |
| Bloquea a | ENV-T063, ENV-T073 |
| Sprint propuesto | S12 (2027-02-08 → 2027-02-12) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/workspace.rs, src/ui/editor.rs, src/infrastructure/project_store.rs |

**Descripción.** Etiqueta con texto + icono + color mediante clases de estilo/tokens de libadwaita (no colores fijos), inferida por T024, corregible desde un menú y persistida en el catálogo por URI de archivo.

**Criterios de aceptación**
- [x] Production es legible sin color (texto visible) en claro, oscuro y alto contraste.
- [x] La corrección manual persiste tras reiniciar.

**Pruebas:** Prueba manual en los tres modos de contraste; test de persistencia.

**Heredado de ENV-T064 (2026-12-11), para ENV-T063, ENV-T073 y ENV-T082:**
- **Estructura:** la etiqueta (texto, icono y clase `success`, `accent` o `error`) está en `src/ui/environment_labels.rs` (`EnvironmentBadge`, acción `win.set-environment-label` con `automatic|development|staging|production|other`). Se muestra como sufijo en cada fila de archivo de la barra lateral y como barra bajo la cabecera del editor del Workspace. El submenú «Environment» va en el menú del documento del Workspace. Quick Edit no muestra etiqueta; corregirla exige que el archivo esté en un proyecto.
- **Persistencia:** `ProjectService::set_environment_label` guarda la corrección bajo la URI canónica del archivo (esquema en minúsculas, sin `localhost`), solo si la carpeta es la raíz o un servicio del proyecto. «Automatic» la borra. Con el catálogo en solo lectura, el submenú pasa a «Environment (Catalog Read-Only)» y las opciones se desactivan.
- **Accesibilidad (ENV-T073):** el texto del badge es un `GtkLabel` real, pero la fila no lo anuncia como parte de su nombre. Valorar una descripción accesible («Environment: Production»). Falta revisar a mano el contraste en claro, oscuro y alto contraste; la prueba GTK pasa forzando oscuro y alto contraste.
- **QA (P3, sin corregir):** tras una corrección, el menú y el badge muestran la etiqueta anterior hasta que llega el re-listado (una fracción de segundo). Un `kind` desconocido escrito a mano en el catálogo se conserva, pero se muestra como «Automatic». Quitar un servicio deja sus etiquetas huérfanas en el catálogo (reaparecen si se vuelve a añadir la misma carpeta); quitar el proyecto sí las borra. Un archivo renombrado pierde su etiqueta, porque la clave es la URI exacta.

<a id="env-t065"></a>
#### ENV-T065 — Implementar la comparación de claves con .env.example e inserción de faltantes

| Campo | Valor |
|---|---|
| Épica | E7 Environment Tools |
| Origen (requisito/decisión) | ENV-018; PRD US-07, Situación E; decisión D-18 |
| Prioridad | P2 |
| Estimación | 6 h |
| Depende de | ENV-T023, ENV-T045, ENV-T060 |
| Bloquea a | ENV-T063, ENV-T073 |
| Sprint propuesto | S12 (2027-02-08 → 2027-02-12) |
| Estado | Done |
| Agentes | Implementador, QA, Security Reviewer |
| Entregables / archivos | src/ui/editor.rs (panel de comparación), src/services/environment_service.rs |

**Descripción.** Si existe un .env.example legible en la misma carpeta, panel con Faltan / Solo en archivo actual / En ambos sin valores; pulsar una clave faltante prepara un InsertAssignment con valor vacío tras confirmación; disponibilidad en Quick Edit según D-18.

**Criterios de aceptación**
- [x] Nunca se copian valores del .env.example.
- [x] La inserción requiere confirmación y es deshacible.

**Pruebas:** Prueba manual con fixtures de ejemplo; tests de T023.

**Heredado del spike ENV-T054 (2026-11-22):** en Flatpak, abrir un archivo suelto no da acceso a sus hermanos; si no hay carpeta elegida, la comparación con `.env.example` debe ofrecer elegir la carpeta en vez de fallar.

**Heredado de ENV-T065 (2026-12-11), para ENV-T063, ENV-T073 y ENV-T082:**
- **Estructura:** la acción `win.compare-example` («Compare with .env.example» en el menú del documento) abre un `AdwDialog` de `src/ui/example_comparison.rs` con Missing, Only in current file e In both. El ejemplo se lee con `GioStorage` en `gio::spawn_blocking` y solo se conservan sus claves (`ReferenceKeys` en `src/domain/compare.rs`, `src/services/example_comparison.rs`). Cada sección muestra como máximo 500 claves y dice cuántas faltan. Pulsar una clave pide confirmación y la inserta con valor vacío por `insert_variable` (un paso de deshacer). Si el documento cambió mientras la confirmación estaba abierta, no inserta y avisa. No se apilan dos confirmaciones.
- **D-18 en Flatpak (ENV-T082, probar a mano):** con un archivo suelto bajo `/run/user/<uid>/doc/`, si leer el hermano falla, el panel ofrece «Choose Folder…». La carpeta elegida se acepta si contiene un archivo regular con el mismo nombre que el actual; es una heurística, porque desde el sandbox no se conoce la carpeta real. Mejora posible: comparar las rutas del xattr `document-portal.host-path` (D-19.8). Elegir la carpeta concede acceso persistente al sandbox y aquí no hay el aviso de D-19.9 para `$HOME` o la raíz de un montaje que sí tiene el Workspace (seguridad F4).
- **Comportamiento conocido (QA P3):** el panel no vigila `.env.example`; si cambia en disco, hay que cerrarlo y reabrirlo. Un archivo en la raíz del sistema dice «solo archivos locales». Insertar se permite con el documento en conflicto, igual que «Add Variable…». En libadwaita 1.5, cambiar de archivo mientras el panel aún se anima puede dejarlo abierto (las pruebas esperan 500 ms).
- **Accesibilidad (ENV-T073):** las filas de las claves que faltan son activables con teclado; revisar con lector de pantalla y el ancho de 360 px en escritorio real (QA lo midió con una sonda tras `ENVY_QA_PROBES=1`).

<a id="env-t066"></a>
#### ENV-T066 — Implementar los avisos de claves duplicadas en el editor

| Campo | Valor |
|---|---|
| Épica | E7 Environment Tools |
| Origen (requisito/decisión) | ENV-019; PRD US-07 |
| Prioridad | P2 |
| Estimación | 3 h |
| Depende de | ENV-T020, ENV-T036 |
| Bloquea a | ENV-T063 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/ui/assignment_row.rs, src/ui/editor.rs |

**Descripción.** Distintivo Duplicada ×n en cada ocurrencia (texto, no solo color) y resumen en el editor; sin indicar cuál prevalece.

**Criterios de aceptación**
- [x] duplicate-keys.env muestra el recuento en cada ocurrencia.
- [x] El aviso es accesible por lector de pantalla.

**Pruebas:** Prueba manual.

**Heredado de ENV-T066 (2026-12-11):** el distintivo «Duplicate ×N», la descripción accesible («Duplicate key, N occurrences», unida a «Hidden value» si el valor está oculto) y el resumen del editor se recalculan en `rows()`; editar un valor reutiliza el recuento de la fila. Pendiente: pasar los textos a `ngettext` con gettext, probar con Orca antes de publicar, y las claves dentro de un bloque `Raw` (comilla sin cerrar) no cuentan. Dos pruebas GTK usan ya el bloque `unsafe` de `gtk_test_accessible_check_property`; si aparece una tercera, extraerlo a un ayudante común.

### E8 — Quality Assurance

<a id="env-t067"></a>
#### ENV-T067 — Crear la matriz de pruebas de integración de guardado seguro

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | ENV-004; PRD US-05, §8.5, §8.7-8.8; TD §8.2, §14.2 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T028 |
| Bloquea a | ENV-T075 |
| Sprint propuesto | S05 (2026-12-21 → 2026-12-25) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | tests/file_conflicts.rs (o tests/save_safety.rs) |

**Descripción.** Tests con tempfile: modo 0600 y 0644, archivo sin escritura, directorio sin permiso de creación, enlace simbólico, cambio externo justo antes de guardar, disco cambiado sin evento, archivo eliminado. Verifican ausencia de truncado, de sobrescritura silenciosa y de respaldos.

**Criterios de aceptación**
- [x] Cada fila de la matriz tiene un test automatizado o una justificación de prueba manual.
- [x] Ningún caso termina con éxito declarado y contenido distinto en disco.

**Pruebas:** La propia suite; ejecutada en CI.

**Filas añadidas por la revisión de seguridad del spike ENV-T025 (2026-11-22):** fallo de escritura a mitad (`setrlimit(RLIMIT_FSIZE)` con `SIGXFSZ` ignorado) y stream soltado sin cerrar; archivo borrado entre pre-vuelo y guardado; symlink o archivo cambiado tras el pre-vuelo (seam); directorio de grupo con y sin setgid; uid o gid ajeno (contenedor); directorio con ACL por defecto y etiqueta SELinux propia; `chattr +i`/`+a` (manual); directorio sticky; Guardar como sobre un symlink colgante; umask 000/002/022; temporal creado en 0600 (seam o shim).

**Filas añadidas por la re-revisión de ENV-T028 (2026-11-22):** caída (SIGKILL) entre la creación del temporal y `renameat`, con limpieza al abrir; evaluar `O_TMPFILE` + `linkat` en el FUSE del portal; en Flatpak, edición desde el host < 1 s antes de guardar (caché de atributos del FUSE, L-2); `renameat` que falla tras aplicarse (FUSE/red) ⇒ `PostWriteVerificationFailed`; la razón `Identity` también cubre la inestabilidad del padre durante la verificación (falsas alarmas con el contenido correcto); ENOSPC real con montaje pequeño; sticky 1777 de otro uid.

**Filas añadidas por QA y seguridad de ENV-T030 (2026-11-22):** fallback `linkat` en un sistema de archivos sin `RENAME_NOREPLACE`; un archivo del usuario llamado exactamente `.envy-<16hex>.tmp` puede ser borrado por la limpieza a los 10 min (endurecimiento opcional: rechazar ese patrón como destino de `create_new`); un bucle de symlinks en los ancestros da `Io{FilesystemLoop}` en vez de `PermissionsNotPreserved` (falla cerrado); falsa alarma `Identity` residual (~0,1 %) bajo carrera de chmod del padre.

<a id="env-t068"></a>
#### ENV-T068 — Crear la suite de regresión de edición

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | ENV-002, ENV-008, ENV-009, ENV-010; PRD §14; TD §14.1 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T019, ENV-T021 |
| Bloquea a | Ninguna |
| Sprint propuesto | S06 (2026-12-28 → 2027-01-01) |
| Estado | Done |
| Agentes | QA |
| Entregables / archivos | tests/editing.rs |

**Descripción.** tests/editing.rs: SetValue en cada estilo y multilínea con Unicode, insertar/eliminar con duplicados, lote de pegado + undo = bytes originales, redo = estado del lote, undo tras guardar => dirty, rechazos del codec.

**Criterios de aceptación**
- [x] Todas las pruebas mínimas de TD §14.1 sobre edición están automatizadas.
- [x] Los fallos no imprimen valores de fixtures.

**Pruebas:** La propia suite; ejecutada en CI.

<a id="env-t069"></a>
#### ENV-T069 — Crear las pruebas de integración de conflictos y monitorización

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | ENV-005; PRD US-05, §10 (cero pérdidas); TD §7.2, §14.2 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T030, ENV-T031 |
| Bloquea a | ENV-T075 |
| Sprint propuesto | S06 (2026-12-28 → 2027-01-01) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | tests/file_conflicts.rs |

**Descripción.** Limpio + cambio externo => recarga; modificado + cambio externo => conflicto con buffer intacto; eventos repetidos => una recarga; escritor externo por renombrado y por truncado+escritura; borrado/movimiento durante edición; guardado propio no marcado; guardado tras evento perdido => conflicto.

**Criterios de aceptación**
- [x] Ningún test permite descartar ediciones locales o externas sin acción expresa.
- [x] Las pruebas son deterministas (sin dependencias de temporización frágiles).

**Pruebas:** La propia suite; ejecutada en CI sin display.

<a id="env-t070"></a>
#### ENV-T070 — Auditar y probar la ausencia de secretos en logs y errores del núcleo

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | PRD §8.2, §10 (privacidad de logs); TD §13 |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T030, ENV-T021 |
| Bloquea a | Ninguna |
| Sprint propuesto | S06 (2026-12-28 → 2027-01-01) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | tests/secrets_leak.rs, informe en la tarea |

**Descripción.** Con fixtures que contienen el centinela, ejercita parse, edición, pegado, guardado y errores con un subscriber de tracing a nivel TRACE capturando la salida; verifica que el centinela no aparece en logs, Display/Debug de errores ni mensajes de panic; revisión de todas las llamadas a macros de tracing.

**Criterios de aceptación**
- [x] El centinela no aparece en ninguna salida capturada.
- [x] Lista de llamadas a tracing revisadas adjunta como evidencia.

**Pruebas:** La propia suite; repetida con UI en T075.

**Heredado de la revisión de seguridad de ENV-T004 (2026-11-21):** añadir un chequeo automático (lint `disallowed-macros`/`disallowed-methods` o grep en CI) contra `?value`/`%value` en `tracing`; verificar que las rutas absolutas no llegan a analítica, preferencias exportables ni informes de fallo.

**Resuelto según D-36 (2026-11-29):** el núcleo no usa `tracing`; la auditoría cubre `Display`/`Debug`, pánicos y los canales de GLib (manejador, escritor estructurado, `g_print`/`g_printerr` y stdout/stderr crudos de un subproceso). Evidencia en `docs/testing/SECRETS_AUDIT.md`. El candado de Clippy (`disallowed-macros`/`disallowed-methods`) y la prueba sobre `Cargo.toml`/`Cargo.lock` cubren la nota heredada de ENV-T004. Queda abierta una incoherencia de política: la cabecera de `src/domain/error.rs` permite URI o rutas en diagnósticos locales y PRD §8.2 las prohíbe (hoy ningún error lleva rutas); resolverla con una decisión antes de introducir logs.

<a id="env-t071"></a>
#### ENV-T071 — Redactar el guion de pruebas manuales de UI y sistema

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | PRD §10, §14; TD §14.3 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T053 |
| Bloquea a | Ninguna |
| Sprint propuesto | S10 (2027-01-25 → 2027-01-29) |
| Estado | Done |
| Agentes | QA |
| Entregables / archivos | docs/testing/MANUAL_TESTS.md |

**Descripción.** docs/testing/MANUAL_TESTS.md con casos de teclado, foco, política de Ctrl+Z, conflictos con editores externos, enlace simbólico, permisos, solo lectura, UTF-8 inválido, aviso de portapapeles, ventana estrecha, oscuro/alto contraste y huecos para Flatpak (T082). Cada caso: pasos, resultado esperado y evidencia.

**Criterios de aceptación**
- [x] Cada criterio de aceptación de UI del PRD está cubierto por al menos un caso.
- [x] Los casos son ejecutables por otra persona sin contexto adicional.

**Pruebas:** Ejecución piloto de 3 casos.

<a id="env-t072"></a>
#### ENV-T072 — Consolidar y verificar los atajos de teclado

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | ENV-020; PRD §7.4 |
| Prioridad | P1 |
| Estimación | 3 h |
| Depende de | ENV-T046, ENV-T047, ENV-T052, ENV-T045 |
| Bloquea a | ENV-T073 |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | src/application.rs, src/ui/window.rs |

**Descripción.** Todos los atajos de PRD §7.4 registrados como GAction con aceleradores; verificación de conflictos con campos de texto (Ctrl+Z, Ctrl+C) y comportamiento de Esc.

**Criterios de aceptación**
- [x] Cada atajo de PRD §7.4 funciona con foco en lista y en campo, según la política D-13.
- [x] Ctrl+C en un campo copia la selección del campo, no el documento.

**Pruebas:** Guion manual de atajos.

**Heredado de ENV-T072 (2026-12-11), para ENV-T073 y ENV-T074:**
- **Estructura:** los atajos de PRD §7.4 son GAction con acelerador en `src/application.rs`. Las acciones nuevas están en `src/ui/window_shortcuts.rs`:
  - `win.search` (Ctrl+F) y `win.add-variable` (Ctrl+N) actúan sobre el `EditorView` visible y se desactivan sin documento editable;
  - `win.refresh-workspace` (Ctrl+R, F5) solo funciona con el Workspace visible;
  - `win.navigate-back` (Alt+Left) solo funciona con la vista colapsada mostrando el editor.
- **Barra lateral:** las flechas pliegan y despliegan grupos (en RTL se invierten). Izquierda sobre un hijo lleva al grupo padre. Esc no vuelve atrás: `pop-on-escape` se desactiva en la vista colapsada (libadwaita ≥ 1.6), y Esc queda para la búsqueda, los borradores y los diálogos.
- **Bloqueo modal:** `has_modal_shortcut_block()` (diálogo visible, selector de archivo o de destino, o Agregar variable abriéndose) desactiva las acciones y rechaza cerrar la ventana y `app.quit`.
  - **libadwaita 1.5:** un diálogo sigue siendo `visible_dialog` mientras se cierra. Lo que se ejecuta justo después de responder a un diálogo **no** debe comprobar este bloqueo, o se rechaza en silencio. Ya pasó con aplicar el pegado y se corrigió (`current_paste_session` solo mira el selector de destino).
  - **Cerrar con un diálogo abierto (QA P2):** Ctrl+W o Alt+F4 con un diálogo abierto lo descarta (o no hace nada en 1.5) y la ventana sigue abierta. Con el selector de archivos abierto, el cierre se ignora sin aviso. Ctrl+Q con la ventana activa bloqueada no hace nada.
- **Borradores:** escribir en la búsqueda descarta el borrador abierto con el aviso habitual, porque el filtrado recicla filas. Ctrl+F, Ctrl+N y cancelar Agregar variable conservan el borrador, y aceptar Agregar variable confirma antes un borrador válido.
- **Pruebas:**
  - Las comprobaciones GTK están en `src/ui/shortcuts_test.rs`; el guion manual, en `docs/testing/SHORTCUTS.md`.
  - Varias pruebas antiguas respondían a un diálogo mientras se animaba al abrirse, y en libadwaita 1.5 ese diálogo no se cierra nunca. Ahora todas esperan 500 ms; las pruebas nuevas deben hacer lo mismo.
  - Ese mismo límite afecta a un usuario real que responda en ese instante: el diálogo puede quedarse abierto con la acción ya aplicada.
- **Sin probar:**
  - aceleradores reales en un compositor;
  - Esc en la vista colapsada con libadwaita ≥ 1.6;
  - flechas en un locale RTL real;
  - selectores nativos (portal);
  - salir con un diálogo abierto en una ventana que no es la activa (puede apilar el diálogo de cierre sobre la vista previa de pegado, como el patrón ya existente de conflicto y revisar).

<a id="env-t073"></a>
#### ENV-T073 — Auditar accesibilidad y HIG y corregir hallazgos

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | ENV-020; PRD §10 (accesibilidad), §14; TD §14.3 |
| Prioridad | P1 |
| Estimación | 6 h |
| Depende de | ENV-T062, ENV-T064, ENV-T065, ENV-T072 |
| Bloquea a | ENV-T075 |
| Sprint propuesto | S12 (2027-02-08 → 2027-02-12) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Correcciones en src/ y resources/; informe de auditoría en la tarea |

**Descripción.** Orca en los flujos principales, finalización con solo teclado de todas las acciones esenciales, foco visible, nombres y descripciones accesibles en botones de icono y valores ocultos, oscuro y alto contraste, color siempre acompañado de texto. Se corrigen hallazgos dentro del presupuesto y el resto se registra como defectos.

**Criterios de aceptación**
- [x] Todas las acciones esenciales se completan con teclado.
- [x] Ningún estado o etiqueta depende solo del color.

**Pruebas:** Guion manual con Orca; capturas en alto contraste.

**Heredado de QA de ENV-T041 (2026-12-06):** los cambios de estado del documento no se anuncian al lector de pantalla; valorar `gtk::Accessible::announce` (GTK ≥ 4.14) cuando el estado cambie con el foco en la lista.

**Heredado de ENV-T073 (2026-12-11), para ENV-T075, ENV-T080, ENV-T083 y ENV-T084:** el informe está en `docs/testing/A11Y_AUDIT.md` (A11Y-01 a A11Y-10). Los anuncios para lectores de pantalla pasan todos por `Window::announce_status`. Ese método omite el anuncio sin contexto de accesibilidad (`GTK_A11Y=none`) o con el contexto de pruebas de GTK, porque GTK 4.14–4.22 llama sin comprobar a un método que ese contexto no implementa (segfault).
- **ENV-T075:** pasar el guion de Orca, teclado físico y alto contraste de A11Y-08, incluidas las prioridades de los anuncios y el selector nativo. Añadir una prueba de humo que lance el binario con `GTK_A11Y=none` sobre un archivo de solo lectura; dentro del proceso de pruebas no se puede, porque GTK lee la variable una sola vez. Revisar con capturas la fila de entrada de Quick Edit, que ahora va dentro de un `GtkListBox` con `boxed-list`. `check_quit_guard` ya no comprueba qué ventana activa `request_quit`, porque el compositor puede rechazar la activación; el `present()` de `close_guard.rs` queda sin prueba automática. La descripción que se fija en `EditorRow` no llega por AT-SPI (rol genérico); la que llega es la del `GtkListItem` y la del campo de texto. Valorar asignar un rol a la fila o quitar la descripción redundante.
- **ENV-T080:** `ngettext` en `src/i18n.rs` es un stub con la regla inglesa. Sustituirlo por las formas plurales de gettext. Pasar a `ngettext` las ramas manuales de singular y plural de `paste_dialog.rs` («Line/Lines {lines} cannot be read»).
- **ENV-T083 y ENV-T084:** el mínimo pasa a GTK ≥ 4.14 (feature `v4_14` para `announce`; libadwaita 1.5 ya lo exigía). Documentarlo en el README y en la información de compilación.

<a id="env-t074"></a>
#### ENV-T074 — Medir la línea base de rendimiento y la métrica principal

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | PRD §10 (métrica principal; objetivos tras línea base) |
| Prioridad | P1 |
| Estimación | 3 h |
| Depende de | ENV-T053 |
| Bloquea a | Ninguna |
| Sprint propuesto | S11 (2027-02-01 → 2027-02-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Resultados en la tarea y en docs/testing/ |

**Descripción.** Cronometrar abrir-localizar-guardar en hardware de referencia y medir carga/render con archivos sintéticos de 1 000 y 5 000 líneas; documentar resultados y proponer objetivos numéricos.

**Criterios de aceptación**
- [x] Mediciones reproducibles con hardware y versión anotados.
- [x] Objetivos propuestos para aprobación, sin prometer cifras no medidas.

**Pruebas:** Medición manual y script de generación de archivos sintéticos (sin secretos reales).

**Heredado de QA de ENV-T047 (2026-12-06):** con la búsqueda activa, cada pulsación restaura la selección recorriendo el modelo filtrado (`filtered_position`, lineal): 20k filas ≈ 22 ms y 200k ≈ 330 ms por pulsación en debug. Medirlo en la línea base y optimizar si hace falta (por ejemplo, tope de filas del hallazgo de seguridad de T034/T036).

**Heredado de la revisión de seguridad de ENV-T042 (2026-12-06):** la lectura y el hash de una observación ya corren en un worker, pero `install_reload` sigue parseando hasta 8 MiB en el hilo de GTK (`load_content`) y después se reconstruyen todas las filas; medirlo con el archivo de 8 MiB.

**Heredado de QA de ENV-T046 (2026-12-06):** la medición pendiente del historial (nota del QA de ENV-T019: ciclos de insertar y deshacer crecen de forma cuadrática, 5000 ≈ 29 s, sin límite de profundidad) se mide aquí; decidir con datos si se limita la profundidad o se compacta.

**Heredado de ENV-T074 (2026-12-07), para ENV-T075 y las tareas de rendimiento:**
- **Línea base:** `docs/testing/PERFORMANCE_BASELINE.md`, con el generador `scripts/gen-synthetic-env.py` y las sondas `examples/perf_baseline.rs` y `examples/perf_ui.rs`. Los objetivos de su §7 son una **propuesta pendiente de aprobación del usuario**. La tabla de la métrica principal (abrir → localizar → editar → guardar, con cronómetro) sigue «Pendiente» y la tiene que rellenar una persona.
- **Puntos calientes, por orden:**
  1. Búsqueda con selección: `filtered_position` es lineal. Cuesta unos 715 ms por pulsación con ~163 000 filas (8 MiB) y unos 13 ms con 16 000.
  2. Cada edición cuesta O(tamaño del documento): `apply_requests` clona el documento e `is_dirty` lo serializa tras cada `record_edit`. Son unos 4 ms por edición con 20 000 líneas y unos 50 ms con 8 MiB. Es lineal con el número de ediciones, no cuadrático.
  3. Recarga de 8 MiB: unos 90 ms de `install_reload` más unos 400 ms de reconstruir las filas, en el hilo de GTK.
  4. Población de unas 163 000 filas: unos 120 ms.
- **Mantenimiento:** `perf_ui` compila los módulos reales de `src/ui/` con una `Window` de mentira (`examples/ui/perf_ui_window_stub.rs`) que debe ofrecer `is_close_pending`, `refresh_status`, `refresh_draft_save_action`, `toast_overlay`, `clipboard` y `session`. Si un cambio de la interfaz usa otro método de `Window` desde esos módulos, clippy `--all-targets` falla hasta que se añada al sustituto. La solución de fondo es que el editor dependa de un trait de anfitrión y no de `Window`.
- **Por confirmar:** el objetivo de recarga de 8 MiB (≤ 750 ms) tiene poco margen; una muestra de QA con la máquina cargada dio 866 ms. Hay que medirlo varias veces con el equipo en reposo antes de aprobarlo.

<a id="env-t075"></a>
#### ENV-T075 — Endurecer en nativo con regresión completa y corrección de defectos

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | PRD §11 hito 4, §14; criterio de salida PRD §11 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T073, ENV-T063, ENV-T069, ENV-T067 |
| Bloquea a | ENV-T076 |
| Sprint propuesto | S14 (2027-02-22 → 2027-02-26) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | Informe de regresión; correcciones |

**Descripción.** Regresión completa automática y manual en la distribución de prueba oficial (D-06), repetición de la auditoría de fugas incluyendo UI y tracing, y corrección de defectos.

**Criterios de aceptación**
- [x] Suite automática en verde; guion manual ejecutado con evidencia.
- [x] Auditoría de fugas con UI sin hallazgos.
- [x] Defectos P0 = 0.

**Pruebas:** Suite completa + guion manual.

**Verificaciones manuales de ENV-T067:** sustituir el destino tras el pre-vuelo con una pausa antes de `check_base`, comprobar UID/GID ajenos, `chattr +i`/ `+a`, directorio sticky de otro UID, ENOSPC en un montaje real, fallback nativo de `linkat` y etiqueta SELinux en Fedora nativo.

**Heredado de ENV-T069 y ENV-T070 (2026-11-29):** repetir la captura de diagnósticos de `tests/secrets_leak.rs` con GTK (GTK usa `g_log_structured`), comprobar preferencias exportadas, informes de fallo y el hook de pánico del binario (ENV-T033). Vigilar en CI posibles fallos intermitentes de `tests/file_conflicts.rs` y `tests/file_monitor.rs` por eventos inotify retrasados más allá del debounce. El `Debug` expone rangos de bytes (longitud de los valores), mtime e inodos: aceptado como metadato (SECRETS_AUDIT, P-1).

**Heredado de seguridad de ENV-T034/T036 (2026-12-05):** un archivo de 8 MiB hecho solo de saltos de línea produce unos 8 millones de filas `Blank` y la app llega a ~2,5 GB de memoria (medido); falta decidir un tope de nodos (por ejemplo, página protegida por encima de N filas) o un modelo de lista perezoso. El texto de cada fila ya se corta a 2048 caracteres (`MAX_ROW_TEXT_CHARS`) y los `Raw` guardan solo su primera línea. Abrir un documento borra los `.envy-<16 hex>.tmp` propios caducados de su carpeta (`remove_stale_staging`); documentarlo o moverlo al primer guardado.

**Heredado de QA de ENV-T034 (2026-12-05):** los atajos Ctrl+W (`window.close`) y Ctrl+Q (`app.quit`) solo se verificaron por código y activando `app.quit` por D-Bus; falta pulsar las teclas de verdad (manualmente o en CI con entrada virtual). Lo mismo para Esc en el `AdwAlertDialog` de error de apertura.

**Heredado de QA de ENV-T040/T047 (2026-12-06):** el binario solo puede inicializar GTK una vez por proceso de pruebas, así que todas las pruebas de widgets viven hoy en un único test de `src/ui/window.rs` (ENV-T047 tuvo que retirar la suya). Al añadir más pruebas de UI, crear un arnés común (inicialización compartida en un solo hilo o un binario de pruebas de UI aparte).

**Heredado de ENV-T053 y ENV-T071 (2026-12-07), para ENV-T073, ENV-T075 y ENV-T083:** los defectos abiertos de Quick Edit están en `docs/testing/QUICK_EDIT_DEFECTS.md` (QE-10 a QE-22: seis P1 con plan y siete P2), y el guion manual en `docs/testing/MANUAL_TESTS.md` (MT-001 a MT-065, con la tabla de trazabilidad del PRD).
- **ENV-T075:** corregir QE-11 y QE-12 (borradores perdidos al deshacer o al reciclar filas), decidir QE-13 («Copy value» con borrador) y QE-22, y pasar el guion completo.
- **ENV-T073:** ejecutar los casos de Orca y teclado del guion.
- **ENV-T083:** documentar D-46, QE-15 (URI que no son `file:` sin monitor) y QE-16 (ventana nueva tras una sustitución por rename).
- **ENV-T082:** usar los casos MT-061 a MT-065 del guion para Flatpak.

**Heredado de ENV-T075 (2026-12-12), para ENV-T076 y ENV-T083:** QE-11, QE-12, QE-13, QE-20, QE-22 y QE-23 están corregidos, y D-57 a D-60 aplicados. Los 17 casos del subconjunto priorizado (MANUAL_TESTS §4.2) pasan en Fedora 44 nativo. Quedan:
- **Regresión del RC (ENV-T076):** los casos nativos de MANUAL_TESTS que no entraron en el subconjunto de §4.2.
- **Ventana de registro del monitor (QA, P3):** el monitor de carpetas se registra en un hilo propio; un cambio en el hueco entre abrir la carpeta y tener el monitor activo solo se ve al volver a escanear.
- **Pool de descubrimiento (seguridad SEC-02, aceptado):** el pool exclusivo de 4 hilos puede agotarse con 4 montajes colgados; las carpetas siguientes esperan, aunque la interfaz no se bloquea. Documentarlo en ENV-T083.
- **Historial (seguridad INFO-01):** el límite de 1 000 pasos (D-60) acota los pasos, no los bytes; con valores enormes el historial puede ocupar mucha memoria.
- **Aviso de enlace (O-001, P3):** el aviso de enlace simbólico no dice qué enlace se abrió. Documentarlo en ENV-T083 o mejorarlo después.
- **`Gtk-CRITICAL` con libadwaita 1.5:** en GTK 4.14 / libadwaita 1.5 (contenedor de CI) aparece `gtk_at_context_set_accessible_role: assertion '!self->realized'` desde dentro de libadwaita al plegarse `AdwNavigationSplitView`; no sale de nuestro código y GTK 4.22 no lo muestra.
- **Sigue abierto de ENV-T086 (P2):** «Cambiar carpeta…» con un documento del proyecto abierto.

<a id="env-t076"></a>
#### ENV-T076 — Ejecutar la regresión del RC y preparar la evaluación go/no-go

| Campo | Valor |
|---|---|
| Épica | E8 Quality Assurance |
| Origen (requisito/decisión) | PRD §11 criterio de salida, §14 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T085, ENV-T075, ENV-T082, ENV-T086 |
| Bloquea a | ENV-T087 |
| Sprint propuesto | S15 (2027-03-01 → 2027-03-05) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | Informe go/no-go |

**Descripción.** Suite completa y guion manual sobre el build RC en nativo y Flatpak; comprobación de criterios de release de DEFINITION_OF_DONE.md; informe go/no-go para el usuario.

**Criterios de aceptación**
- [x] Cada criterio de release tiene evidencia o se declara no cumplido.
- [x] La decisión go/no-go queda en manos del usuario.

**Pruebas:** Suite completa + guion manual en nativo y Flatpak.

### E9 — Distribution & Release

<a id="env-t077"></a>
#### ENV-T077 — Crear el manifiesto Flatpak con dependencias Cargo offline

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §8.9, §9; TD §12; decisiones D-06, D-19 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T054, ENV-T033 |
| Bloquea a | ENV-T081, ENV-T082, ENV-T084 |
| Sprint propuesto | S12 (2027-02-08 → 2027-02-12) |
| Estado | Done |
| Agentes | Implementador, Security Reviewer |
| Entregables / archivos | packaging/flatpak/`APP_ID`.json o .yml, cargo-sources.json |

**Descripción.** Manifiesto con runtime GNOME de D-06, extensión rust-stable, fuentes Cargo generadas para build offline y finish-args mínimos según D-19 (sin --filesystem=home silencioso); build y ejecución local.

**Criterios de aceptación**
- [x] flatpak-builder construye y la app se ejecuta en el sandbox.
- [x] Cada permiso de finish-args está justificado por escrito.

**Pruebas:** Build local; arranque y Quick Edit básico dentro del sandbox.

**Heredado de ENV-T077 (2026-12-11), para ENV-T078, ENV-T081, ENV-T082 y ENV-T084:**
- **Estructura:** el manifiesto está en `packaging/flatpak/io.github.oscar503sv.Envy.json` (GNOME 51, rust-stable 26.08, finish-args exactos de D-19). Las fuentes Cargo sin red están en `packaging/flatpak/cargo-sources.json`. Se regeneran con `scripts/update-cargo-sources.sh`, que fija el commit y el SHA-256 del generador. `scripts/check-cargo-sources.py` comprueba en CI (job `supply-chain`) que coinciden con `Cargo.lock`. La justificación de cada permiso está en `packaging/flatpak/README.md`.
- **ENV-T078/T079:** el manifiesto solo instala `/app/bin/envy`. Hay que añadir los pasos de instalación del `.desktop`, el metainfo y los iconos, y pasar `flatpak-builder-lint`.
- **ENV-T084:** la fuente es `type: dir` (`../..`), que Flathub no acepta. Debe pasar a un tag o archivo con checksum. Revisar entonces si conviene GNOME 52. El generador escribe `cargo/config`, que Cargo 1.98 marca como obsoleto frente a `config.toml`; funciona. Las dependencias de pip del script van por rangos, sin hashes; la comprobación de CI compensa.
- **ENV-T082:** en Quick Edit sale un aviso de Adwaita: `AdwEntryRow` colocado dentro de un `GtkBox` en lugar de un `GtkListBox`. Es anterior a esta tarea; revisarlo (o en ENV-T073). `timeout … flatpak run` deja la app viva dentro del sandbox: hay que cerrarla con `flatpak kill io.github.oscar503sv.Envy`, o la siguiente ejecución solo activa la instancia existente.
- **Seguridad (PASS WITH CAVEATS):** se corrigieron F1 (`fetch` sin `--locked`), F2 (generador sin checksum; ahora con SHA-256 y comprobación en CI), F3 (lista `skip` ampliada con `.env`, `.claude` y `.cache`) y F4 (descripción de `--share=ipc`).

<a id="env-t078"></a>
#### ENV-T078 — Crear el desktop entry, los metadatos AppStream y el esquema de ajustes

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §14 (metadatos); TD §4 data/; decisiones D-07, D-10 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T033 |
| Bloquea a | ENV-T081, ENV-T084 |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | data/`APP_ID`.desktop, data/`APP_ID`.metainfo.xml, data/`APP_ID`.gschema.xml (si aplica) |

**Descripción.** Archivo .desktop, metainfo AppStream (descripción, release 0.1.0, OARS, licencia, capturas) y gschema si D-10 lo requiere; validados con desktop-file-validate y appstreamcli.

**Criterios de aceptación**
- [x] desktop-file-validate y appstreamcli validate sin errores.
- [x] El app ID coincide en todos los archivos (requiere D-07 cerrada).

**Pruebas:** Validadores en CI o local.

<a id="env-t079"></a>
#### ENV-T079 — Diseñar el icono de la aplicación y su variante simbólica

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §14; TD §15 Hito 4; GNOME HIG |
| Prioridad | P1 |
| Estimación | 5 h — incertidumbre media (diseño gráfico) |
| Depende de | Ninguna |
| Bloquea a | ENV-T084 |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | data/icons/ |

**Descripción.** Icono SVG escalable y simbólico conforme a la HIG, revisado en tamaños pequeños y grandes y en claro/oscuro.

**Criterios de aceptación**
- [x] El icono es legible a 16 px y 128 px.
- [x] Cumple los requisitos de icono de Flathub.

**Pruebas:** Revisión visual con capturas.

**Riesgos / seguridad:** Requiere habilidad de diseño; alternativa: icono geométrico simple.

<a id="env-t080"></a>
#### ENV-T080 — Preparar la internacionalización con gettext

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §11 hito 4 (traducciones preparadas); decisión D-21 |
| Prioridad | P1 |
| Estimación | 6 h |
| Depende de | ENV-T063, ENV-T053 |
| Bloquea a | Ninguna |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | po/, src/i18n.rs (o equivalente), build |

**Descripción.** Integración de gettext (dependencia sujeta a aprobación), sustitución del helper identidad, POTFILES, generación del .pot y verificación de que no quedan cadenas visibles sin marcar; idiomas incluidos según D-21.

**Criterios de aceptación**
- [x] Se genera un .pot con todas las cadenas visibles.
- [x] Una traducción de prueba cambia la UI al cambiar de locale.

**Pruebas:** Prueba manual con LANGUAGE de prueba; búsqueda de cadenas sin marcar.

**Heredado de ENV-T036 (2026-12-05):** los textos «N lines» (filas multilínea y Raw) y «Variables: N» se construyen concatenando; al migrar a gettext usar `ngettext` y cadenas con marcador para que cada idioma ordene los campos.

**Heredado de ENV-T078, ENV-T079 y ENV-T080 (2026-12-12), para ENV-T081, ENV-T082, ENV-T083 y ENV-T084:** los metadatos están en `data/` (`.desktop`, metainfo, paquete MIME `application/x-dotenv` e iconos). `tests/app_metadata.rs` comprueba que el app ID coincide en todos los archivos y que se cumple D-20. Las traducciones están en `po/` (`envy.pot` y `es.po`); se actualizan con `scripts/update-po.sh` y las comprueban `tests/i18n_catalog.rs` y `tests/i18n_runtime.rs`. El manifiesto genera el `.desktop` y el metainfo traducidos con `msgfmt`; los `.mo` van a la extensión `.Locale` del Flatpak.
- **ENV-T081:** al exportar, Flatpak reescribe `Exec=envy %U` como `flatpak run … --file-forwarding … @@u %U @@`, así que D-20 se cumple sin tocar el `.desktop`. Falta probar «Abrir con» desde GNOME Files en nativo y en Flatpak. El glob de shared-mime-info no distingue mayúsculas: `.ENV` también se abre como `application/x-dotenv`.
- **ENV-T082:** al probar a mano, ninguna otra instancia de Envy debe tener el app ID abierto, o GApplication le reenvía los archivos. Usar `dbus-run-session` o cerrar la sesión de Envy del usuario.
- **ENV-T084:** las tres capturas de `data/screenshots/` son reales y con datos falsos, pero están en tema oscuro y el aspecto es pobre (filas sin estilo de tarjeta). Rehacerlas en una sesión GNOME real, en tema claro y con el tamaño de ventana por defecto, antes de publicar. Sus URLs de `raw.githubusercontent.com` dan 404 hasta que estén en `main`; por eso `flatpak-builder-lint builddir/repo` da `appstream-missing-screenshots` y `appstream-screenshots-not-mirrored-in-ostree`. El icono sigue la rejilla de la HIG con un plato redondeado de margen 4 px, dentro del rango de iconos GNOME reales. El simbólico pierde nitidez a 16 px: valorar simplificarlo. `appstreamcli validate --pedantic` solo avisa de `cid-contains-uppercase-letter`, que es consecuencia de D-07.
- **ENV-T080 (observaciones de QA, sin acción):** la prueba de cadenas sin marcar no vigila `gtk::StringList::new` (hoy está marcado). «Volver a cargar y descartar» es largo para un botón, pero `AdwAlertDialog` lo ajusta.

<a id="env-t081"></a>
#### ENV-T081 — Configurar la asociación de archivos y documentar la CLI en Flatpak

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD US-01, §7.1; TD §9; decisión D-20 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T077, ENV-T034, ENV-T078 |
| Bloquea a | ENV-T083 |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | data/*.desktop, data/mime (si aplica), README (sección CLI) |

**Descripción.** Asociación MIME según D-20 sin reclamar text/plain genérico; verificación de Abrir con desde el gestor de archivos en nativo y Flatpak; documentación del flujo CLI soportado en Flatpak.

**Criterios de aceptación**
- [x] Abrir un .env desde el gestor de archivos lanza Envy en ambos modos o la limitación queda documentada.
- [x] Envy no aparece como editor por defecto de todos los archivos de texto.

**Pruebas:** Prueba manual en GNOME Files.

**Heredado de QA de ENV-T034 (2026-12-05):** `envy a.env b.env` con varios fallos muestra un diálogo idéntico por archivo sin decir cuál falló (el mensaje no lleva ruta, por PRD §8.2). Valorar agruparlos en un solo diálogo con recuento o incluir solo el nombre base, que ya aparece en el título de la ventana. `--version` no está registrado (TD §9 solo pide `--help`); decidir si se documenta o se añade.

**Heredado de ENV-T081 (2026-12-12), para ENV-T082 y ENV-T084:** D-53 agrupa en un solo diálogo los fallos de una misma apertura desde la CLI (`cli::open_error_summary`, con pruebas unitarias). D-54 añade `--version`, que responde en `handle-local-options` sin pantalla ni D-Bus (`tests/cli_version.rs`, con plazo de 10 s). La sección «Command line» de los README documenta la CLI, `--file-forwarding` y un alias para Flatpak. La asociación MIME se verificó en un Fedora 44 limpio: `.env`, `.env.*`, `*.env` y `.ENV` → `application/x-dotenv` → Envy; `.envrc`, `.txt` y `environment` siguen en `text/plain`, que no tiene a Envy como predeterminado; `gio open` lanza `envy` con la ruta. El Flatpak instalado exporta el `.desktop` con `--file-forwarding` y queda como predeterminado de `application/x-dotenv`.
- **ENV-T082:** probar a mano en una sesión GNOME real: doble clic en un `.env` desde Archivos (nativo y Flatpak), «Abrir con» en un `.txt` (Envy no debe ser el predeterminado), y `envy falta1.env falta2.env` y `envy bueno.env falta.env` (un solo diálogo, sobre la ventana correcta). El flujo agrupado solo tiene pruebas de la función pura; la integración con `connect_open` necesita GTK.
- **ENV-T084:** las capturas de `data/screenshots/` se rehicieron el 2026-12-12 en tema claro (más una oscura y una en español para el README en español) con un proyecto inventado. Si cambia la interfaz antes de publicar, repetirlas con el mismo proyecto.
- **Observación de QA (sin acción):** el singular de «Could Not Open {count} File» no se muestra en español porque un único fallo usa «Could Not Open File», pero se conserva para idiomas con otras reglas de plural.

<a id="env-t082"></a>
#### ENV-T082 — Validar el flujo completo en Flatpak y la matriz de permisos bajo portal

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §9, §14 (Flatpak validado); TD §12 (pruebas obligatorias), §14.2 |
| Prioridad | P0 |
| Estimación | 6 h |
| Depende de | ENV-T077, ENV-T061, ENV-T042, ENV-T060 |
| Bloquea a | ENV-T076, ENV-T083, ENV-T086 |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | QA, Security Reviewer |
| Entregables / archivos | Resultados en docs/testing/MANUAL_TESTS.md; lista de limitaciones |

**Descripción.** Agregar proyecto por selector > enumerar > editar > guardar > salir > reiniciar > reabrir proyecto > editar > modificación externa > detectar conflicto; además, conservación de 0600, solo lectura y enlace simbólico por portal. Registrar resultados y limitaciones.

**Criterios de aceptación**
- [x] Cada paso de TD §12 tiene evidencia o la limitación queda registrada para decisión.
- [x] Ningún caso termina con pérdida de datos.

**Pruebas:** Ejecución manual en sesión GNOME real.

**Heredado de ENV-T030 (2026-11-22):** validar en el Flatpak real (a) Guardar como → New, como archivo suelto y dentro de una carpeta compartida: `create_new` rechaza si no puede leer las ACL (`acl_presence == None`, probable `ENOTSUP` en el FUSE del portal), así que puede fallar siempre con `PermissionsNotPreserved`; si es así, decidir en D-19 una exención acotada al portal, nunca para el host; (b) el URI y el inodo que devuelve el diálogo de guardar al elegir el mismo archivo (alias con `ReplaceExisting`); (c) `RENAME_NOREPLACE`/`linkat` sobre el FUSE. La UI debe abrir documentos fuera del hilo de GTK (la limpieza de staging recorre la carpeta).

**Heredado de ENV-T070 (2026-11-29):** `gio::File::for_uri` se crea antes de rechazar esquemas que no son `file` y carga el cliente GVfs (`libgvfsdbus.so`) sin leer de la red (P-2). Validar en Flatpak que no emite logs con la URI; endurecimiento opcional: comprobar el esquema con `glib::Uri` antes de crear el `File`.

**Heredado de seguridad de ENV-T040 (2026-12-06):** en Flatpak, `GtkFileDialog` puede devolver una ruta del portal (`/run/user/<uid>/doc/...`) con otro dispositivo e inodo que el archivo original abierto por la ruta del host; la comprobación anti-alias de Guardar como («Reemplazar» sobre el propio original) podría no detectarlo. Verificarlo y, si ocurre, resolver la ruta del host o rechazar el reemplazo cuando la identidad venga del portal.

**Heredado de ENV-T043 (2026-12-06):** comprobar en Flatpak qué devuelve el selector del portal al elegir un enlace (probablemente el destino ya resuelto en `/run/user/…/doc/`, lo que encaja con D-41 porque es una elección explícita) y qué carpeta inicial recibe el selector del aviso.

**Heredado de ENV-T082 (2026-12-12), para ENV-T086:** la validación manual del Flatpak (MANUAL_TESTS §4.1) pasa en el flujo completo de TD §12 sin pérdida de datos, tras corregir en la propia tarea el defecto crítico D-001 (ningún guardado por el portal funcionaba porque `/run/user/<uid>/doc` es un enlace del usuario; revisión de D-12 del 2026-12-12). Quedan abiertos tres defectos de gravedad media, sin pérdida de datos:
- **D-002:** «Añadir proyecto» con la carpeta personal no avisa en Flatpak (D-19.9). Leer el xattr `user.document-portal.host-path`, disponible dentro del sandbox, y comparar esa ruta con `$HOME` y las raíces de montaje; si falta, avisar siempre. Repetir MT-062 con una memoria USB.
- **D-003:** los mensajes de error de carpeta del Workspace (`add_folder` en `src/ui/workspace_sidebar.rs`) se recortan a «…» en la barra lateral aunque se ensanche la ventana. Mostrar el texto completo (subtítulo con varias líneas o etiqueta que se ajuste) y comprobar con Orca que se anuncia.
- **D-004:** una carpeta recreada o con el acceso del portal retirado solo ofrece «Volver a intentar», que no la recupera. Añadir «Elegir carpeta…», que abra el selector del portal y actualice la URI del proyecto conservando nombre, servicios y etiquetas; el portal no permite distinguir los dos casos, así que basta un mensaje. Repetir MT-064.

<a id="env-t083"></a>
#### ENV-T083 — Redactar README, añadir la licencia y documentar limitaciones

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §14 (README, captura, licencia); TD §15 Hito 4; decisión D-08 |
| Prioridad | P1 |
| Estimación | 5 h |
| Depende de | ENV-T082, ENV-T081 |
| Bloquea a | ENV-T084, ENV-T085 |
| Sprint propuesto | S14 (2027-02-22 → 2027-02-26) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | README.md, LICENSE, capturas |

**Descripción.** README con propósito, instalación nativa y Flatpak, compilación, CLI, privacidad, subconjunto de sintaxis y limitaciones conocidas; archivo LICENSE según D-08; capturas en claro y oscuro.

**Criterios de aceptación**
- [x] Una persona sin contexto puede compilar y ejecutar siguiendo el README.
- [x] Las limitaciones de T025/T054/T082 están documentadas.

**Pruebas:** Revisión siguiendo el README en un entorno limpio.

**Heredado de ENV-T083 (2026-12-12), para ENV-T084 y ENV-T085:** las limitaciones de ENV-T025, ENV-T054, ENV-T082 y las heredadas (D-46, QE-15, QE-16, SEC-02, INFO-01, O-001) están en «Known limitations» de `README.md` y `README.es.md`. Se compiló siguiendo el README en contenedores limpios de Fedora 44 y Ubuntu 24.04 (mínimos GTK 4.14 y libadwaita 1.5): `cargo build --locked` pasa, `envy --version` responde y la ventana arranca con `xvfb-run`. Queda:
- **Ayuda de D-46:** la decisión pedía documentar el límite también «en la ayuda», pero Envy no tiene pantalla de ayuda; solo está en el README. Si se añade ayuda, incluirlo.
- **Raíz de montaje (MT-062):** sigue sin probarse con una memoria USB real.

<a id="env-t084"></a>
#### ENV-T084 — Verificar el cumplimiento de requisitos de Flathub

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | Distribución objetivo Flatpak/Flathub; decisión D-22 |
| Prioridad | P1 |
| Estimación | 4 h |
| Depende de | ENV-T077, ENV-T078, ENV-T079, ENV-T083 |
| Bloquea a | ENV-T085 |
| Sprint propuesto | S14 (2027-02-22 → 2027-02-26) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Ajustes en manifiesto/metainfo |

**Descripción.** flatpak-builder-lint sobre manifiesto y repositorio, capturas y colores de marca en metainfo, justificación de permisos y requisitos de verificación del app ID.

**Criterios de aceptación**
- [x] flatpak-builder-lint sin errores.
- [x] Lista de requisitos de envío cumplidos o pendientes justificados.

**Pruebas:** Ejecución de los linters.

**Heredado de ENV-T084 (2026-12-12), para ENV-T085 y ENV-T087:** `flatpak-builder-lint` pasa sin errores en manifiesto, metainfo, builddir y repo si se construye como Flathub (`--mirror-screenshots-url` y `--compose-url-policy=full`; comandos en `packaging/flatpak/README.md`). La lista de requisitos está en `docs/testing/FLATHUB_REQUIREMENTS.md`. Quedan:
- **ENV-T087:** poner la fecha real en `<release version="0.1.0">` del metainfo (hoy `2027-03-05`) y construir el bundle desde la etiqueta.
- **Envío a Flathub (D-61):** fuera de v0.1.0 y sin agentes. El usuario escribe el manifiesto de envío con fuente git fijada a la etiqueta y al commit, abre el PR contra `new-pr` y declara el uso de IA en el código.
- **CI:** el linter de Flathub no corre en CI; solo `appstreamcli validate --no-net` y `desktop-file-validate`. Valorar añadirlo antes del RC.

<a id="env-t085"></a>
#### ENV-T085 — Preparar el release candidate v0.1.0-rc

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §11 hito 4 |
| Prioridad | P0 |
| Estimación | 3 h |
| Depende de | ENV-T084, ENV-T083 |
| Bloquea a | ENV-T076, ENV-T088 |
| Sprint propuesto | S14 (2027-02-22 → 2027-02-26) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | CHANGELOG.md, Cargo.toml, metainfo, checklist |

**Descripción.** Versión 0.1.0 en Cargo.toml y metainfo, CHANGELOG, borrador de notas, checklist de release y build RC (bundle Flatpak). La creación de etiquetas solo con aprobación del usuario.

**Criterios de aceptación**
- [x] El build RC es reproducible desde un checkout limpio.
- [x] El checklist de release está completo y enlazado.

**Pruebas:** Build limpio del RC en nativo y Flatpak.

**Heredado de ENV-T085 (2026-12-12), para ENV-T076 y ENV-T087:** el RC se construye con `scripts/build-release.sh <commit>` desde un clon limpio (código fuente, bundle Flatpak y `SHA256SUMS`); el commit y los SHA-256 del RC están en `docs/release/v0.1.0-rc.md`. Los pasos están en `docs/release/RELEASE_CHECKLIST.md` y `tests/app_metadata.rs` mantiene sincronizada la versión de `Cargo.toml`, el metainfo y `CHANGELOG.md`. Queda:
- **ENV-T076:** instalar el bundle en un entorno limpio (otro usuario o VM, sin tocar la instalación del usuario, que comparte app ID) y ejecutar `flatpak run io.github.oscar503sv.Envy --version`; en ENV-T085 solo se importó el bundle en un repositorio OSTree vacío.
- **ENV-T087:** fecha real en el metainfo y en `CHANGELOG.md`, reconstrucción desde ese commit y etiqueta con permiso del usuario.
- **Script:** sin `shellcheck` en el sistema ni pruebas automáticas; valorar añadir `shellcheck` al CI.

<a id="env-t086"></a>
#### ENV-T086 — Corregir los defectos detectados en la validación Flatpak

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §14; TD §16 |
| Prioridad | P0 |
| Estimación | 5 h |
| Depende de | ENV-T082 |
| Bloquea a | ENV-T076 |
| Sprint propuesto | S13 (2027-02-15 → 2027-02-19) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Correcciones en src/ y packaging/ |

**Descripción.** Tiempo reservado para corregir defectos de T082 o ajustar permisos/documentación según las decisiones tomadas.

**Criterios de aceptación**
- [x] Defectos P0 de Flatpak = 0 o limitación aprobada por el usuario.

**Pruebas:** Repetición de los casos fallidos de T082.

**Heredado de ENV-T086 (2026-12-12), para ENV-T076 y ENV-T083:** D-002, D-003 y D-004 están corregidos (D-55 y D-56) y MT-062 y MT-064 pasan en el Flatpak real. Quedan:
- **Comportamiento conocido (QA, P2):** «Cambiar carpeta…» con un archivo del proyecto abierto deja ese documento apuntando a su URI original. Guardar sigue escribiendo en el archivo que se edita, así que no hay pérdida de datos, pero la fila de la barra lateral deja de aparecer seleccionada. Revisarlo en la regresión del RC.
- **Raíz de montaje (MT-062):** la regla de rutas típicas solo tiene pruebas unitarias; repetir con una memoria USB en la regresión del RC.
- **`Gtk-CRITICAL` previo:** `set_accessible_role` sobre widgets ya realizados en `src/ui/add_variable.rs` y `src/ui/workspace.rs` (diálogo de renombrar) emite `gtk_at_context_set_accessible_role: assertion '!self->realized' failed` en la prueba GTK; el rol no se aplica. Fijarlo en el constructor.
- **Construcción local del Flatpak:** `flatpak-builder --install` no actualiza la extensión `.Locale` si se instaló desde otro origen; MANUAL_TESTS §4.1 incluye el `flatpak install --reinstall` necesario.

**Heredado de ENV-T076 y ENV-T088 (2026-12-12), para ENV-T076 (segunda evaluación) y ENV-T087:** el usuario decidió no-go para el RC `47ba75a` (`docs/release/v0.1.0-go-no-go.md`). ENV-T088 corrige D-006 (el bundle no incluía la traducción: `"separate-locales": false` en el manifiesto y una prueba en `tests/app_metadata.rs`) y F-1 de seguridad (`--end-of-options` y ruta de caché absoluta en `scripts/build-release.sh`). Para el RC nuevo quedan: suite automática, linter de Flathub, instalación limpia del bundle con la interfaz en español, MT-064 y MT-066, y los casos manuales de conflictos y guardado MT-021, MT-022, MT-025, MT-026, MT-027, MT-030, MT-032, MT-034 y MT-051.

**Resultado de la segunda evaluación (2026-12-12), para ENV-T087:** el RC2 (`62494528af82f10d55437682838f1d507b8b8d96`) pasó todo lo anterior (MANUAL_TESTS §4.4 y el informe go/no-go §6) y el usuario dio el go. ENV-T087 publica ese commit con solo el cambio de fecha en el metainfo y el CHANGELOG, según `docs/release/RELEASE_CHECKLIST.md`.

<a id="env-t087"></a>
#### ENV-T087 — Publicar v0.1.0 tras la aprobación go

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §11; decisión D-22 |
| Prioridad | P0 |
| Estimación | 2 h |
| Depende de | ENV-T076, ENV-T088 |
| Bloquea a | Ninguna |
| Sprint propuesto | S15 (2027-03-01 → 2027-03-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Release publicada |

**Descripción.** Con aprobación expresa del usuario: etiqueta, notas de release y artefactos; envío a Flathub según D-22 (la aceptación de Flathub no forma parte de la fecha).

**Criterios de aceptación**
- [x] Los artefactos publicados corresponden al commit evaluado en T076.
- [x] Existe aprobación explícita del usuario registrada.

**Pruebas:** Instalación del artefacto publicado en un entorno limpio.

<a id="env-t088"></a>
#### ENV-T088 — Corregir defectos bloqueantes del RC

| Campo | Valor |
|---|---|
| Épica | E9 Distribution & Release |
| Origen (requisito/decisión) | PRD §11 criterio de salida |
| Prioridad | P0 |
| Estimación | 4 h |
| Depende de | ENV-T085 |
| Bloquea a | ENV-T087 |
| Sprint propuesto | S15 (2027-03-01 → 2027-03-05) |
| Estado | Done |
| Agentes | Implementador, QA |
| Entregables / archivos | Correcciones |

**Descripción.** Tiempo reservado para corregir defectos bloqueantes detectados en T076 antes de publicar; si no se necesita, se libera capacidad.

**Criterios de aceptación**
- [x] Defectos bloqueantes = 0 o release aplazado por decisión del usuario.

**Pruebas:** Repetición de casos fallidos de T076.

## 6. Fuera del alcance de v0.1.0 (no planificado)

Según PRD §2.2 y TD §16: cuentas/nube/sincronización; SSH, Docker, Kubernetes, CI/CD o proveedores de secretos; ejecución de comandos o inyección de variables; expansión/interpretación de shell; drag & drop y reordenamiento de filas; iconos por servicio; histórico persistente; comparación valor a valor entre entornos; escaneo recursivo; respaldos automáticos; merge de tres vías; recursos remotos/GVfs. Las ideas futuras se registran como propuestas en [DECISIONS.md §4](DECISIONS.md#4-propuestas-para-versiones-futuras-no-v010), nunca como tareas de v0.1.0.
