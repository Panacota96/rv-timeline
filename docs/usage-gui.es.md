> La versión de referencia es la inglesa ([usage-gui.md](usage-gui.md)); esta traducción la sigue.

# Uso de la aplicación de escritorio (Windows 10/11)

Inicie **RV Timeline** desde el menú Inicio (instalador) o haga doble clic en `rv-timeline-gui.exe` (zip portable).
Usa el mismo motor que `rv-timeline build`, no necesita otro software y también funciona en máquinas virtuales sin
controlador gráfico (renderizado por software). El idioma de la interfaz (English, Español, Français, arriba a la
derecha) cambia todas las etiquetas a la vez y es independiente del idioma de los informes.

![Ventana principal tras construir la cronología del caso de muestra: ejecuciones consideradas y señales](images/gui-main.png)

## Cómo usar (ayuda en la aplicación)

El botón **Cómo usar** (barra superior, a la derecha) abre un panel sobre la ventana: para qué sirve, los pasos en
orden, una tabla de cada campo y botón (su etiqueta tal como se ve, qué significa, si es obligatorio y, si es
opcional, su valor por defecto, qué escribir, qué lo hace no válido), qué escribe la ejecución y dónde, y la ruta de la
guía completa en la carpeta de instalación (`docs\quick-guide.es.md`, en el idioma de la interfaz). **Cerrar** o
Escape lo cierra. En el formulario, los campos obligatorios terminan en ` *`, y al pasar el ratón sobre un campo se ve
el mismo significado. Abrir y cerrar el panel queda registrado con sus demás elecciones (`ui_help_opened`, `ui_help_screen_selected`,
`ui_help_guide_opened`, `ui_help_closed`). El mismo texto, generado desde los mismos datos, está en
[quick-guide.es.md](quick-guide.es.md) ("Ayuda en la aplicación").

```mermaid
flowchart LR
    B["Cómo usar<br/>(barra superior)"] --> P["Panel de ayuda"]
    P --> S["para qué sirve · pasos"]
    P --> F["tabla de campos<br/>etiqueta · significado · obligatorio/defecto · qué escribir · no válido si"]
    P --> O["salidas<br/>logs + informes o runs/rv-timeline/RUN-ID"]
    P --> G["docs\quick-guide*.md<br/>en la carpeta de instalación"]
    D[("i18n/LANG.json<br/>sección help")] --> P
    D --> Q["tablas de la guía rápida<br/>(generadas, probadas)"]
    D --> T["texto al pasar el ratón y * en<br/>los campos obligatorios"]
```

Durante una ejecución, la ventana ignora los archivos y carpetas que se suelten en ella y muestra un aviso. Si el proceso de trabajo se detiene de forma inesperada, la aplicación marca la ejecución como fallida. Su carpeta está incompleta.

La ayuda se abre en la pantalla actual. Cambie entre creación y revisión en el panel. Las acciones de ayuda se registran en la auditoría de la próxima ejecución.

## Flujo de trabajo

```mermaid
flowchart TD
    A["1 · Carpeta del caso<br/>examinar, escribir, arrastrar y soltar, o desde RV Hub"] --> B["2 · Cronología<br/>zona de visualización, herramientas, ventana UTC,<br/>desfase de reloj, máximo de eventos, Timesketch"]
    B --> C["3 · Informes<br/>idioma, perito"]
    C --> T["4 · Confianza<br/>sello de tiempo, certificado de firma<br/>(formato de custodia fijado por el caso)"]
    T --> D["Construir la cronología"]
    D --> E{"En curso"}
    E -->|"ejecuciones hechas / total, transcurrido, restante"| E
    E -->|Cancelar| F["informes parciales + run_cancelled en el log"]
    E -->|terminado| G["Resultados: ejecuciones consideradas, señales<br/>Abrir informe · Abrir carpeta de logs"]
    L["Abrir la última cronología de este caso"] --> G
    G --> V["Abrir la vista de cronología<br/>hashes comprobados → visor"]
    V --> R[("review.jsonl<br/>vista / rechazada, filtros, zona,<br/>señal seleccionada, evento consultado")]
```

## La ventana

