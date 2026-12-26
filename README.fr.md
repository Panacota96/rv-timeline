> La version de référence est la version anglaise ([README.md](README.md)) ; cette traduction la suit.

<p align="center"><img src="assets/brand/rv-mark.png" width="96" alt="Logo RV de Rakvor"></p>

# RV Timeline

[English](README.md) · [Español](README.es.md) · **Français**

<!-- forge:description -->
**Super-chronologie de l'affaire.** Construit une chronologie citée d'une affaire Rakvor à partir des sorties auditées des six autres outils (réception et heures des fichiers, dates et révisions des PDF, heures EXIF/XMP/PNG, messages de discussion, dates et relais des courriels, validité des certificats et heures RFC 3161), en vérifiant chaque exécution avant de la lire, et l'écrit pour Timesketch.
<!-- /forge:description -->

[![CI](https://github.com/Panacota96/rv-timeline/actions/workflows/ci.yml/badge.svg)](https://github.com/Panacota96/rv-timeline/actions/workflows/ci.yml)
![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-6B00FF)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)

RV Timeline réunit en **une chronologie** ce que les autres outils Rakvor ont déjà établi sur les éléments d'une
affaire : chaque valeur d'heure qu'ils ont écrite, en UTC, avec la formulation propre à la source, chaque événement
citant l'exécution de l'outil, le fichier de sortie, son SHA-256 et l'endroit dans ce fichier. Il n'ouvre jamais les
éléments eux-mêmes, et il ne lit l'exécution d'un outil qu'après avoir vérifié que sa propre trace est intacte. Là où
les sources ne s'accordent pas dans le temps, il signale des **signaux** (une date EXIF postérieure à la réception, un
Date de courriel postérieur à son premier relais, une révision de PDF datée avant la précédente, …), jamais un
verdict : chaque signal dit ce qu'il montre **et ce qu'il ne prouve pas**.

![Fenêtre principale après la construction de la chronologie de l'affaire d'exemple](docs/images/gui-main.png)

```mermaid
flowchart LR
    C[("Dossier de l'affaire<br/>case.json · case-log.jsonl<br/>evidence/registry.json")] --> D["Découvrir les exécutions<br/>runs/&lt;tool&gt;/&lt;RUN-ID&gt;"]
    D --> V{"Vérifier chaque exécution<br/>chaîne d'audit · terminée ·<br/>ancre du journal de l'affaire · empreintes des sorties"}
    V -- "échec" --> X["exclue<br/>RUN_NOT_VERIFIED"]
    V -- "ok" --> R["Lecteur par outil<br/>rv-hashinv · rv-pdfauth · rv-imgauth<br/>rv-rsmf · rv-mailauth · rv-certcheck · rv-avauth"]
    R --> E["Événements en UTC<br/>formulation d'origine + citation"]
    E --> S["Ordre (utc, id)<br/>signaux entre sources"]
    S --> O[["timeline.jsonl (Timesketch)<br/>rapports par élément + statistiques"]]
    S -.-> L[("Journal d'audit<br/>chaîné par empreintes, horodaté")]
```

## Sommaire

