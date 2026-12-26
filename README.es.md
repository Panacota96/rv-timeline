> La versión de referencia es la inglesa ([README.md](README.md)); esta traducción la sigue.

<p align="center"><img src="assets/brand/rv-mark.png" width="96" alt="Logo RV de Rakvor"></p>

# RV Timeline

[English](README.md) · **Español** · [Français](README.fr.md)

<!-- forge:description -->
**Supercronología del caso.** Construye una cronología citada de un caso Rakvor a partir de las salidas auditadas de las otras seis herramientas (recepción y horas de archivo, fechas y revisiones de PDF, horas EXIF/XMP/PNG, mensajes de chat, fechas y retransmisiones de correo, validez de certificados y horas RFC 3161), verificando cada ejecución antes de leerla, y la escribe para Timesketch.
<!-- /forge:description -->

[![CI](https://github.com/Panacota96/rv-timeline/actions/workflows/ci.yml/badge.svg)](https://github.com/Panacota96/rv-timeline/actions/workflows/ci.yml)
![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-6B00FF)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)

RV Timeline reúne en **una cronología** lo que las otras herramientas Rakvor ya establecieron sobre la evidencia de un
caso: cada valor de hora que escribieron, en UTC, con la redacción propia de la fuente, y cada evento citando la
ejecución de la herramienta, el archivo de salida, su SHA-256 y el lugar dentro de él. Nunca abre la evidencia, y solo
lee una ejecución de una herramienta después de comprobar que su propio registro está intacto. Donde las fuentes no
coinciden en el tiempo informa de **señales** (una fecha EXIF posterior a la recepción, un Date de correo posterior a
su primera retransmisión, una revisión de PDF fechada antes de la anterior, …), nunca un veredicto: cada señal dice lo
que muestra **y lo que no demuestra**.

![Ventana principal tras construir la cronología del caso de muestra](docs/images/gui-main.png)

```mermaid
flowchart LR
    C[("Carpeta del caso<br/>case.json · case-log.jsonl<br/>evidence/registry.json")] --> D["Descubrir las ejecuciones<br/>runs/&lt;tool&gt;/&lt;RUN-ID&gt;"]
    D --> V{"Verificar cada ejecución<br/>cadena de auditoría · terminada ·<br/>ancla en el log del caso · hashes de las salidas"}
    V -- "falla" --> X["excluida<br/>RUN_NOT_VERIFIED"]
    V -- "ok" --> R["Lector por herramienta<br/>rv-hashinv · rv-pdfauth · rv-imgauth<br/>rv-rsmf · rv-mailauth · rv-certcheck · rv-avauth"]
    R --> E["Eventos en UTC<br/>redacción original + cita"]
    E --> S["Orden (utc, id)<br/>señales entre fuentes"]
    S --> O[["timeline.jsonl (Timesketch)<br/>informes por elemento + estadísticas"]]
    S -.-> L[("Log de auditoría<br/>encadenado por hash, con sello de tiempo")]
```

## Contenido

- [Qué hace](#qué-hace)
- [Instalación](#instalación)
- [Inicio rápido](#inicio-rápido)
- [Salidas](#salidas)
- [Límites](#límites)
- [Documentación](#documentación)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Contribuir, seguridad, licencia](#contribuir-seguridad-licencia)
- [Licencia](#licencia)

## Qué hace

| | |
| --- | --- |
| **Una cronología por caso** | Lee las ejecuciones de rv-hashinv (recepción, horas del sistema de archivos), rv-pdfauth (fechas Info, firmas, revisiones), rv-imgauth (horas EXIF, XMP, PNG, GPS), rv-rsmf (eventos de chat), rv-mailauth (Date, saltos Received, adjuntos, líneas de mbox), rv-certcheck (validez, revocación, genTime RFC 3161) y rv-avauth (horas de las cajas MP4/MOV, etiquetas de fecha de audio y vídeo). Las ejecuciones de RV Hub y RV Report se omiten (verifican o citan las otras ejecuciones). Su propia entrada es la carpeta del caso, no archivos de evidencia. |
| **Verificada antes de leer** | Una ejecución solo se lee si su log de auditoría encadenado por hash está intacto, terminó, el log del caso ancla su última entrada, existe un lector para la versión de su herramienta, y cada salida legible por máquina conserva el hash que registró su log de auditoría. Cualquier otra ejecución se **excluye** con su motivo (`RUN_NOT_VERIFIED`), nunca se lee en parte. |
| **Horas tal como están escritas, situadas en UTC** | Cada evento conserva la cadena original (`Tue, 10 Nov 2026 11:00:00 +0100`, `2026:11:10 10:00:00`) y su desfase. Una hora sin zona (EXIF sin OffsetTime, una línea `From ` de mbox) **nunca se convierte con una zona supuesta**: se sitúa como si fuera UTC, se marca y se cuenta (`ZONE_UNKNOWN_EVENTS`). Los informes agregan una zona de visualización: UTC, un desfase fijo, `America/Bogota` o `Europe/Paris` (CET/CEST incluidos). |
| **Señales entre fuentes** | `EXIF_AFTER_INTAKE`, `FILE_MODIFIED_AFTER_INTAKE`, `MAIL_DATE_AFTER_FIRST_HOP`, `PDF_REVISION_BEFORE_PREVIOUS`, `EVENT_IN_FUTURE`, `CLOCK_SKEW_SUSPECTED` (dos herramientas con un desfase constante, o retransmisiones fuera de orden en un mensaje), `RUN_NOT_VERIFIED`, `ZONE_UNKNOWN_EVENTS`, todas con una tolerancia de desfase de reloj (`--clock-skew`, 300 s). |
| **Timesketch** | `reports/timeline.jsonl`: una línea JSON por evento con `message`, `datetime`, `timestamp_desc` y cada campo de la cita (`rakvor_*`), lista para importar; sus hashes están en el log de auditoría. |
| **Cualquier tamaño** | Por encima de 250 000 eventos en memoria, los eventos se ordenan en disco (ordenación por mezcla externa); el visor de la GUI indexa `timeline.jsonl` y solo lee las filas que muestra. |
| **Auditable** | Su propia ejecución vive en el caso (`runs/rv-timeline/<RUN-ID>/`): `audit.jsonl` encadenado por hash, `hashes.csv` de cada archivo del caso que leyó, sello de tiempo RFC 3161, PDF firmados, un formato de custodia por elemento (Colombia / Francia) y un log de revisión de lo que el perito consultó en la GUI. `verify-log` y `verify-case` lo vuelven a comprobar todo. |
| **Dos interfaces** | `rv-timeline` (línea de comandos) y `rv-timeline-gui` (aplicación de escritorio para Windows 10/11 con un visor de cronología virtualizado). Mismo motor, mismos resultados. |

## Instalación

**Windows 10/11**: desde la página [Releases](https://github.com/Panacota96/rv-timeline/releases), cuando se publique
una versión:

- `rv-timeline-<version>-windows-x64-setup.exe`: instalador (por usuario, acceso en el menú Inicio, CLI en el PATH), o
- `rv-timeline-<version>-windows-x64.zip`: portable; se descomprime y se ejecuta, no se instala nada.

Compruebe la descarga antes de usarla ([docs/installation.es.md](docs/installation.es.md), [SECURITY.md](SECURITY.md),
en inglés).

**Desde el código fuente** (cadena de herramientas Rust fijada en `rust-toolchain.toml`):

```bash
cargo build --release
# binarios: target/release/rv-timeline y target/release/rv-timeline-gui
```

## Inicio rápido

La cronología llega al final de un caso: rv-hashinv registra la evidencia, las herramientas de análisis la examinan y
luego rv-timeline reúne sus resultados ([docs/usage.es.md](docs/usage.es.md)).

```powershell
# Compruebe la compilación: cada algoritmo de hash contra vectores de prueba publicados
rv-timeline self-test

# Construir la cronología de una carpeta de caso, con la hora local de Colombia junto a UTC e informes en español
rv-timeline build --case-dir E:\CASE-014 --display-zone America/Bogota --lang es --actor "Ana Ruiz"

# Solo correo e imágenes, una semana (ventana UTC)
rv-timeline build --case-dir E:\CASE-014 --tool rv-mailauth,rv-imgauth --from 2026-11-01T00:00:00Z --to 2026-11-08T00:00:00Z

# Demostrar más tarde que nada se alteró: el log de auditoría de la ejecución, luego el caso completo
rv-timeline verify-log E:\CASE-014\runs\rv-timeline\<RUN-ID>\logs
rv-timeline verify-case E:\CASE-014

# Pruébela con el caso de muestra (se construye una copia, el caso versionado nunca cambia)
sh examples/sample/run.sh target/release/rv-timeline
```

La aplicación de escritorio: inicie **RV Timeline**, elija la carpeta del caso, pulse **Construir la cronología** y
luego **Abrir la vista de cronología** ([docs/usage-gui.es.md](docs/usage-gui.es.md)). RV Hub la abre sobre un caso con
`rv-timeline-gui.exe --case-dir <CASE>`. Importación en Timesketch: suba
`<CASE>/runs/rv-timeline/<RUN-ID>/reports/timeline.jsonl`.

Las tareas habituales, paso a paso: [docs/quick-guide.es.md](docs/quick-guide.es.md).
Cada opción, ejemplo y código de salida: [docs/usage-cli.md](docs/usage-cli.md) (generado a partir de `--help`, en
inglés).

## Salidas

```mermaid
flowchart TB
    RUN["&lt;CASE&gt;/runs/rv-timeline/&lt;RUN-ID&gt;/"] --> LOGS["logs/"]
    RUN --> REP["reports/"]
    LOGS --> L1["audit.jsonl (+ audit.log) — acciones encadenadas"]
    LOGS --> L2["hashes.csv — archivos del caso leídos, hasheados"]
    LOGS --> L3["environment.json · timestamp-N.tsr"]
    LOGS --> L4["review.jsonl — consultas en la GUI tras la ejecución"]
    REP --> TL["timeline.jsonl — cada evento (Timesketch)"]
    REP --> R1["statistics.json / .LANG.html / .LANG.pdf<br/>ejecuciones, eventos por herramienta y tipo, señales"]
    REP --> IT["items/NNNNN-name/"]
    IT --> T["technical · summary · custody<br/>.json / .LANG.html / .LANG.pdf"]
    CASE["&lt;CASE&gt;/case-log.jsonl"] -.-> RUN
```

Nada más cambia en la carpeta del caso: la evidencia y las ejecuciones de las otras herramientas solo se leen.

| Código de salida (`build`) | Significado |
| :-: | --- |
| 0 | Cronología construida; cada ejecución verificada y ninguna señal de severidad media o alta |
| 1 | Error de ejecución (log del caso bloqueado por otra herramienta, salida no escribible, certificado de firma ilegible) |
| 2 | Error de uso (opción o herramienta desconocida, más de dos algoritmos de hash, zona de visualización desconocida, `--from`/`--to` no RFC 3339 o invertidos, `--max-events 0`, carpeta que no es de caso, `--case` de otro caso) |
| 3 | Cronología construida con al menos una ejecución excluida, o al menos una señal de severidad media o alta que revisar; o la carpeta del caso no pasa la verificación (no se escribe nada en ella) |
| 130 | Cancelado con Ctrl+C (informes parciales escritos, cancelación auditada) |

Cada señal, su severidad y su texto: [docs/reports.md](docs/reports.md#signals-catalogue) (en inglés).

## Límites

- **Señales, no veredictos.** Una cronología sin señales no demuestra que las horas sean ciertas; muestra que las
  fuentes leídas coinciden dentro de la tolerancia. Una señal no dice quién cambió qué.
- **Solo lo que registraron las herramientas.** En esta versión las fuentes son las salidas auditadas de las otras
  herramientas Rakvor; una hora que ninguna herramienta extrajo (logs del sistema operativo, otros dispositivos, horas
  de creación del sistema de archivos) no está en la cronología.
- **Relojes y zonas.** Cada fuente depende del reloj y de la zona configurada en el dispositivo que la escribió. Las
  horas sin zona pueden estar desplazadas hasta 14 horas respecto de donde se sitúan; nunca se adivinan.
- **Versiones de los lectores.** Cada lector admite estas versiones de salida de su herramienta
  (`rv-hashinv 0.4.x`–`0.7.x`, `rv-pdfauth 0.4.x`–`0.6.x`, `rv-imgauth 0.3.x`–`0.5.x`, `rv-rsmf 0.3.x`–`0.5.x`,
  `rv-mailauth 0.2.x`–`0.4.x`, `rv-certcheck 0.2.x`–`0.4.x`, `rv-avauth 0.2.x`–`0.4.x`); las ejecuciones de otras
  versiones se excluyen y se listan, nunca se adivinan.
- **Análisis derivado.** La cronología es tan fiable como la validación propia de cada herramienta; vuelve a comprobar
  sus registros, no su análisis.

La lista completa, con responsables y remedios: [docs/admissibility.md](docs/admissibility.md#consolidated-gap-list)
(en inglés).

## Documentación

| Página | Para |
| --- | --- |
| [docs/quick-guide.es.md](docs/quick-guide.es.md) | Las cinco tareas habituales (build, acotar la cronología, verify-log, verify-case, timestamp), cada botón de la GUI, códigos de salida |
| [docs/usage.es.md](docs/usage.es.md) | Caso completo: recepción con RV HashInv, las herramientas de análisis, `rv-timeline build`, lectura de las salidas, Timesketch, RV Hub, solución de problemas |
| [docs/usage-gui.es.md](docs/usage-gui.es.md) | La aplicación de escritorio y el visor de la cronología |
| [docs/usage-cli.md](docs/usage-cli.md) | Cada comando y opción (generado desde `--help`, en inglés) |
| [docs/installation.es.md](docs/installation.es.md) | Instalar y verificar una versión, compilar desde el código fuente para auditores |
| [docs/theory.md](docs/theory.md) | Por qué una sola cronología, qué significa "verificada antes de leer", por qué las horas no coinciden (parte A); modelo de eventos, verificación, zonas, orden, reglas de las señales, correspondencia con Timesketch (parte B) (en inglés) |
| [docs/reports.md](docs/reports.md) | Catálogo de señales, tipos de evento por herramienta, campos de `timeline.jsonl`, informes, `hashes.csv`, `review.jsonl` (en inglés) |
| [docs/admissibility.md](docs/admissibility.md) | Requisitos de Colombia, Francia/UE, ISO/IEC y EE. UU./Reino Unido frente a la herramienta, brechas, lista de control del perito (**borrador pendiente de revisión por un abogado**; en inglés) |
| [docs/contracts.md](docs/contracts.md) | Los formatos que comparten todas las herramientas Rakvor: quién escribe cada archivo, quién lo lee y las reglas para ambos (en inglés) |
| [docs/case-folder.md](docs/case-folder.md) | Qué lee rv-timeline en una carpeta de caso y el único lugar donde escribe (en inglés) |
| [docs/forensic-audit.md](docs/forensic-audit.md) | Pista de auditoría, cadena de hashes, sellos de tiempo, informes firmados, acciones registradas (en inglés) |
| [docs/architecture.md](docs/architecture.md) | Cómo encajan los lectores, el motor, la CLI y la GUI (en inglés) |
| [docs/development.md](docs/development.md) | Compilación, pruebas, lectores y cómo agregar uno, el caso de muestra, CI/CD, publicación (en inglés) |
| [docs/HANDOFF.md](docs/HANDOFF.md) | Estado, estructura, comandos de cada día, decisiones, trabajo pendiente (en inglés) |
| [docs/adr/](docs/adr/) | Decisiones de arquitectura (lenguaje, verificación del sello de tiempo, avisos de seguridad, diseño de la cronología; en inglés) |

El README, la guía rápida, la guía de uso, la guía de la aplicación de escritorio y la guía de instalación existen
también en español (`.es.md`) y en francés (`.fr.md`); las páginas en inglés son la referencia.

## Estructura del proyecto

```text
rv-timeline/
├── src/
│   ├── core/      motor: readers/ (uno por herramienta), engine.rs (orden, señales, Timesketch), model.rs (modelo de datos fijado),
│   │              run.rs (flujo), auditoría, carpeta del caso, informes, confianza (compartido)
│   ├── cli/       línea de comandos rv-timeline (clap): build, verify-log, verify-case, timestamp, self-test, describe
│   └── gui/       aplicación de escritorio rv-timeline-gui (egui); state.rs y viewer.rs contienen las reglas comprobables
├── templates/     plantillas HTML de los informes + CSS
├── i18n/          textos de los informes y de la GUI: en.json, es.json, fr.json
├── schemas/       esquemas JSON de los informes, de la carpeta del caso y de la salida de describe
├── docs/          documentación (los diagramas Mermaid se muestran en GitHub)
├── scripts/       comprobaciones de la documentación (las traducciones mantienen la forma de las páginas en inglés)
├── tests/         generador del caso de muestra, verificadores en Python, caso de referencia, fixtures de TSA
├── examples/      el caso de muestra escrito por las seis herramientas, copias alteradas, cronología esperada, scripts
├── packaging/     instalador de Windows (Inno Setup)
└── .github/       flujos de CI y de publicación
```

## Contribuir, seguridad, licencia

- Cómo contribuir: [CONTRIBUTING.md](CONTRIBUTING.md) · Cambios: [CHANGELOG.md](CHANGELOG.md)
- Reportar una vulnerabilidad de forma privada: [SECURITY.md](SECURITY.md)
- Licencia: ver [Licencia](#licencia). Avisos de terceros: [NOTICE](NOTICE).

## Licencia

Código disponible, uso no comercial: [PolyForm Noncommercial 1.0.0](LICENSE). Cualquiera puede usar, estudiar,
modificar y compartir RV Timeline con fines no comerciales. Se exige el crédito en todo uso: "RV Timeline by Rakvor", y
conservar la línea `Required Notice:` de [LICENSE](LICENSE). El uso comercial (venderla, servicios pagos, uso en el
trabajo remunerado de una empresa con fines de lucro) requiere una licencia escrita de Rakvor: ver
[COMMERCIAL.md](COMMERCIAL.md). Rakvor conserva todos los derechos comerciales como titular de los derechos de autor.
Los textos de licencia de Rakvor ([COMMERCIAL.md](COMMERCIAL.md), [NOTICE](NOTICE), esta sección) son borradores,
pendientes de verificación por un abogado (*to be verified*; Colombia, Francia), y no constituyen asesoría legal. Los
componentes de terceros conservan sus propias licencias: [NOTICE](NOTICE).