| Zona | Qué hace |
| --- | --- |
| **1. Carpeta del caso** | *Examinar…*, escriba o pegue una ruta, o arrastre la carpeta a la ventana (o al icono del `.exe`). El caso se abre y se verifica en el acto: la línea de debajo muestra el ID del caso, el número de elementos registrados y la carpeta de salida (`<case>\runs\rv-timeline\<RUN-ID>`, no editable). **Abrir la última cronología de este caso** abre la construcción terminada más reciente sin volver a construir. |
| **2. Cronología** | *Zona de visualización* (UTC, America/Bogota, Europe/Paris, o un desfase fijo escrito como `-05:00`); *Herramientas leídas* (una casilla por herramienta; al menos una queda marcada; todas marcadas = cada herramienta admitida); *Desde / Hasta (UTC)* (`YYYY-MM-DD [HH:MM:SS]`; también vale una hora RFC 3339 con desfase; una fecha sola cubre el día entero); *Desfase de reloj tolerado (s)* (de 0 a 604 800); *Máximo de eventos*; *Escribir timeline.jsonl (importación en Timesketch)*. |
| **3. Informes** | Idioma de los informes (English, Español, Français o los tres) y nombre del perito (por defecto su usuario de Windows). Hash de los archivos propios de la construcción: SHA-256. |
| **4. Confianza** | *Formato de custodia* lo fija la carpeta del caso (se muestra, no se puede editar); *Sello de tiempo confiable* (activado por defecto; dirección de la TSA editable); *Certificado de firma* (`.p12`/`.pfx`) y su contraseña (solo en memoria, nunca registrada) para que se firme cada PDF. |
| **Construir la cronología / Cancelar** | Se habilita en cuanto se elige una carpeta del caso y todos los ajustes son válidos. Durante una construcción los ajustes quedan bloqueados y el botón pasa a ser *Cancelar*. Cerrar la ventana durante una ejecución también la cancela: la ventana sigue abierta hasta completar los informes parciales y el registro de auditoría (una solicitud de sello de tiempo pendiente puede tardar hasta 15 segundos, y un archivo en un almacenamiento que no responde, más). Si la propia ejecución falla o no se puede completar el registro del caso, se muestra el error y hay que cerrar la ventana otra vez. |
| **Progreso** | Barra por ejecuciones examinadas (`7 / 8 runs`), tiempo transcurrido y tiempo restante estimado. |
| **Resultados** | Conteos (elementos, señales alto / medio / bajo / info), **Abrir informe** (página de estadísticas en el idioma de los informes), **Abrir carpeta de logs**, la tabla **Ejecuciones consideradas** (herramienta, versión, ejecución, estado *Verified* / *Excluded* / *not read*, eventos, motivo) y las **Señales**, cada una con lo que muestra y lo que no demuestra. **Abrir la vista de cronología** abre el visor. |

