> La versión de referencia es la inglesa ([quick-guide.md](quick-guide.md)); esta traducción la sigue.

# Guía rápida

RV Timeline construye una cronología de una carpeta de caso Rakvor a partir de las ejecuciones de las otras
herramientas Rakvor (rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-mailauth, rv-certcheck, rv-avauth). Nunca abre
la evidencia: primero verifica cada ejecución de herramienta (cadena de auditoría intacta, ejecución terminada, cada
salida que lee conserva el hash del propio log de auditoría de la ejecución), lee los valores de hora de cada ejecución
verificada en UTC con la redacción original de la fuente y una cita (ejecución, archivo de salida, su SHA-256, lugar
dentro del archivo), los ordena y escribe `timeline.jsonl` para Timesketch, un informe por elemento de evidencia y un
informe de estadísticas, dentro de la carpeta del caso. Donde las fuentes no coinciden en el tiempo informa de
**señales, no veredictos**: cada una dice lo que muestra y lo que no demuestra. Una cronología sin señales no demuestra
que las horas sean ciertas, y una señal no muestra quién cambió qué; los relojes pueden estar mal. Una ejecución que no
pasa la verificación se excluye, nunca se lee en parte. Esta página cubre las cinco tareas habituales. La guía completa
es [usage.es.md](usage.es.md), y cada opción está en [usage-cli.md](usage-cli.md) (en inglés).

```mermaid
flowchart LR
    C[("Carpeta del caso<br/>ejecuciones de las otras herramientas")] --> B["1 · build"]
    C --> N["2 · build --tool / --from / --to"]
    B --> R[("runs/rv-timeline/RUN-ID<br/>logs + reports + timeline.jsonl")]
    N --> R
    R --> VL["3 · verify-log"]
    C --> VC["4 · verify-case"]
    R -. "construcción sin red" .-> TS["5 · timestamp"]
    TS --> VL
    R --> K[/"Importación en Timesketch"/]
```

## Dos formas de usarla

| Modo | Programa | Cuándo usarlo |
| --- | --- | --- |
| Aplicación de escritorio (GUI) | `rv-timeline-gui.exe` (menú Inicio: *RV Timeline*) | Windows 10/11. Elige la carpeta del caso y los ajustes, pulsa **Construir la cronología** y luego **Abrir la vista de cronología** para recorrer los eventos y las señales. |
| Línea de comandos (CLI) | `rv-timeline.exe` | Scripts, lotes y los comandos de verificación (`verify-log`, `verify-case`, `timestamp`). |

Las dos usan el mismo motor. Con el mismo caso y los mismos ajustes escriben el mismo `timeline.jsonl` (mismo SHA-256)
y las mismas señales.

## Aplicación de escritorio: qué hace cada botón

No se escribe nada en el disco hasta que pulsa **Construir la cronología**. Cada cambio que haga antes se guarda en
memoria y se escribe en el log de auditoría de la construcción como una entrada `ui_*` cuando la construcción empieza.
Lo que haga en la vista de cronología después de la construcción se escribe en el log de revisión de la construcción
(`review.jsonl`).

