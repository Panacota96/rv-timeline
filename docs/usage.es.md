> La versión de referencia es la inglesa ([usage.md](usage.md)); esta traducción la sigue.

# Guía de uso: de la recepción a la cronología del caso

Esta guía acompaña al perito en un caso de principio a fin: registrar la evidencia con **RV HashInv**, examinarla con
las herramientas de análisis, construir la cronología con **RV Timeline**, leerla (informes, visor de escritorio,
Timesketch) y verificar el caso completo antes de entregarlo. Las tareas habituales en breve:
[quick-guide.es.md](quick-guide.es.md). Cada opción: [usage-cli.md](usage-cli.md) (generado a partir de `--help`, en
inglés). La aplicación de escritorio: [usage-gui.es.md](usage-gui.es.md). Por qué funciona cada paso:
[theory.md](theory.md) (en inglés). Qué contiene cada salida: [reports.md](reports.md) (en inglés).

```mermaid
sequenceDiagram
    participant E as Perito
    participant H as rv-hashinv (recepción)
    participant A as herramientas de análisis
    participant T as rv-timeline
    participant C as Carpeta del caso
    participant S as Timesketch
    E->>H: scan -i EVIDENCE --case-dir CASE --case ID
    H->>C: case.json, registro (E0001…), runs/rv-hashinv/RUN
    E->>A: rv-pdfauth / rv-imgauth / rv-mailauth / rv-certcheck analyze, rv-rsmf convert (--case-dir CASE)
    A->>C: runs/TOOL/RUN (cada elemento verificado de nuevo contra el registro)
    E->>T: build --case-dir CASE --display-zone …
    T->>C: verificar cada ejecución, leerla, runs/rv-timeline/RUN (timeline.jsonl, informes)
    E->>T: rv-timeline-gui: visor de la cronología
    T->>C: review.jsonl (consulta, anclada a run_finished)
    E->>S: importar timeline.jsonl
    E->>T: verify-case CASE, verify-log RUN/logs
```

## Contenido