Los mensajes de validación aparecen junto al campo y bloquean la construcción hasta que se corrigen (por ejemplo "The
start of the window is after its end.", "Clock skew: a whole number of seconds, at most 604800 (7 days).", "At least
one tool must be read."). No se registran: todavía no existe ninguna construcción y, por tanto, ningún log.

## El visor de la cronología

![Visor de la cronología: el caso de muestra, EVENT_IN_FUTURE seleccionada, sus tres eventos EXIF resaltados, los detalles del evento debajo](images/gui-timeline.png)

El visor muestra una construcción terminada **solo** a partir de sus salidas auditadas, y solo cuando siguen
coincidiendo con el log de auditoría:

```mermaid
sequenceDiagram
    participant U as Perito
    participant G as GUI
    participant A as audit.jsonl (cadena verificada, run_finished presente)
    participant F as reports/statistics.json, timeline.jsonl
    participant R as review.jsonl
    U->>G: Abrir la vista de cronología
    G->>A: verificar la cadena; hashes de statistics_report_written y timeline_written
    G->>F: hash de statistics.json; una lectura secuencial de timeline.jsonl (hash + índice de líneas)
    alt hashes iguales
        G-->>U: visor (ejecuciones, señales, eventos)
        G->>R: ui_timeline_viewed {archivos + hashes}
    else un hash difiere o falta un archivo
        G-->>U: "La cronología no se mostró:" + motivo
        G->>R: ui_timeline_refused {reason}
    end
    U->>G: desplazarse
    G->>F: buscar + leer solo las filas visibles, ¿hash de la línea = hash indexado?
```

| Parte | Muestra |
| --- | --- |
| Cabecera | ID de la construcción, `mostrados / total de eventos`, *Horas primero en* **UTC** o en la zona de visualización de la construcción (conmutador) |
| Filtros | Herramienta, Elemento de evidencia, Tipo, Severidad (eventos citados por una señal de al menos esa severidad), Desde / Hasta (UTC); **Aplicar**, **Quitar filtros** |
| Señales (izquierda) | Cada señal con su severidad; al seleccionar una se ve lo que muestra y lo que no demuestra, se resaltan sus eventos y la lista se desplaza al primero. "Una señal no es un veredicto." |
| Lista de eventos | Una fila por evento: hora UTC y hora en la zona de visualización (eventos de zona desconocida: "zona desconocida, tal como está escrita", nunca convertidos), etiqueta del tipo, ID de evidencia, ruta y subelemento, la redacción original entre comillas, la herramienta, la ejecución y la cita (archivo de salida y puntero JSON o línea del log) |
| Detalles del evento (abajo) | UTC, hora en la zona de visualización, valor original, tipo (etiqueta y clave), elemento (ID de evidencia, ruta, SHA-256), ejecución de la herramienta (herramienta, versión, ID de ejecución, carpeta de la ejecución), cita (archivo, su SHA-256, puntero), detalles |

La lista está **virtualizada**: el visor indexa `timeline.jsonl` una vez (unas decenas de bytes por evento:
desplazamiento, longitud, hash de la línea, hora, herramienta, elemento, tipo, indicador de zona, severidad de señal
más alta) y solo lee las filas en pantalla, volviendo a comprobar el hash de cada fila contra el índice. Las
cronologías de millones de eventos se abren sin cargarlas en memoria. Una construcción hecha con `--no-timesketch` no
tiene `timeline.jsonl`: el visor lo indica y solo muestra las ejecuciones y las señales.

Si el log de revisión no se puede escribir (por ejemplo, una carpeta del caso de solo lectura), la línea de estado lo
indica y la entrada se anota en el preámbulo de auditoría de la siguiente construcción. `rv-timeline verify-log
<RUN>\logs` y `verify-case` comprueban el log de revisión e imprimen su número de entradas
([usage.es.md](usage.es.md#8-verificar-una-construcción)).

## Carpeta del caso y RV Hub

La GUI solo trabaja dentro de una carpeta de caso existente ([case-folder.md](case-folder.md), en inglés): registre
primero la evidencia con RV HashInv y ejecute las herramientas de análisis. RV Hub abre la aplicación con la carpeta
del caso ya completada: `rv-timeline-gui.exe --case-dir <CASE>` (o `--case-dir=<CASE>`). El log de auditoría empieza
entonces con `ui_case_dir_from_launcher`; un `--case-dir` sin carpeta se ignora, se indica en la ventana y se registra
como `ui_launch_argument_ignored`.

## Lo que registra la GUI

Sus elecciones forman parte del registro de la evidencia. Antes de que empiece la construcción, la GUI las escribe en
el log de auditoría de la construcción (preámbulo de auditoría, cada una con la hora en que se hizo); lo que se consulta
después de la construcción va al log de revisión de la construcción.

| Acción | Registrada como |
| --- | --- |
| Carpeta del caso (elegida o desde RV Hub) | `ui_case_dir_changed`, `ui_case_dir_from_launcher`, `ui_launch_argument_ignored` |
| Ajustes de la cronología | `ui_display_zone_changed`, `ui_tools_filter_changed`, `ui_window_changed`, `ui_clock_skew_changed`, `ui_max_events_changed`, `ui_timesketch_changed` |
| Idioma de los informes y de la interfaz | `ui_language_changed`, `ui_interface_language_changed` |
| Ajustes de confianza | `ui_timestamp_changed`, `ui_signing_certificate_changed` (solo la ruta, nunca la contraseña) |
| Pulsar *Construir la cronología* | `ui_start_clicked` (ajustes finales) |
| Pulsar *Cancelar* | `run_cancelled` |
| Cerrar la ventana durante una ejecución | `run_cancelled` si aún se procesaban archivos, y después `run_finished` |
| Abrir la vista de cronología | `ui_timeline_viewed` o `ui_timeline_refused` en `review.jsonl` |
| Filtros, conmutador de zona, señal, evento | `ui_timeline_filter_changed`, `ui_timeline_zone_toggled`, `ui_signal_selected`, `ui_event_viewed` (con la cita del evento) en `review.jsonl` |

## Mismos resultados que la línea de comandos

Una construcción en la GUI del mismo caso con los mismos ajustes da el mismo `timeline.jsonl` (mismo SHA-256) y las
mismas señales que `rv-timeline build`; `environment.json` registra `"frontend": "gui"` y los ajustes usados. Las
capturas de esta página vienen de `cargo run -p rv-timeline-gui --example gui_screenshot -- docs/images` sobre una
copia del caso de muestra.