- [Ce qu'il fait](#ce-quil-fait)
- [Installation](#installation)
- [Démarrage rapide](#démarrage-rapide)
- [Sorties](#sorties)
- [Limites](#limites)
- [Documentation](#documentation)
- [Organisation du projet](#organisation-du-projet)
- [Contribuer, sécurité, licence](#contribuer-sécurité-licence)
- [Licence](#licence)

## Ce qu'il fait

| | |
| --- | --- |
| **Une chronologie par affaire** | Lit les exécutions de rv-hashinv (réception, heures du système de fichiers), rv-pdfauth (dates Info, signatures, révisions), rv-imgauth (heures EXIF, XMP, PNG, GPS), rv-rsmf (événements de discussion), rv-mailauth (Date, sauts Received, pièces jointes, lignes de mbox), rv-certcheck (validité, révocation, genTime RFC 3161) et rv-avauth (heures des boîtes MP4/MOV, balises de date audio et vidéo). Les exécutions de RV Hub et RV Report sont ignorées (elles vérifient ou citent les autres exécutions). Son entrée est le dossier de l'affaire, pas des fichiers d'éléments. |
| **Vérifiée avant d'être lue** | Une exécution n'est lue que si son journal d'audit chaîné est intact, qu'elle est terminée, que le journal de l'affaire ancre sa dernière entrée, qu'un lecteur existe pour la version de son outil, et que chaque sortie lisible par machine a toujours l'empreinte consignée par son journal d'audit. Toute autre exécution est **exclue** avec sa raison (`RUN_NOT_VERIFIED`), jamais lue en partie. |
| **Heures telles qu'écrites, placées en UTC** | Chaque événement garde la chaîne d'origine (`Tue, 10 Nov 2026 11:00:00 +0100`, `2026:11:10 10:00:00`) et son décalage. Une heure sans fuseau (EXIF sans OffsetTime, une ligne `From ` de mbox) n'est **jamais convertie avec un fuseau deviné** : elle est placée comme si elle était en UTC, signalée et comptée (`ZONE_UNKNOWN_EVENTS`). Les rapports ajoutent un fuseau d'affichage : UTC, un décalage fixe, `America/Bogota` ou `Europe/Paris` (CET/CEST intégrés). |
| **Signaux entre sources** | `EXIF_AFTER_INTAKE`, `FILE_MODIFIED_AFTER_INTAKE`, `MAIL_DATE_AFTER_FIRST_HOP`, `PDF_REVISION_BEFORE_PREVIOUS`, `EVENT_IN_FUTURE`, `CLOCK_SKEW_SUSPECTED` (deux outils décalés d'un écart constant, ou des relais hors d'ordre dans un message), `RUN_NOT_VERIFIED`, `ZONE_UNKNOWN_EVENTS`, tous avec une tolérance de décalage d'horloge (`--clock-skew`, 300 s). |
| **Timesketch** | `reports/timeline.jsonl` : une ligne JSON par événement avec `message`, `datetime`, `timestamp_desc` et chaque champ de la citation (`rakvor_*`), prête à l'import ; ses empreintes sont dans le journal d'audit. |
| **Toute taille** | Au-delà de 250 000 événements en mémoire, les événements sont triés sur disque (tri par fusion externe) ; la visionneuse de la GUI indexe `timeline.jsonl` et ne lit que les lignes qu'elle affiche. |
| **Auditable** | Sa propre exécution vit dans l'affaire (`runs/rv-timeline/<RUN-ID>/`) : `audit.jsonl` chaîné, `hashes.csv` de chaque fichier de l'affaire lu, horodatage RFC 3161, PDF signés, une fiche de traçabilité par élément (Colombie / France), et un journal de consultation de ce que l'expert a regardé dans la GUI. `verify-log` et `verify-case` revérifient tout. |
| **Deux interfaces** | `rv-timeline` (ligne de commande) et `rv-timeline-gui` (application de bureau Windows 10/11 avec une visionneuse de chronologie virtualisée). Même moteur, mêmes résultats. |

## Installation

**Windows 10/11** : depuis la page [Releases](https://github.com/Panacota96/rv-timeline/releases), une fois une version
publiée :

- `rv-timeline-<version>-windows-x64-setup.exe` : programme d'installation (par utilisateur, raccourci dans le menu Démarrer, CLI dans le PATH), ou
- `rv-timeline-<version>-windows-x64.zip` : version portable ; on décompresse et on lance, rien n'est installé.

Vérifiez le téléchargement avant usage ([docs/installation.fr.md](docs/installation.fr.md), [SECURITY.md](SECURITY.md),
en anglais).

**À partir des sources** (chaîne d'outils Rust fixée dans `rust-toolchain.toml`) :

```bash
cargo build --release
# binaires : target/release/rv-timeline et target/release/rv-timeline-gui
```

## Démarrage rapide

La chronologie arrive en dernier dans une affaire : rv-hashinv enregistre les éléments, les outils d'analyse les
examinent, puis rv-timeline réunit leurs résultats ([docs/usage.fr.md](docs/usage.fr.md)).

```powershell
# Vérifier la compilation : chaque algorithme d'empreinte avec des vecteurs de test publiés
rv-timeline self-test

# Construire la chronologie d'un dossier d'affaire, avec l'heure locale colombienne à côté d'UTC et des rapports en espagnol
rv-timeline build --case-dir E:\CASE-014 --display-zone America/Bogota --lang es --actor "Ana Ruiz"

# Seulement courriels et images, une semaine (fenêtre UTC)
rv-timeline build --case-dir E:\CASE-014 --tool rv-mailauth,rv-imgauth --from 2026-11-01T00:00:00Z --to 2026-11-08T00:00:00Z

# Prouver plus tard que rien n'a été altéré : le journal d'audit de l'exécution, puis toute l'affaire
rv-timeline verify-log E:\CASE-014\runs\rv-timeline\<RUN-ID>\logs
rv-timeline verify-case E:\CASE-014

# L'essayer sur l'affaire d'exemple (une copie est construite, l'affaire versionnée ne change jamais)
sh examples/sample/run.sh target/release/rv-timeline
```

L'application de bureau : lancez **RV Timeline**, choisissez le dossier de l'affaire, appuyez sur **Construire la
chronologie**, puis sur **Ouvrir la vue chronologique** ([docs/usage-gui.fr.md](docs/usage-gui.fr.md)). RV Hub l'ouvre
sur une affaire avec `rv-timeline-gui.exe --case-dir <CASE>`. Import dans Timesketch : téléversez
`<CASE>/runs/rv-timeline/<RUN-ID>/reports/timeline.jsonl`.

Les tâches courantes, étape par étape : [docs/quick-guide.fr.md](docs/quick-guide.fr.md).
Chaque option, exemple et code de sortie : [docs/usage-cli.md](docs/usage-cli.md) (généré à partir de `--help`, en
anglais).

## Sorties

```mermaid
flowchart TB
    RUN["&lt;CASE&gt;/runs/rv-timeline/&lt;RUN-ID&gt;/"] --> LOGS["logs/"]
    RUN --> REP["reports/"]
    LOGS --> L1["audit.jsonl (+ audit.log) — actions chaînées"]
    LOGS --> L2["hashes.csv — fichiers de l'affaire lus, hachés"]
    LOGS --> L3["environment.json · timestamp-N.tsr"]
    LOGS --> L4["review.jsonl — consultation dans la GUI après l'exécution"]
    REP --> TL["timeline.jsonl — chaque événement (Timesketch)"]
    REP --> R1["statistics.json / .LANG.html / .LANG.pdf<br/>exécutions, événements par outil et type, signaux"]
    REP --> IT["items/NNNNN-name/"]
    IT --> T["technical · summary · custody<br/>.json / .LANG.html / .LANG.pdf"]
    CASE["&lt;CASE&gt;/case-log.jsonl"] -.-> RUN
```

Rien d'autre ne change dans le dossier de l'affaire : les éléments et les exécutions des autres outils sont seulement
lus.

| Code de sortie (`build`) | Signification |
| :-: | --- |
| 0 | Chronologie construite ; chaque exécution vérifiée et aucun signal de gravité moyenne ou élevée |
| 1 | Erreur d'exécution (journal de l'affaire verrouillé par un autre outil, sortie non inscriptible, certificat de signature illisible) |
| 2 | Erreur d'utilisation (option ou outil inconnu, plus de deux algorithmes d'empreinte, fuseau d'affichage inconnu, `--from`/`--to` hors RFC 3339 ou inversés, `--max-events 0`, dossier qui n'est pas une affaire, `--case` d'une autre affaire) |
| 3 | Chronologie construite avec au moins une exécution exclue, ou au moins un signal de gravité moyenne ou élevée à examiner ; ou le dossier de l'affaire échoue à la vérification (rien n'y est écrit) |
| 130 | Annulé avec Ctrl+C (rapports partiels écrits, annulation auditée) |

Chaque signal, sa gravité et son libellé : [docs/reports.md](docs/reports.md#signals-catalogue) (en anglais).

## Limites

- **Des signaux, pas des verdicts.** Une chronologie sans signal ne prouve pas que les heures sont vraies ; elle
  montre que les sources lues s'accordent dans la tolérance. Un signal ne dit pas qui a changé quoi.
- **Seulement ce que les outils ont consigné.** Dans cette version, les sources sont les sorties auditées des autres
  outils Rakvor ; une heure qu'aucun outil n'a extraite (journaux du système, autres appareils, heures de création du
  système de fichiers) n'est pas dans la chronologie.
- **Horloges et fuseaux.** Chaque source dépend de l'horloge et du fuseau réglés sur l'appareil qui l'a écrite. Les
  heures sans fuseau peuvent être décalées jusqu'à 14 heures par rapport à leur place ; elles ne sont jamais devinées.
- **Versions des lecteurs.** Chaque lecteur prend en charge ces versions de sortie de son outil
  (`rv-hashinv 0.4.x`–`0.7.x`, `rv-pdfauth 0.4.x`–`0.6.x`, `rv-imgauth 0.3.x`–`0.5.x`, `rv-rsmf 0.3.x`–`0.5.x`,
  `rv-mailauth 0.2.x`–`0.4.x`, `rv-certcheck 0.2.x`–`0.4.x`, `rv-avauth 0.2.x`–`0.4.x`) ; les exécutions d'autres
  versions sont exclues et listées, jamais devinées.
- **Analyse dérivée.** La chronologie n'est fiable que dans la mesure de la validation propre à chaque outil ; elle
  revérifie leurs traces, pas leur analyse.

La liste complète, avec les responsables et les remèdes : [docs/admissibility.md](docs/admissibility.md#consolidated-gap-list)
(en anglais).

## Documentation

| Page | Pour |
| --- | --- |
| [docs/quick-guide.fr.md](docs/quick-guide.fr.md) | Les cinq tâches courantes (build, restreindre la chronologie, verify-log, verify-case, timestamp), chaque bouton de la GUI, codes de sortie |
| [docs/usage.fr.md](docs/usage.fr.md) | Affaire de bout en bout : réception avec RV HashInv, les outils d'analyse, `rv-timeline build`, lecture des sorties, Timesketch, RV Hub, dépannage |
| [docs/usage-gui.fr.md](docs/usage-gui.fr.md) | L'application de bureau et la visionneuse de la chronologie |
| [docs/usage-cli.md](docs/usage-cli.md) | Chaque commande et option (généré à partir de `--help`, en anglais) |
| [docs/installation.fr.md](docs/installation.fr.md) | Installer et vérifier une version, compiler à partir des sources pour les auditeurs |
| [docs/theory.md](docs/theory.md) | Pourquoi une seule chronologie, ce que signifie « vérifiée avant d'être lue », pourquoi les heures divergent (partie A) ; modèle d'événement, vérification, fuseaux, ordre, règles des signaux, correspondance Timesketch (partie B) (en anglais) |
| [docs/reports.md](docs/reports.md) | Catalogue des signaux, types d'événements par outil, champs de `timeline.jsonl`, rapports, `hashes.csv`, `review.jsonl` (en anglais) |
| [docs/admissibility.md](docs/admissibility.md) | Exigences de la Colombie, de la France/UE, de l'ISO/IEC et des États-Unis/Royaume-Uni rapportées à l'outil, écarts, liste de contrôle de l'expert (**brouillon en attente de la relecture d'un avocat** ; en anglais) |
| [docs/contracts.md](docs/contracts.md) | Les formats communs à tous les outils Rakvor : qui écrit chaque fichier, qui le lit et les règles pour les deux (en anglais) |
| [docs/case-folder.md](docs/case-folder.md) | Ce que rv-timeline lit dans un dossier d'affaire et le seul endroit où il écrit (en anglais) |
| [docs/forensic-audit.md](docs/forensic-audit.md) | Piste d'audit, chaîne d'empreintes, horodatages, rapports signés, actions consignées (en anglais) |
| [docs/architecture.md](docs/architecture.md) | Comment s'assemblent les lecteurs, le moteur, la CLI et la GUI (en anglais) |
| [docs/development.md](docs/development.md) | Compilation, tests, lecteurs et comment en ajouter un, l'affaire d'exemple, CI/CD, publication (en anglais) |
| [docs/HANDOFF.md](docs/HANDOFF.md) | État, organisation, commandes courantes, décisions, travail en cours (en anglais) |
| [docs/adr/](docs/adr/) | Décisions d'architecture (langage, vérification de l'horodatage, avis de sécurité, conception de la chronologie ; en anglais) |

Le README, le guide rapide, le guide d'utilisation, le guide de l'application de bureau et le guide d'installation
existent aussi en espagnol (`.es.md`) et en français (`.fr.md`) ; les pages en anglais font référence.

## Organisation du projet

```text
rv-timeline/
├── src/
│   ├── core/      moteur : readers/ (un par outil), engine.rs (ordre, signaux, Timesketch), model.rs (modèle de données figé),
│   │              run.rs (chaîne de traitement), audit, dossier de l'affaire, rapports, confiance (partagé)
│   ├── cli/       ligne de commande rv-timeline (clap) : build, verify-log, verify-case, timestamp, self-test, describe
│   └── gui/       application de bureau rv-timeline-gui (egui) ; state.rs et viewer.rs contiennent les règles testables
├── templates/     modèles HTML des rapports + CSS
├── i18n/          textes des rapports et de la GUI : en.json, es.json, fr.json
├── schemas/       schémas JSON des rapports, du dossier de l'affaire et de la sortie de describe
├── docs/          documentation (les diagrammes Mermaid s'affichent sur GitHub)
├── scripts/       contrôles de la documentation (les traductions gardent la forme des pages anglaises)
├── tests/         générateur de l'affaire d'exemple, vérificateurs Python, affaire de référence, fixtures de TSA
├── examples/      l'affaire d'exemple écrite par les six outils, copies altérées, chronologie attendue, scripts
├── packaging/     programme d'installation Windows (Inno Setup)
└── .github/       workflows de CI et de publication
```

## Contribuer, sécurité, licence

- Comment contribuer : [CONTRIBUTING.md](CONTRIBUTING.md) · Modifications : [CHANGELOG.md](CHANGELOG.md)
- Signaler une vulnérabilité en privé : [SECURITY.md](SECURITY.md)
- Licence : voir [Licence](#licence). Mentions des tiers : [NOTICE](NOTICE).

## Licence

Code source disponible, usage non commercial : [PolyForm Noncommercial 1.0.0](LICENSE). Toute personne peut
utiliser, étudier, modifier et partager RV Timeline à des fins non commerciales. La mention est obligatoire dans tout
usage : « RV Timeline by Rakvor », en conservant la ligne `Required Notice:` de [LICENSE](LICENSE). L'usage commercial
(la vendre, des services payants, l'usage dans le travail rémunéré d'une entreprise à but lucratif) nécessite une
licence écrite de Rakvor : voir [COMMERCIAL.md](COMMERCIAL.md). Rakvor conserve tous les droits commerciaux en tant
que titulaire du droit d'auteur. Les textes de licence de Rakvor ([COMMERCIAL.md](COMMERCIAL.md), [NOTICE](NOTICE),
cette section) sont des projets, à faire vérifier par un avocat (*to be verified* ; Colombie, France), et ne
constituent pas un avis juridique. Les composants tiers conservent leurs propres licences : [NOTICE](NOTICE).