- [1. Antes de empezar](#1-antes-de-empezar)
- [2. Recorrido de un caso](#2-recorrido-de-un-caso) (con [RV Hub](#26-inicio-desde-rv-hub---case-dir-y-describe---json))
- [3. Leer las salidas](#3-leer-las-salidas)
- [4. Interpretar cada señal](#4-interpretar-cada-señal)
- [5. Acotar una construcción](#5-acotar-una-construcción)
- [6. Sellos de tiempo](#6-sellos-de-tiempo)
- [7. Firmar los informes con el certificado del perito](#7-firmar-los-informes-con-el-certificado-del-perito)
- [8. Verificar una construcción](#8-verificar-una-construcción)
- [9. Solución de problemas](#9-solución-de-problemas)

## 1. Antes de empezar

| Comprobación | Cómo |
| --- | --- |
| La herramienta instalada es la versión auténtica y funciona | [installation.es.md](installation.es.md), pasos 2–6: `SHA256SUMS`, procedencia, Authenticode, `rv-timeline self-test`, el caso de muestra |
| La carpeta del caso existe y está intacta | La crea rv-hashinv en la recepción; `rv-timeline verify-case <CASE>` sale con 0 |
| Las ejecuciones de análisis han terminado y son de versiones admitidas | rv-hashinv 0.4.x–0.7.x, rv-pdfauth 0.4.x–0.6.x, rv-imgauth 0.3.x–0.5.x, rv-rsmf 0.3.x–0.5.x, rv-mailauth 0.2.x–0.4.x, rv-certcheck 0.2.x–0.4.x, rv-avauth 0.2.x–0.4.x; las ejecuciones de RV Hub y RV Report se omiten, no se excluyen ([theory.md B3](theory.md#b3-run-discovery-and-verification), en inglés); otras versiones se excluyen, nunca se adivinan |
| La zona de cada fuente está documentada | Configuración del dispositivo anotada en la recogida (menú de la cámara, ajustes del teléfono, zona del servidor de correo); para las exportaciones de chat, la zona que se da a rv-rsmf con `--timezone`. Una fuente sin zona queda como "zona desconocida" ([theory.md A5](theory.md#a5-times-without-a-time-zone), en inglés) |
| El reloj del puesto | Sincronizado (fuente horaria anotada); el log de auditoría de la construcción y las referencias de `EVENT_IN_FUTURE` usan las horas de las ejecuciones |
| Base legal | Mandato y base de protección de datos ([admissibility.md](admissibility.md#55-personal-data), en inglés) |

## 2. Recorrido de un caso

Los comandos y salidas que siguen son reales: el caso de muestra ([examples/sample](../examples/sample/README.md), en
inglés), escrito por las seis herramientas publicadas, construido con esta versión (rutas abreviadas, sellos de tiempo
desactivados).

### 2.1 Recepción con RV HashInv

rv-hashinv abre la carpeta del caso y registra cada archivo una sola vez (ID de evidencia `E0001`…), con la hora de
recepción que ancla las señales de recepción de la cronología. rv-timeline es una herramienta con **papel de
análisis**: nunca escribe el registro ([case-folder.md](case-folder.md), en inglés).

```powershell
rv-hashinv scan -i R:\evidence -r --case-dir R:\case --case RV-SAMPLE-001 --jurisdiction co --hash sha256,md5 --actor "Ana Ruiz"
```

### 2.2 Las herramientas de análisis

Cada herramienta vuelve a hashear los elementos que examina, los compara con el registro y escribe su ejecución en
`runs/<tool>/<RUN-ID>/` (los comandos que escribieron el caso de muestra, de `tests/make_sample_case.sh`):

```powershell
rv-pdfauth   analyze -i R:\evidence\pdf    --case-dir R:\case --hash sha256,md5
rv-imgauth   analyze -i R:\evidence\images --case-dir R:\case --hash sha256,md5 --maps none
rv-rsmf      convert -i R:\evidence\chat -r --timezone Europe/Paris --case-dir R:\case --hash sha256,md5
rv-mailauth  analyze -i R:\evidence\mail   --dkim-keys R:\inputs\dkim-keys.txt --own-domain acme.example --case-dir R:\case --hash sha256,md5
rv-certcheck analyze -i R:\evidence\certs  --anchor R:\anchors\rakvor-lab-root.crt --at 2026-06-01T00:00:00Z --case-dir R:\case --hash sha256,md5
```

Deje que cada ejecución termine: una ejecución cancelada o fallida se excluye de la cronología (`not_finished`). Las
ejecuciones sin red pueden recibir el sello de tiempo más tarde con el comando `timestamp` de cada herramienta; la
cronología no exige tokens, pero los muestra como eventos `run.timestamped`.

### 2.3 Construir la cronología

```powershell
rv-timeline build --case-dir R:\case --hash sha256,md5 --display-zone America/Bogota --lang all --actor "Ana Ruiz"
```

```text
DONE (to review: excluded runs or medium/high signals)  run 20261113T115004Z-dcb88e
  case:     RV-SAMPLE-001
  runs:     verified 7, excluded 0, skipped 0
  events:   154 (zone unknown: 5)  items: 21  elapsed: 2.4 s
  signals:  high 1, medium 5, low 1, info 1
  timeline: R:\case\runs\rv-timeline\20261113T115004Z-dcb88e\reports\timeline.jsonl
  timestamp: off
  report:   R:\case\runs\rv-timeline\20261113T115004Z-dcb88e\reports\statistics.en.html
  logs:     R:\case\runs\rv-timeline\20261113T115004Z-dcb88e\logs
```

El código de salida 3 significa aquí "a revisar": cada ejecución se verificó, y la muestra contiene señales de
severidad media y alta. El mismo comando sobre la copia alterada `digest-mismatch` (una salida de rv-imgauth cambiada
después de su ejecución; escriba las tres copias con
`python tests/make_sample_case.py tamper examples/sample/case <carpeta>`) deja fuera esa ejecución y dice por qué:

```text
  runs:     verified 6, excluded 1, skipped 0
  events:   132 (zone unknown: 3)  items: 21
  signals:  high 0, medium 5, low 1, info 1
  excluded: runs/rv-imgauth/20261113T232757Z-cbb6f3 (digest_mismatch: reports/items/00003-future-exif.jpg/metadata.json: md5 differs from logs/audit.jsonl)
```

La `EXIF_AFTER_INTAKE` sembrada desaparece con la ejecución excluida: sus eventos no están en absoluto en la
cronología.

Una ruta en una carpeta compartida de red la escribió quien creó el caso, así que ninguna herramienta la abre por sí
sola. `verify-case` la nombra y solo la abre con `--allow-network-paths`. Una ejecución que toma su evidencia del
registro se detiene y dice de qué elemento se trata: agregue ese archivo, o su carpeta, a las entradas.

### 2.4 Revisión en la aplicación de escritorio

Inicie **RV Timeline**, elija la carpeta del caso, **Abrir la última cronología de este caso** (o constrúyala) y luego
**Abrir la vista de cronología**: cada evento en UTC y en la zona de visualización, filtros por herramienta, elemento,
tipo, severidad y ventana UTC, señales que resaltan sus eventos, y la cita de cada evento. Cada vista, filtro y
selección se registra en el `review.jsonl` de la construcción ([usage-gui.es.md](usage-gui.es.md)).

### 2.5 Timesketch

`reports/timeline.jsonl` está en el formato de importación JSONL de Timesketch (`message`, `datetime`,
`timestamp_desc` más atributos `rakvor_*`, [reports.md](reports.md#timelinejsonl-fields), en inglés). En Timesketch:
*Upload timeline* → elija el archivo → dele un nombre que incluya el ID del caso y el ID de la ejecución de
rv-timeline. Busque `rakvor_zone:"unknown"` para ver los eventos de zona desconocida (su `datetime` es la hora de pared
leída como UTC), `rakvor_event_id:"…"` para encontrar los eventos que cita una señal, `rakvor_tool:"rv-mailauth"` para
limitarse a una fuente. Mantenga las anotaciones de Timesketch separadas de las salidas de la herramienta: son trabajo
del perito, no parte de la construcción auditada. Importar envía el archivo al servidor de Timesketch: compruebe dónde
se ejecuta y quién puede leerlo (datos personales, [admissibility.md](admissibility.md#55-personal-data), en inglés).

### 2.6 Inicio desde RV Hub: `--case-dir` y `describe --json`

RV Hub (el lanzador de Rakvor) encuentra las herramientas instaladas y las abre sobre una carpeta de caso:

- **`rv-timeline-gui.exe --case-dir <CASE>`** inicia la aplicación de escritorio con **Carpeta del caso** completada
  (`--case-dir=<CASE>` también funciona). El ajuste se escribe en el log de auditoría de la construcción como
  `ui_case_dir_from_launcher` seguido de `ui_case_dir_changed`; un `--case-dir` sin carpeta se ignora, se indica en
  la ventana y se registra como `ui_launch_argument_ignored`.
- **`rv-timeline describe --json`** imprime un objeto JSON (claves ordenadas, esquema
  [`schemas/describe.schema.json`](../schemas/describe.schema.json), `rakvor.describe/1`) que lee RV Hub. No lee ni
  escribe nada.

| Campo | Valor para rv-timeline |
| --- | --- |
| `tool`, `title`, `version` | `rv-timeline`, `RV Timeline`, la versión del producto (`version.txt`) |
| `role` | `analysis` (lee el registro; nunca lo escribe) |
| `main_verb` | `build` |
| `accepts` | `json`, `jsonl`, sin firma: su entrada es una carpeta de caso, así que RV Hub nunca la sugiere para un archivo de evidencia |
| `case_formats`, `log_formats` | `rakvor.case/1`; los logs de auditoría y de revisión |
| `cli_exe`, `gui_exe` | `rv-timeline.exe`, `rv-timeline-gui.exe` |
| `exit_codes` | 0, 1, 2, 3, 130 (sección 9) |

### 2.7 Verificar el caso completo

```powershell
rv-timeline verify-case R:\case
# OK  case RV-SAMPLE-001: 19 case-log entries, 21 registered items, 8 runs verified: R:\case
#     outputs: 1016 verified of 1016 recorded by the runs' audit logs
#     final case-log entry: #19 9f2c…
#     note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
rv-timeline verify-log R:\case\runs\rv-timeline\20261113T115004Z-dcb88e\logs
# OK  67 entries, chain intact: …\audit.jsonl
#     truncation: the final entry #67 is anchored by the case log (run_finished)
#     outputs: 409 verified of 409 recorded (md5, sha256)
```

`verify-log` vuelve a hashear cada archivo que registra el log de auditoría de la construcción (`timeline.jsonl`,
informes, `hashes.csv`, `environment.json`); `verify-case` hace lo mismo para cada ejecución del caso e imprime
`outputs: N verified of M recorded by the runs' audit logs`. Una salida editada, borrada o sustituida se nombra
(`output reports/timeline.jsonl: sha256 differs from audit entry #…`) y da la salida 3. `verify-case` también imprime
`review logs: <n> entries, chains intact`; tras consultar en la GUI, `verify-log` imprime
`review.jsonl: <n> entries, chain intact`. Luego entregue la carpeta del caso completa.

## 3. Leer las salidas

```text
R:\case\runs\rv-timeline\<RUN-ID>\
  logs\audit.jsonl             every run discovered / verified / read / excluded / skipped, every digest
  logs\hashes.csv              the case files the build read (205 rows for the sample)
  logs\review.jsonl            GUI viewing after the build (when any)
  reports\timeline.jsonl       154 events, Timesketch format
  reports\statistics.<lang>.html|.pdf|.json   runs table, events per tool and kind, signals, limitations
  reports\items\00013-future-exif.jpg\technical.<lang>.html   the item's events (UTC, display zone, original, citation) and signals
```

Empiece por el **informe de estadísticas**: la tabla de *ejecuciones consideradas* (cualquier ejecución excluida u
omitida, con su motivo), luego las señales y luego los elementos con señales. En la revisión técnica de un elemento,
cada fila de evento muestra la hora UTC, la hora en la zona de visualización (o "zona desconocida, tal como está
escrita"), la redacción original, el tipo, la herramienta y la cita (archivo de salida y puntero JSON): abra ese
archivo en la carpeta de la ejecución de la herramienta para ver el valor en su contexto. Los formatos de salida en
detalle: [reports.md](reports.md) (en inglés).

## 4. Interpretar cada señal

Cada señal es una **diferencia entre fuentes**, nunca una conclusión. Antes de confiar en una, compruebe las
explicaciones inocentes que enumera ([reports.md](reports.md#signals-catalogue), en inglés) frente a lo que sabe de
los dispositivos.

| Señal | Primeras comprobaciones |
| --- | --- |
| `EXIF_AFTER_INTAKE` | Las otras fotos de la cámara (¿el mismo desfase?), la zona en EXIF (parámetro `zone`), el hash de la foto frente al registro (informe de rv-imgauth), el historial XMP. |
| `FILE_MODIFIED_AFTER_INTAKE` | Qué ejecución vio la nueva hora (eventos citados); si el contenido sigue coincidiendo con el registro (el control del caso de la herramienta de análisis); cómo se manejó la copia tras la recepción. |
| `MAIL_DATE_AFTER_FIRST_HOP` | Los otros saltos, la zona del remitente, el resultado DKIM de rv-mailauth y los hallazgos del tipo `TIMEZONE_INCONSISTENT` del mensaje. |
| `PDF_REVISION_BEFORE_PREVIOUS` | El informe de revisiones de rv-pdfauth (qué cambió en esa revisión), la hora de firma CMS de cualquier firma y el token RFC 3161. |
| `EVENT_IN_FUTURE` | El reloj del dispositivo (otros archivos suyos), fechas previstas (contratos, eventos), la zona. |
| `CLOCK_SKEW_SUSPECTED` | Si el desfase coincide con una diferencia de zonas (múltiplos de 3 600 s) o con un error de reloj conocido; a menudo explica otras señales del mismo elemento. |
| `RUN_NOT_VERIFIED` | El motivo: `not_finished` (vuelva a ejecutar la herramienta), `unsupported_version` (use una versión admitida), `chain_broken` / `digest_mismatch` / `timestamp_invalid` (investigue; nunca repare un log a mano). |
| `ZONE_UNKNOWN_EVENTS` | Qué fuentes (`tools`); establezca su zona a partir de las notas de recogida antes de confiar en su orden. |

## 5. Acotar una construcción

| Necesidad | Opción | Se registra como |
| --- | --- | --- |
| Solo algunas herramientas | `--tool rv-mailauth,rv-imgauth` | `run_skipped` (`tool_filter`) por cada otra ejecución |
| Una ventana de tiempo | `--from 2026-11-01T00:00:00Z --to 2026-11-08T00:00:00Z` (RFC 3339, se admite un desfase) | `events_outside_filters` por ejecución, `events_filtered_out` |
| Un límite de tamaño | `--max-events 100000` | `event_cap_reached`, las ejecuciones posteriores `run_skipped` (`max_events`), `TL_MAX_EVENTS` |
| Otra tolerancia | `--clock-skew 120` (segundos) | `run_started`, el `tolerance_s` de cada señal, `TL_CLOCK_SKEW` |
| Sin archivo de Timesketch | `--no-timesketch` | `run_started`; el visor de la GUI no tiene entonces nada que listar |

Las señales se calculan sobre los eventos **conservados**: una ventana que excluye la recepción de un elemento quita
también sus señales de recepción. Para un informe judicial, construya una vez sobre el caso completo y acote en el
visor o en Timesketch; conserve cualquier construcción acotada con sus opciones.

## 6. Sellos de tiempo

Por defecto, la construcción pide a una autoridad RFC 3161 (`--tsa-url`, por defecto `http://timestamp.digicert.com`)
un sello de tiempo para la cabeza de su cadena de auditoría. Sin red, use `--no-timestamp` (o `RV_NO_TIMESTAMP=1`);
una construcción que no llega a la TSA termina con `timestamp_pending`. Agregue el token más tarde:

```powershell
rv-timeline timestamp R:\case\runs\rv-timeline\<RUN-ID>\logs
rv-timeline verify-log R:\case\runs\rv-timeline\<RUN-ID>\logs --tsa-ca digicert-tsa-roots.pem
# → … TSA signature valid (signer: …); chain validated to … (revocation not checked)
```

Comprobación independiente con OpenSSL (la huella es el `head` de `timestamp-<N>.json`):
`openssl ts -verify -digest <head> -in timestamp-<N>.tsr -CAfile tsa-roots.pem` → `Verification: OK` (solo la firma y
la cadena, no la revocación: establezca el estado del certificado de la TSA en genTime a partir de evidencia CRL/OCSP,
[ADR 0002](adr/0002-tsa-token-verification.md), en inglés).

## 7. Firmar los informes con el certificado del perito

```powershell
$env:RV_SIGN_PASSWORD = Read-Host -AsSecureString | ConvertFrom-SecureString -AsPlainText
rv-timeline build --case-dir R:\case --sign-cert C:\certs\ana-ruiz.p12 --lang es
Remove-Item Env:\RV_SIGN_PASSWORD
```

Cada PDF se firma (solo certificados RSA); el sujeto del certificado y su huella SHA-256 se registran
(`signing_certificate_loaded`) y se imprimen en cada informe; la contraseña nunca se registra. Compruébelo con
`pyhanko sign validate --pretend-trust <cert> <archivo.pdf>` o con Acrobat
([theory.md B13](theory.md#b13-signed-pdf-reports-and-custody-forms), en inglés).

## 8. Verificar una construcción

Cualquiera (usted, un colega, un perito de la contraparte) puede comprobar una construcción con la carpeta del caso:

| Paso | Comando | Prueba |
| --- | --- | --- |
| 1 | `rv-timeline verify-log <RUN>\logs` (salida 0 intacto, 3 roto, truncado o una salida cambiada) | Ninguna entrada se editó, borró ni reordenó; los tokens de sello de tiempo coinciden; el log llega a la última entrada que registró el log del caso; `review.jsonl` intacto y anclado a esta construcción; cada salida que registra el log conserva sus hashes (línea `outputs:`) |
| 2 | `python tests/verify_chain.py <RUN>/logs` (árbol de código) | Lo mismo, con una implementación independiente; además vuelve a hashear los archivos listados en `hashes.csv` y cada salida que registra el log de auditoría |
| 3 | `rv-timeline verify-case <CASE>` (agregue `--rehash` donde la evidencia sea accesible) | Cada ejecución, incluida la de la construcción, es la que anunció el log del caso y está completa, con cada salida registrada sin cambios; el registro está intacto |
| 4 | Paso 1 (línea `outputs:`); el script de abajo para una comprobación independiente | `timeline.jsonl`, cada informe, `environment.json` y `hashes.csv` conservan los hashes registrados en el log |
| 5 | Vuelva a construir sobre una **copia** del caso con las mismas opciones | El mismo SHA-256 de `timeline.jsonl` ([theory.md B14](theory.md#b14-determinism-and-repeatability), en inglés) |
| 6 | `python tests/validate_reports.py <RUN>/reports` | Cada informe JSON cumple su esquema |

El paso 4 está incluido en `verify-log` y `verify-case`. Para comprobarlo con un código que cabe en una pantalla (una
implementación independiente, p. ej. para un perito de la contraparte), vuelva a hashear cada archivo que registró la
construcción:

```bash
python - "<RUN>/logs" "<RUN>/reports" <<'EOF'
import hashlib, json, pathlib, sys
log, rep = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
def digest(p, algo):
    h = hashlib.new({"sha3-256": "sha3_256"}.get(algo, algo)); h.update(p.read_bytes()); return h.hexdigest()
checked = bad = 0
for line in (log / "audit.jsonl").open(encoding="utf-8"):
    e = json.loads(line); a, d = e["action"], e["details"]
    if a in ("item_reports_written", "timeline_written"):
        files = {rep / d["folder"].removeprefix("reports").lstrip("/") / k: v for k, v in d["files"].items()}
    elif a == "statistics_report_written":
        files = {rep / k: v for k, v in d["files"].items()}
    elif a in ("environment_recorded", "hash_register_written"):
        files = {log / e["item"]: d}
    else:
        continue
    for p, digests in files.items():
        algo = next(x for x in ("sha256", "sha512", "sha3-256", "sha1", "md5", "blake3") if x in digests)
        if algo == "blake3":
            continue  # not in hashlib; another algorithm of the run is checked when present
        checked += 1
        got = digest(p, algo) if p.is_file() else "missing"
        if got != digests[algo]:
            bad += 1; print("MISMATCH", p, algo, got)
print(f"{checked} files checked, {bad} mismatches"); sys.exit(3 if bad else 0)
EOF
```

Un solo archivo en PowerShell: `(Get-FileHash <archivo> -Algorithm SHA256).Hash.ToLower()` y busque el valor en
`audit.jsonl`.

## 9. Solución de problemas

### Códigos de salida

| Comando | 0 | 1 | 2 | 3 | 130 |
| --- | --- | --- | --- | --- | --- |
| `build` | construida; cada ejecución verificada, ninguna señal media/alta | error de ejecución (log del caso bloqueado, salida no escribible, certificado ilegible) | error de uso (opción, herramienta o zona de visualización desconocidas, tres algoritmos, idioma no admitido, `--from`/`--to` no RFC 3339 o invertidos, `--max-events 0`, carpeta que no es de caso, `--case` de otro caso) | construida con ≥ 1 ejecución excluida o ≥ 1 señal media/alta; o el caso no pasa la verificación (no se escribe nada) | cancelada (Ctrl+C), informes parciales escritos |
| `verify-log` | intacto | log o `--tsa-ca` ilegibles | — | cadena rota, token que no coincide, truncado, o una salida registrada editada, borrada o sustituida | — |
| `verify-case` | caso intacto (se imprimen avisos) | no es una carpeta de caso (no tiene `case.json`) | — | al menos una comprobación falló | — |
| `timestamp` | obtenido y registrado | TSA inaccesible (nada cambió) | — | log que falta o roto (no se agrega nada) | — |
| `self-test` | todo pasa | un fallo: no use este programa | — | — | — |
| `describe` | descripción impresa | — | error de uso | — | — |

### Situaciones habituales

| Situación | Solución |
| --- | --- |
| Una ejecución se excluye como `not_finished` | La ejecución de la herramienta se canceló o falló, o el log del caso no tiene `run_finished` para ella: vuelva a ejecutar esa herramienta sobre el caso y reconstruya. |
| Una ejecución se excluye como `unsupported_version` | El caso contiene una ejecución de una versión de herramienta que este rv-timeline no lee; el informe de estadísticas lista las versiones admitidas. Use una versión admitida de la herramienta, o espere a un lector. |
| Una ejecución se excluye como `unsupported_tool` | Una carpeta de ejecución de una herramienta para la que rv-timeline no tiene lector (por ejemplo, una herramienta Rakvor más reciente); faltan sus eventos. |
| Una ejecución se excluye como `chain_broken`, `digest_mismatch` o `timestamp_invalid` | El registro de la ejecución, una salida o un sello de tiempo cambió después de la ejecución, o se eliminó una salida (los informes impresos también cuentan: restáurelos desde una copia). **No** lo repare: ejecute `verify-case`, investigue, documente; vuelva a ejecutar la herramienta en una nueva ejecución si hace falta. |
| `the case folder … fails verification; a broken case is never extended` (salida 3) | El log del caso, `case.json` o el registro cambiaron. No se escribió nada. Investigue con `verify-case`; nunca edite un log del caso a mano. |
| `the case log is locked by <tool> (…); try again when it has finished` | Otra herramienta está escribiendo; espere y vuelva a ejecutar. Un bloqueo de más de 10 minutos se informa como obsoleto y nunca se borra automáticamente. |
| `--from`/`--to` rechazados | Use RFC 3339 con zona: `2026-11-01T00:00:00Z` o `2026-11-01T00:00:00-05:00`. |
| `unknown display zone '…'` | Solo `UTC`, un desfase fijo (`-05:00`, `+0100`), `America/Bogota` o `Europe/Paris` (sin base de datos tz). |
| Menos eventos de los esperados para un elemento | La herramienta de origen no escribió esa hora, el lector omitió un valor que no pudo analizar (`TL_TIMES_SKIPPED` en los informes; `times_skipped` y ejemplos en la entrada de auditoría `run_read` de la ejecución), la herramienta de origen omitió un enlace o archivo especial de su entrada (`TL_INPUT_SKIPPED`), la ventana o el límite lo dejaron fuera, o la ejecución está excluida. Compruebe el informe de la herramienta de origen para el elemento. |
| Los eventos llevan `registry_match: differs` | La ejecución de análisis examinó una copia que no coincidía con el registro (su propio informe tiene `EVIDENCE_HASH_MISMATCH_WITH_CASE`): esas horas describen otro archivo. Encuentre la copia correcta y vuelva a ejecutar esa herramienta. |
| Una ejecución se excluye como `unreadable` con una ruta fuera del caso | Una ruta de salida registrada no es una ruta relativa simple, o un enlace simbólico o una unión en la carpeta de la ejecución lleva fuera de la carpeta del caso: la construcción se niega a seguirlo. Investigue cómo se armó la carpeta del caso. |
| `warning: timestamp pending (…)` | Vea [Sellos de tiempo](#6-sellos-de-tiempo). |
| `truncated: …` (`verify-log`) | Se quitaron entradas del final del log; investigue, no lo repare. |