| Botón o casilla | Qué hace | Qué escribe |
| --- | --- | --- |
| **Examinar…** junto a **Carpeta del caso** (o arrastre la carpeta a la ventana) | Elige la carpeta del caso. Se abre y se verifica en el acto; la línea de debajo muestra el ID del caso, los elementos registrados y la carpeta de salida `<case>/runs/rv-timeline/<RUN-ID>`. | `ui_case_dir_changed` |
| **Abrir la última cronología de este caso** | Abre la construcción terminada más reciente de este caso sin volver a construir. | Nada hasta que se abre la vista |
| **Zona de visualización** | UTC (por defecto), America/Bogota, Europe/Paris, o un desfase fijo escrito como `-05:00`. Solo agrega una columna de hora local: los eventos siempre se ordenan por UTC. | `ui_display_zone_changed` |
| Casillas de las herramientas (**Herramientas leídas**) | Una casilla por herramienta (rv-hashinv … rv-avauth); al menos una queda marcada. | `ui_tools_filter_changed` |
| **Desde (UTC)** y **Hasta (UTC)** (campos de texto) | Solo los eventos de esa ventana (`YYYY-MM-DD [HH:MM:SS]`). | `ui_window_changed` |
| **Desfase de reloj tolerado (s)** y **Máximo de eventos** (campos de texto) | La tolerancia antes de que el orden de dos fuentes se convierta en señal (por defecto 300 s) y el límite de eventos (por defecto 5000000). | `ui_clock_skew_changed`, `ui_max_events_changed` |
| **Escribir timeline.jsonl (importación en Timesketch)** | Activada por defecto. Escribe el archivo de Timesketch (y permite que la vista de cronología liste los eventos). | `ui_timesketch_changed` |
| **Idioma de los informes** y **Perito** | English, Español, Français o los tres; el nombre del perito (por defecto, su usuario de Windows). | `ui_language_changed`; el perito va en cada entrada de auditoría y en cada informe |
| **Formato de custodia** | Se muestra, no se puede editar: se aplica la jurisdicción de la carpeta del caso. | Nada |
| **Sello de tiempo confiable** (casilla y dirección) | Activado por defecto. Pide a la autoridad RFC 3161 de esa dirección un sello de tiempo para el log de auditoría. | `ui_timestamp_changed` |
| **Examinar…** junto a **Certificado de firma (.p12/.pfx)** | Elige su certificado. Cada informe PDF se firma entonces con él. Escriba la **Contraseña del certificado** en el campo de debajo. La contraseña solo se guarda en memoria y nunca se registra. | `ui_signing_certificate_changed` (solo la ruta) |
| **Construir la cronología** | Inicia la construcción con los ajustes mostrados. | `ui_start_clicked` y luego toda la construcción (ver [Dónde van las salidas](#dónde-van-las-salidas)) |
| **Cancelar** | Se detiene tras la ejecución en curso y escribe informes parciales. | `run_cancelled` |
| **Abrir informe** | Abre el informe de estadísticas (`statistics.<LANG>.html`) de la construcción terminada. | Nada |
| **Abrir carpeta de logs** | Abre la carpeta de logs de la construcción. | Nada |
| **Abrir la vista de cronología** | Abre el visor, tras comprobar `statistics.json` y `timeline.jsonl` frente a los hashes del log de auditoría (solo se muestra si coinciden). | `ui_timeline_viewed` (o `ui_timeline_refused`) en `review.jsonl` |
| **Volver** | Sale de la vista de cronología. | Nada |
| **UTC** / la zona de visualización de la construcción (junto a *Horas primero en*) | Qué hora aparece primero en la lista de eventos. | `ui_timeline_zone_toggled` en `review.jsonl` |
| **Todos** y los valores de los filtros **Herramienta**, **Elemento de evidencia**, **Tipo** y **Severidad** | Muestra solo los eventos que coinciden; **Todos** quita ese filtro. | `ui_timeline_filter_changed` en `review.jsonl` |
| **Aplicar** y **Quitar filtros** | Aplica la ventana Desde / Hasta escrita en el visor, o quita todos los filtros. | `ui_timeline_filter_changed` en `review.jsonl` |
| Una señal (panel izquierdo) y un evento (lista) | Seleccionar una señal resalta sus eventos; seleccionar un evento muestra sus detalles y su cita debajo. | `ui_signal_selected`, `ui_event_viewed` en `review.jsonl` |
| **x** (detalles del evento) | Cierra los detalles del evento. | Nada |

El sello de tiempo solo es cualificado en el sentido de eIDAS si la dirección de la TSA es la de un prestador
cualificado de servicios de confianza (QTSP) inscrito en una lista de confianza de la UE; la dirección por defecto
(DigiCert) no lo es.

El selector **Idioma de la interfaz** (arriba a la derecha) se registra como `ui_interface_language_changed`. Cuando
RV Hub abre la aplicación sobre una carpeta del caso, el log empieza con `ui_case_dir_from_launcher`.

## Tarea 1: Construir la cronología de un caso

1. Compruebe la compilación una vez en este PC: `rv-timeline self-test` debe imprimir `PASS` para cada algoritmo
   (código de salida 0).
2. Asegúrese de que el caso está completo: rv-hashinv registró la evidencia y cada herramienta de análisis terminó su
   ejecución en la carpeta del caso (una ejecución que no terminó se excluye).
3. Construya la cronología. Quite `--no-timestamp` cuando el PC pueda llegar a la TSA: la construcción obtiene entonces
   también el sello de tiempo (`timestamp: ok …`).

   ```powershell
   rv-timeline build --case-dir case --display-zone America/Bogota --lang es --actor "Ana Ruiz" --no-timestamp
   ```

4. Lea el resumen. Sobre una copia del caso de muestra (`examples\sample\case`, escrito por seis herramientas Rakvor
   sobre evidencia sintética) en `case`, sin red (`--no-timestamp`), el comando anterior imprime:

   ```text
   DONE (to review: excluded runs or medium/high signals)  run 20261127T100700Z-db4b06
     case:     RV-SAMPLE-001
     runs:     verified 7, excluded 0, skipped 0
     events:   154 (zone unknown: 5)  items: 21  elapsed: 1.5 s
     signals:  high 1, medium 5, low 1, info 1
     timeline: case\runs\rv-timeline\20261127T100700Z-db4b06\reports\timeline.jsonl
     timestamp: off
     report:   case\runs\rv-timeline\20261127T100700Z-db4b06\reports\statistics.es.html
     logs:     case\runs\rv-timeline\20261127T100700Z-db4b06\logs
   ```

5. Abra el archivo de `report:`: las ejecuciones consideradas (con el motivo de cualquier ejecución excluida), las
   señales y luego los eventos de cada elemento. Importe `timeline.jsonl` en Timesketch, o ábralo en la aplicación de
   escritorio (**Abrir la vista de cronología**).

**Qué escribe:** solo dentro de la carpeta del caso: `runs/rv-timeline/<RUN-ID>/logs/` (log de auditoría,
`hashes.csv` de cada archivo del caso leído, `environment.json`), `runs/rv-timeline/<RUN-ID>/reports/`
(`timeline.jsonl`, informe de estadísticas y, por elemento, una revisión técnica, un resumen y un formato de
custodia), y las entradas `run_started` y `run_finished` de la construcción en `case-log.jsonl`. La evidencia y las
ejecuciones de las otras herramientas solo se leen.

**Cómo leer el resultado:** `DONE` con código de salida 0 significa que cada ejecución se verificó y que no se levantó
ninguna señal de severidad media o alta. `DONE (to review: …)` con código de salida 3 es un resultado normal, no un
error: se excluyó una ejecución (`excluded` mayor que 0, el motivo se lista), o una señal requiere revisión (la
muestra contiene algunas). Cada señal dice lo que muestra y lo que no demuestra;
[usage.es.md](usage.es.md#4-interpretar-cada-señal) indica qué comprobar primero. `zone unknown` cuenta los eventos
cuya fuente no tenía zona horaria: se sitúan como si fueran UTC, nunca se convierten. El código de salida 3 antes de
leer nada significa que la carpeta del caso no pasó la verificación: no se escribió nada en ella.

Opciones de la construcción:

| Opción | Qué fija |
| --- | --- |
| `--case-dir` | La carpeta del caso (la que contiene `case.json`). Obligatoria. |
| `--case` (`-c`) | El ID del caso: si se indica, debe coincidir con `case.json`. |
| `--display-zone` | UTC (por defecto), un desfase fijo (`-05:00`), America/Bogota o Europe/Paris: agrega una columna de hora local. |
| `--lang` (`-l`) | Idioma(s) de los informes: en, es, fr (separados por comas) o all. |
| `--actor` (`-a`) | Nombre del perito en el log de auditoría y en los informes. |
| `--hash` (`-H`) | Uno o dos de md5, sha1, sha256, sha512, sha3-256, blake3 para los archivos que escribe la construcción (por defecto sha256). |
| `--progress` (`-p`) | bar, jsonl (un evento JSON por línea) o none. |
| `--jurisdiction` (`-j`) | Se registra tal como se pide; la jurisdicción propia del caso (co o fr) fija el formato de custodia. |
| `--out` (`-o`) | Se acepta y se ignora: todas las salidas van dentro de la carpeta del caso. |
| `--tsa-url` | Autoridad RFC 3161 (por defecto `http://timestamp.digicert.com`). |
| `--no-timestamp` | Sin solicitud de sello de tiempo (laboratorios sin red). |
| `--sign-cert` | Su certificado `.p12`/`.pfx`: cada informe PDF se firma con él. |
| `--sign-pass-env` | La variable de entorno que contiene su contraseña (por defecto `RV_SIGN_PASSWORD`). |
| `--tool`, `--from`, `--to`, `--clock-skew`, `--max-events`, `--no-timesketch` | Acotan la construcción (Tarea 2). |

## Tarea 2: Acotar la cronología

1. Elija qué conservar: solo algunas herramientas (`--tool`), una ventana UTC (`--from` y `--to`, RFC 3339), otra
   tolerancia de desfase de reloj (`--clock-skew`, segundos), un límite de eventos (`--max-events`), o ningún archivo de
   Timesketch (`--no-timesketch`).
2. Construya con esas opciones, por ejemplo solo correo e imágenes en noviembre de 2026:

   ```powershell
   rv-timeline build --case-dir case --tool rv-mailauth,rv-imgauth --from 2026-11-01T00:00:00Z --to 2026-11-30T00:00:00Z --clock-skew 120 --max-events 100000 --no-timestamp
   ```

3. Lea el resumen: las demás ejecuciones figuran como omitidas, nunca se dejan fuera en silencio:

   ```text
   DONE (to review: excluded runs or medium/high signals)  run 20261127T100712Z-ecc6cb
     case:     RV-SAMPLE-001
     runs:     verified 2, excluded 0, skipped 6
     events:   29 (zone unknown: 3)  items: 21  elapsed: 1.2 s
     signals:  high 0, medium 2, low 1, info 1
     timeline: case\runs\rv-timeline\20261127T100712Z-ecc6cb\reports\timeline.jsonl
     timestamp: off
     report:   case\runs\rv-timeline\20261127T100712Z-ecc6cb\reports\statistics.en.html
     logs:     case\runs\rv-timeline\20261127T100712Z-ecc6cb\logs
   ```

**Qué escribe:** una nueva construcción en `runs/rv-timeline/<RUN-ID>/`, como en la Tarea 1; lo que se dejó fuera
(ejecuciones omitidas, eventos fuera de la ventana, un límite alcanzado) consta en su log de auditoría y en sus
informes.

**Cómo leer el resultado:** las señales se calculan sobre los eventos conservados: una ventana que deja fuera la
recepción de un elemento quita también sus señales de recepción. Para un informe judicial, construya una vez sobre el
caso completo (Tarea 1) y acote en la vista de cronología o en Timesketch; conserve cualquier construcción acotada con
sus opciones. El código de salida 2 significa un error de uso: una herramienta o una zona de visualización
desconocidas, `--from`/`--to` no RFC 3339 o invertidos, o `--max-events 0`.

## Tarea 3: Verificar el log de auditoría de una construcción

1. Indique a `verify-log` la carpeta de logs de la construcción (o el `audit.jsonl` que contiene):

   ```powershell
   rv-timeline verify-log case\runs\rv-timeline\20261127T100700Z-db4b06\logs
   ```

2. Lea la salida:

   ```text
   OK  67 entries, chain intact: case\runs\rv-timeline\20261127T100700Z-db4b06\logs\audit.jsonl
       truncation: the final entry #67 is anchored by the case log (run_finished)
       outputs: 237 verified of 237 recorded (sha256)
   ```

3. Si la construcción tiene sello de tiempo, agregue `--tsa-ca <raíces de la TSA.pem>` para comprobar también la cadena
   de certificados de la TSA contra los certificados raíz de la propia TSA.

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** `OK` (código de salida 0) significa que ninguna entrada se editó, borró ni reordenó, que el
log sigue terminando en la entrada que registró el log del caso (línea `truncation`), que cada token de sello de tiempo
coincide, que el log de revisión (consulta en la GUI) está intacto, y que `timeline.jsonl`, cada informe, `hashes.csv`
y `environment.json` conservan los hashes que registró el log. `BROKEN` (código de salida 3) lista un problema por
línea. El código de salida 1 significa que el log o el archivo `--tsa-ca` no se pueden leer. La revocación del
certificado de la TSA nunca se comprueba.

## Tarea 4: Verificar el caso completo

1. Ejecute `verify-case` sobre la carpeta del caso; agregue `--rehash` donde la evidencia registrada sea accesible
   (vuelve a leer cada elemento):

   ```powershell
   rv-timeline verify-case case
   ```

2. Lea la salida (después de las Tareas 1 y 2: las siete ejecuciones de herramientas de la muestra y las dos
   construcciones):

   ```text
   OK  case RV-SAMPLE-001: 21 case-log entries, 21 registered items, 9 runs verified: case
       outputs: 1081 verified of 1081 recorded by the runs' audit logs
       final case-log entry: #21 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** `OK` (código de salida 0) significa que el log del caso, el registro, el log de auditoría y
el log de revisión de cada ejecución (de cada herramienta Rakvor) y cada salida registrada están intactos. Los avisos
(por ejemplo, una ejecución todavía en curso o un elemento no accesible para `--rehash`) se imprimen pero no hacen
fallar la comprobación. También es un problema una carpeta de ejecución que el log del caso no anuncia, o una ejecución terminada
cuyo final falta allí. Los elementos registrados en una ruta de red se nombran, no se abren, salvo que añada
`--allow-network-paths`: esa ruta la escribió quien creó el caso. Añada
`--tsa-ca <archivo de CA>` para comprobar también quién emitió los sellos de tiempo; sin él, es una advertencia. `BROKEN` (código de salida 3) lista cada comprobación fallida. El código de salida 1 significa
que la carpeta no es una carpeta de caso (no tiene `case.json`).

## Tarea 5: Agregar el sello de tiempo después de trabajar sin red

1. Sin red, construya como de costumbre, o con `--no-timestamp` (o `RV_NO_TIMESTAMP=1`) para que no se envíe ninguna
   solicitud. Sin `--no-timestamp`, el resumen muestra `timestamp: pending`.

   ```powershell
   rv-timeline build --case-dir case --no-timestamp
   ```

2. Cuando vuelva la red, agregue el sello de tiempo a la carpeta de logs de la construcción:

   ```powershell
   rv-timeline timestamp case\runs\rv-timeline\20261127T100728Z-0a302a\logs
   ```

3. Lea el resultado: `OK  timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69`. Use
   `--tsa-url` para elegir otra autoridad y `--actor` para nombrar al perito en la nueva entrada de auditoría.
4. Haga la Tarea 3 sobre la misma carpeta. Ahora muestra la línea del sello de tiempo y `TSA signature valid`:

   ```text
   OK  70 entries, chain intact: case\runs\rv-timeline\20261127T100728Z-0a302a\logs\audit.jsonl
       timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #69 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       outputs: 237 verified of 238 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00069.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Qué escribe:** `timestamp-<SEQ>.tsr` (el token RFC 3161) y `timestamp-<SEQ>.json` en la carpeta de logs, y la
entrada `timestamp_obtained` en `audit.jsonl`.

**Cómo leer el resultado:** el código de salida 0 significa que el sello de tiempo se obtuvo y se registró. El código
de salida 1 significa que no se pudo llegar a la autoridad; nada cambió, así que vuelva a intentarlo más tarde. El
código de salida 3 significa que el log falta o está roto; no se agrega ningún sello de tiempo a un log con la cadena rota. El sello
de tiempo demuestra cuándo existía el log, no que las horas de la cronología sean ciertas.

## Otros comandos

| Comando | Qué hace |
| --- | --- |
| `rv-timeline self-test` | Comprueba cada algoritmo de hash contra valores de prueba publicados. |
| `rv-timeline update-check` | Indica si hay publicada una versión más reciente. Solo avisa: no se descarga nada. `RV_NO_UPDATE_CHECK=1` lo desactiva. |
| `rv-timeline describe --json` | Imprime la descripción de la herramienta para RV Hub. No lee ni escribe nada. |

## Códigos de salida

| Código | Significado | Lo devuelve |
| --- | --- | --- |
| 0 | `build`: cada ejecución verificada y ninguna señal de severidad media o alta; comandos de verificación: todo lo comprobado está intacto. | todos los comandos |
| 1 | Error de ejecución: log del caso bloqueado por otra herramienta, salida no escribible, certificado de firma ilegible, TSA inaccesible (solo `timestamp`; `build` muestra `timestamp: pending` y continúa), carpeta que no es de caso (`verify-case`), self-test fallido, o una comprobación de versiones que no se pudo hacer. | `build`, `verify-log`, `verify-case`, `timestamp`, `self-test`, `update-check` |
| 2 | Error de uso: opción, herramienta o zona de visualización desconocidas, más de dos algoritmos, `--from`/`--to` no RFC 3339 o invertidos, `--max-events 0`, una carpeta que no es de caso, `--case` de otro caso. | todos los comandos (opción desconocida); `build` |
| 3 | `build`: al menos una ejecución excluida o una señal de severidad media o alta, o la carpeta del caso no pasa la verificación (no se escribe nada); un log roto, una verificación del caso fallida o (para `update-check`) una versión más reciente. | `build`, `verify-log`, `verify-case`, `timestamp`, `update-check` |
| 130 | Cancelado con Ctrl+C: se escriben informes parciales y la cancelación consta en el log de auditoría. | `build` |

## Dónde van las salidas

```mermaid
flowchart TB
    CASE["--case-dir CASO"] --> RUN["runs/rv-timeline/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-SEQ.tsr/.json · review.jsonl"]
    RUN --> R["reports/<br/>timeline.jsonl · statistics.json/.LANG.html/.LANG.pdf"]
    R --> I["items/NNNNN-nombre/<br/>technical · summary · custody"]
    CASE --> CJ["case-log.jsonl<br/>run_started · run_finished"]
    CASE -. "solo lectura" .-> O["runs/&lt;otras herramientas&gt;/ · evidence/"]
```

Todas las salidas van dentro de la carpeta del caso, en `<CASE>/runs/rv-timeline/<RUN-ID>/`; `--out` se acepta y se
ignora. Conserve la carpeta del caso completa: la carpeta de logs de la construcción es la prueba de lo que se leyó y
se hizo.

## Ayuda en la aplicación

Use **Cómo usar** en la barra superior. **Cerrar** o Esc cierra el panel. **Abrir la guía** abre esta guía.

La ayuda se abre en la pantalla actual. Cambie entre creación y revisión en el panel. Las acciones de ayuda se registran en la auditoría de la próxima ejecución.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Crear una cronología

Compare horas de ejecuciones registradas sin abrir las evidencias.

1. Elija la carpeta del caso. Compruebe el ID del caso y el número de elementos registrados.
2. Elija herramientas y un intervalo UTC. Salga de los campos de hora y números para aplicarlos. Las horas y los números no válidos conservan los ajustes anteriores.
3. Revise los ajustes de informes y confianza, cree la cronología y revise las exclusiones y los límites antes de interpretar las señales.
4. Solo aportan eventos las ejecuciones compatibles que pasan los controles de cadena de auditoría, finalización y hashes de archivos de entrada.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Cambia el idioma de la interfaz y la ayuda sin afectar los informes. | Opcional (por defecto: English) | English, Español, Français | - |
| **Carpeta del caso** | Contiene las ejecuciones registradas y recibe la nueva. | Obligatorio | Escriba la ruta o arrastre la carpeta que contiene case.json. | Vacía o no se puede abrir y verificar el caso. |
| **Examinar…** | Abre el selector de carpetas de caso de Windows. | Botón | Elija la carpeta con case.json. | - |
| **Abrir la última cronología de este caso** | Carga resultados de la última carpeta de ejecución por orden de nombre que contiene logs/audit.jsonl. | Botón | Úselo si aparece una ejecución previa. | Ejecución sin terminar, cadena no válida o fallo al verificar archivos. |
| **Zona de visualización** | Fija la hora local junto a UTC sin cambiar el orden de eventos. | Opcional (por defecto: UTC) | UTC, America/Bogota, Europe/Paris | - |
| **o un desfase fijo, p. ej. -05:00** | Sustituye la zona de visualización si se acepta. | Opcional (por defecto: Vacío) | Indique un desfase fijo como -05:00. Borrarlo conserva la zona. | Zona desconocida o desfase fuera de -14:00 a +14:00. |
| **rv-hashinv** | Incluye ejecuciones compatibles de rv-hashinv que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-pdfauth** | Incluye ejecuciones compatibles de rv-pdfauth que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-imgauth** | Incluye ejecuciones compatibles de rv-imgauth que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-rsmf** | Incluye ejecuciones compatibles de rv-rsmf que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-mailauth** | Incluye ejecuciones compatibles de rv-mailauth que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-certcheck** | Incluye ejecuciones compatibles de rv-certcheck que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **rv-avauth** | Incluye ejecuciones compatibles de rv-avauth que pasan las verificaciones de origen. | Opcional (por defecto: Activado) | Desmarque para excluir esta herramienta. | No se puede desmarcar la última herramienta seleccionada. |
| **Desde (UTC)** | Inicio UTC incluido. Una fecha sola empieza a las 00:00:00. | Opcional (por defecto: Vacío) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Hora no válida o inicio posterior al fin. |
| **Hasta (UTC)** | Fin UTC incluido. Una fecha sola termina a las 23:59:59. | Opcional (por defecto: Vacío) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Hora no válida o fin anterior al inicio. |
| **Desfase de reloj tolerado (s)** | Tolerancia para diferencias de reloj entre fuentes. Una zona desconocida puede ampliarla. | Opcional (por defecto: 300) | Segundos enteros de 0 a 604800. | No es un entero dentro del intervalo. |
| **Máximo de eventos** | Limita los eventos conservados tras el filtro horario. Revise el informe por si la cobertura es parcial. | Opcional (por defecto: 5000000) | Entero positivo. Se ignoran espacios, comas y guiones bajos. | Cero o entero sin signo de 64 bits no válido. |
| **Escribir timeline.jsonl (importación en Timesketch)** | Genera la lista de eventos para Timesketch y el visor. | Opcional (por defecto: Activado) | Mantenga marcado para listar eventos. | - |
| **Idioma de los informes** | Elige los idiomas de los informes. Los formularios de custodia usan inglés y francés (Francia) o español (Colombia). | Opcional (por defecto: English) | Elija un idioma o los tres. | - |
| **Perito** | Identifica al examinador en informes y registros. | Opcional (por defecto: Usuario de Windows) | Indique un nombre o deje vacío para usar el usuario de Windows. | - |
| **Sello de tiempo confiable** | Solicita un sello RFC 3161 de la cabecera de auditoría en ese momento. Si falla queda pendiente. | Opcional (por defecto: Activado) | Desmarcar la casilla solo evita la solicitud del sello de tiempo. Para evitar también la búsqueda de actualizaciones, defina RV_NO_UPDATE_CHECK=1 antes de iniciar la aplicación. | - |
| **Sello de tiempo confiable** | Define la autoridad de sellado si está activado. | Opcional (por defecto: http://timestamp.digicert.com) | URL RFC 3161 (http://, https://) | Dirección no válida o respuesta inutilizable deja la solicitud pendiente. |
| **Certificado de firma (.p12/.pfx)** | Activa la firma de PDF. | Opcional (por defecto: Vacío) | Ruta a un archivo PKCS#12 con clave privada RSA. | Falta el archivo o no se puede cargar el certificado. |
| **Examinar…** | Abre el selector de certificados de Windows. | Botón | .p12 / .pfx | - |
| **Contraseña del certificado** | Desbloquea el certificado seleccionado en memoria. | Opcional (por defecto: Vacío) | Indique la contraseña si se requiere. | Contraseña incorrecta para el archivo elegido. |
| **Construir la cronología** | Verifica las ejecuciones de origen y usa los datos aceptados. | Botón | Revise los ajustes e inicie una vez. | Caso no válido, ejecución en curso o archivo de firma inutilizable. |
| **Cancelar** | Solicita parar antes de la próxima ejecución de origen y generar informes parciales si se detecta. Puede llegar tarde y no tener efecto. | Botón | Pulse durante la creación. | - |
| **Abrir informe** | Abre reports/statistics.LANG.html en el primer idioma de informe. | Botón | Úselo tras la creación. | - |
| **Abrir carpeta de logs** | Abre la carpeta logs de esta ejecución. | Botón | Úselo tras la creación. | - |
| **Abrir la vista de cronología** | Muestra los resultados cargados en el visor. | Botón | Úselo debajo de las señales. | - |

Qué escribe y muestra:

- El caso registra la creación en case-log.jsonl. En runs/rv-timeline/RUN-ID/, logs/audit.jsonl registra los hashes SHA-256 de logs/environment.json, logs/hashes.csv, los informes siguientes y reports/timeline.jsonl si se genera.
- reports/statistics y reports/items/NNNNN-name/{technical,summary,custody} usan .json, .LANG.html y .LANG.pdf. Un sello de tiempo obtenido añade logs/timestamp-SEQ.tsr y .json. Se registra el SHA-256 del sello.
- logs/audit.log es una copia legible que no se verifica. Si la cadena pasa la verificación, no se detectó ninguna entrada editada, eliminada o reordenada. Detectar un truncamiento o una reescritura completa requiere una referencia externa.

### Revisar eventos

Rastree los eventos hasta sus fuentes. Una señal orienta la revisión, no es un veredicto.

1. Elija qué hora aparece primero. Filtre la lista y aplique los límites UTC.
2. Seleccione una señal para resaltar eventos relacionados. Seleccione una fila para ver el archivo, SHA-256 y puntero.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Cambia el idioma de la interfaz y la ayuda sin afectar los informes. | Opcional (por defecto: English) | English, Español, Français | - |
| **Volver** | Vuelve al formulario y quita las selecciones de evento y señal. | Botón | Pulse para volver. | - |
| **Horas primero en** | Muestra primero la zona de la cronología si se conoce la zona de origen. | Opcional (por defecto: UTC) | Seleccione la zona de la cronología. | - |
| **UTC** | Muestra UTC primero para zonas conocidas. Las desconocidas conservan la hora original. | Opcional (por defecto: UTC) | UTC | - |
| **Herramienta** | Limita los eventos por herramienta de origen. | Opcional (por defecto: Todos) | Elija una herramienta o todas. | - |
| **Elemento de evidencia** | Limita los eventos a un elemento de evidencia. | Opcional (por defecto: Todos) | Elija un elemento o todos. | - |
| **Tipo** | Limita los eventos por tipo. | Opcional (por defecto: Todos) | Elija un tipo o todos. | - |
| **Severidad** | Conserva eventos vinculados a señales de gravedad igual o superior a la elegida. | Opcional (por defecto: Todos) | Elija un mínimo o todos. | - |
| **Desde (UTC)** | Inicio UTC incluido. Una fecha sola empieza a las 00:00:00. | Opcional (por defecto: Vacío) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Hora no válida o inicio posterior al fin. |
| **Hasta (UTC)** | Fin UTC incluido. Una fecha sola termina a las 23:59:59. | Opcional (por defecto: Vacío) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Hora no válida o fin anterior al inicio. |
| **Aplicar** | Aplica los límites UTC escritos a los filtros actuales. | Botón | Pulse aquí o Intro en un campo horario. | Un intervalo no válido conserva el anterior. |
| **Quitar filtros** | Quita todos los filtros incluidos ambos límites horarios. | Botón | Pulse para recuperar la lista completa. | - |
| **Señales** | Resalta los eventos relacionados que pasan los filtros. Algunas señales no tienen filas. | Botón | Seleccione una señal. Repita para desmarcarla. | - |
| **Evento** | Muestra detalles del evento y la cita de origen. | Botón | Seleccione una fila de evento. | - |
| **x** | Cierra el panel de detalles del evento. | Botón | Pulse x. | - |

Qué escribe y muestra:

- Al cargar, el visor comprueba la cadena de auditoría, run_finished y los hashes registrados de statistics.json y, si figura, timeline.jsonl. Sin este último no hay filas de eventos. Al releer una línea modificada se rechaza.
- La apertura de resultados, los cambios de filtros u orden horario y la selección de señales o eventos se registran en logs/review.jsonl de la ejecución. Si falla la escritura, las entradas se guardan para la próxima ejecución. Los informes no cambian.

La evidencia nunca se modifica: las herramientas Rakvor solo la leen. Cada resultado es una señal, no un veredicto: dice lo que se observó, no lo que prueba.
<!-- help:end -->
