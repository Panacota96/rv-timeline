> La version de référence est la version anglaise ([quick-guide.md](quick-guide.md)) ; cette traduction la suit.

# Guide rapide

RV Timeline construit une chronologie d'un dossier d'affaire Rakvor à partir des exécutions des autres outils Rakvor
(rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-mailauth, rv-certcheck, rv-avauth). Il n'ouvre jamais les éléments :
il vérifie d'abord chaque exécution d'outil (chaîne d'audit intacte, exécution terminée, chaque sortie qu'il lit a
toujours l'empreinte du journal d'audit de l'exécution), lit les valeurs d'heure de chaque exécution vérifiée en UTC
avec la formulation d'origine de la source et une citation (exécution, fichier de sortie, son SHA-256, endroit dans le
fichier), les ordonne, et écrit `timeline.jsonl` pour Timesketch, un rapport par élément et un rapport de statistiques,
dans le dossier de l'affaire. Là où les sources ne s'accordent pas dans le temps, il signale des
**signaux, pas des verdicts** : chacun dit ce qu'il montre et ce qu'il ne prouve pas. Une chronologie sans signal ne
prouve pas que les heures sont vraies, et un signal ne montre pas qui a changé quoi ; les horloges peuvent se tromper.
Une exécution qui échoue à la vérification est exclue, jamais lue en partie. Cette page couvre les cinq tâches
courantes. Le guide complet est [usage.fr.md](usage.fr.md), et chaque option figure dans [usage-cli.md](usage-cli.md)
(en anglais).

```mermaid
flowchart LR
    C[("Dossier de l'affaire<br/>exécutions des autres outils")] --> B["1 · build"]
    C --> N["2 · build --tool / --from / --to"]
    B --> R[("runs/rv-timeline/RUN-ID<br/>logs + reports + timeline.jsonl")]
    N --> R
    R --> VL["3 · verify-log"]
    C --> VC["4 · verify-case"]
    R -. "construction hors ligne" .-> TS["5 · timestamp"]
    TS --> VL
    R --> K[/"Import dans Timesketch"/]
```

## Deux façons de l'utiliser

| Mode | Programme | Quand l'utiliser |
| --- | --- | --- |
| Application de bureau (GUI) | `rv-timeline-gui.exe` (menu Démarrer : *RV Timeline*) | Windows 10/11. Vous choisissez le dossier de l'affaire et les réglages, appuyez sur **Construire la chronologie**, puis sur **Ouvrir la vue chronologique** pour parcourir les événements et les signaux. |
| Ligne de commande (CLI) | `rv-timeline.exe` | Scripts, lots et les commandes de vérification (`verify-log`, `verify-case`, `timestamp`). |

Les deux utilisent le même moteur. Avec la même affaire et les mêmes réglages, elles écrivent le même `timeline.jsonl`
(même SHA-256) et les mêmes signaux.

## Application de bureau : ce que fait chaque bouton

Rien n'est écrit sur le disque avant que vous appuyiez sur **Construire la chronologie**. Chaque changement fait avant
est gardé en mémoire, puis écrit dans le journal d'audit de la construction comme une entrée `ui_*` quand la
construction démarre. Ce que vous faites dans la vue chronologique après la construction est écrit dans le journal de
consultation de la construction (`review.jsonl`).

| Bouton ou case | Ce qu'il fait | Ce qu'il écrit |
| --- | --- | --- |
| **Parcourir…** à côté de **Dossier de l'affaire** (ou glissez le dossier sur la fenêtre) | Choisit le dossier de l'affaire. Il est ouvert et vérifié aussitôt ; la ligne en dessous affiche la référence de l'affaire, les éléments enregistrés et le dossier de sortie `<case>/runs/rv-timeline/<RUN-ID>`. | `ui_case_dir_changed` |
| **Ouvrir la dernière chronologie de cette affaire** | Ouvre la construction terminée la plus récente de cette affaire sans reconstruire. | Rien tant que la vue n'est pas ouverte |
| **Fuseau d'affichage** | UTC (par défaut), America/Bogota, Europe/Paris, ou un décalage fixe saisi comme `-05:00`. Ajoute seulement une colonne d'heure locale : les événements sont toujours ordonnés par UTC. | `ui_display_zone_changed` |
| Cases des outils (**Outils lus**) | Une case par outil (rv-hashinv … rv-avauth) ; au moins une reste cochée. | `ui_tools_filter_changed` |
| **Du (UTC)** et **Au (UTC)** (champs de texte) | Seulement les événements de cette fenêtre (`YYYY-MM-DD [HH:MM:SS]`). | `ui_window_changed` |
| **Décalage d'horloge toléré (s)** et **Nombre maximal d'événements** (champs de texte) | La tolérance avant que l'ordre de deux sources devienne un signal (par défaut 300 s) et la limite d'événements (par défaut 5000000). | `ui_clock_skew_changed`, `ui_max_events_changed` |
| **Écrire timeline.jsonl (import Timesketch)** | Coché par défaut. Écrit le fichier Timesketch (et permet à la vue chronologique de lister les événements). | `ui_timesketch_changed` |
| **Langue des rapports** et **Expert** | English, Español, Français, ou les trois ; le nom de l'expert (par défaut votre utilisateur Windows). | `ui_language_changed` ; l'expert figure dans chaque entrée d'audit et chaque rapport |
| **Fiche de possession** | Affichée, non modifiable : la juridiction du dossier de l'affaire s'applique pour la fiche de traçabilité. | Rien |
| **Horodatage de confiance** (case et adresse) | Coché par défaut. Demande à l'autorité RFC 3161 de cette adresse d'horodater le journal d'audit. | `ui_timestamp_changed` |
| **Parcourir…** à côté de **Certificat de signature (.p12/.pfx)** | Choisit votre certificat. Chaque rapport PDF est alors signé avec lui. Saisissez le **Mot de passe du certificat** dans le champ en dessous. Le mot de passe est gardé en mémoire uniquement et n'est jamais journalisé. | `ui_signing_certificate_changed` (le chemin seulement) |
| **Construire la chronologie** | Démarre la construction avec les réglages affichés. | `ui_start_clicked`, puis toute la construction (voir [Où vont les sorties](#où-vont-les-sorties)) |
| **Annuler** | S'arrête après l'exécution en cours et écrit des rapports partiels. | `run_cancelled` |
| **Ouvrir le rapport** | Ouvre le rapport de statistiques (`statistics.<LANG>.html`) de la construction terminée. | Rien |
| **Ouvrir le dossier des journaux** | Ouvre le dossier des journaux de la construction. | Rien |
| **Ouvrir la vue chronologique** | Ouvre la visionneuse, après avoir contrôlé `statistics.json` et `timeline.jsonl` avec les empreintes du journal d'audit (affichée seulement s'ils correspondent). | `ui_timeline_viewed` (ou `ui_timeline_refused`) dans `review.jsonl` |
| **Retour** | Quitte la vue chronologique. | Rien |
| **UTC** / le fuseau d'affichage de la construction (à côté de *Heures d'abord en*) | Quelle heure vient en premier dans la liste des événements. | `ui_timeline_zone_toggled` dans `review.jsonl` |
| **Tous** et les valeurs des filtres **Outil**, **Élément de preuve**, **Type** et **Gravité** | N'affiche que les événements correspondants ; **Tous** retire ce filtre. | `ui_timeline_filter_changed` dans `review.jsonl` |
| **Appliquer** et **Effacer les filtres** | Applique la fenêtre Du / Au saisie dans la visionneuse, ou retire tous les filtres. | `ui_timeline_filter_changed` dans `review.jsonl` |
| Un signal (panneau de gauche) et un événement (liste) | Choisir un signal surligne ses événements ; choisir un événement affiche ses détails et sa citation en dessous. | `ui_signal_selected`, `ui_event_viewed` dans `review.jsonl` |
| **x** (détails de l'événement) | Ferme les détails de l'événement. | Rien |

Cet horodatage n'est qualifié au sens d'eIDAS que si l'adresse est celle d'un prestataire de
services de confiance qualifié (QTSP) inscrit sur une liste de confiance de l'UE ; l'adresse par défaut (DigiCert) ne
l'est pas.

Le sélecteur **Langue de l'interface** (en haut à droite) est journalisé comme `ui_interface_language_changed`. Quand
RV Hub ouvre l'application sur un dossier de l'affaire, le journal commence par `ui_case_dir_from_launcher`.

## Tâche 1 : Construire la chronologie d'une affaire

1. Vérifiez la version une fois sur ce PC : `rv-timeline self-test` doit afficher `PASS` pour chaque algorithme (code
   de sortie 0).
2. Assurez-vous que l'affaire est complète : rv-hashinv a enregistré les éléments et chaque outil d'analyse a terminé
   son exécution dans le dossier de l'affaire (une exécution non terminée est exclue).
3. Construisez la chronologie. Retirez `--no-timestamp` quand le PC peut joindre la TSA : la construction obtient
   alors aussi l'horodatage (`timestamp: ok …`).

   ```powershell
   rv-timeline build --case-dir case --display-zone America/Bogota --lang es --actor "Ana Ruiz" --no-timestamp
   ```

4. Lisez le résumé. Sur une copie de l'affaire d'exemple (`examples\sample\case`, écrite par six outils Rakvor sur des
   éléments synthétiques) dans `case`, hors ligne (`--no-timestamp`), la commande ci-dessus affiche :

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

5. Ouvrez le fichier `report:` : les exécutions examinées (avec la raison de toute exécution exclue), les signaux, puis
   les événements de chaque élément. Importez `timeline.jsonl` dans Timesketch, ou ouvrez-le dans l'application de
   bureau (**Ouvrir la vue chronologique**).

**Ce qu'elle écrit :** seulement dans le dossier de l'affaire : `runs/rv-timeline/<RUN-ID>/logs/` (journal d'audit,
`hashes.csv` de chaque fichier de l'affaire lu, `environment.json`), `runs/rv-timeline/<RUN-ID>/reports/`
(`timeline.jsonl`, rapport de statistiques et, par élément, un rapport technique, un résumé et une fiche de
traçabilité), et les entrées `run_started` et `run_finished` de la construction dans `case-log.jsonl`. Les éléments et
les exécutions des autres outils sont seulement lus.

**Comment lire le résultat :** `DONE` avec le code de sortie 0 signifie que chaque exécution a été vérifiée et
qu'aucun signal de gravité moyenne ou élevée n'a été levé. `DONE (to review: …)` avec le code de sortie 3 est un
résultat normal, pas une erreur : une exécution a été exclue (`excluded` supérieur à 0, la raison est listée), ou un
signal est à examiner (l'échantillon en contient). Chaque signal dit ce qu'il montre et ce qu'il ne prouve pas ;
[usage.fr.md](usage.fr.md#4-interpréter-chaque-signal) indique quoi vérifier d'abord. `zone unknown` compte les
événements dont la source n'avait pas de fuseau : ils sont placés comme s'ils étaient en UTC, jamais convertis. Le code
de sortie 3 avant toute lecture signifie que le dossier de l'affaire a échoué à la vérification : rien n'y a été écrit.

Options de la construction :

| Option | Ce qu'elle règle |
| --- | --- |
| `--case-dir` | Le dossier de l'affaire (celui qui contient `case.json`). Obligatoire. |
| `--case` (`-c`) | La référence de l'affaire : si elle est donnée, elle doit correspondre à `case.json`. |
| `--display-zone` | UTC (par défaut), un décalage fixe (`-05:00`), America/Bogota ou Europe/Paris : ajoute une colonne d'heure locale. |
| `--lang` (`-l`) | Langue(s) des rapports : en, es, fr (séparées par des virgules) ou all. |
| `--actor` (`-a`) | Nom de l'expert dans le journal d'audit et les rapports. |
| `--hash` (`-H`) | Un ou deux parmi md5, sha1, sha256, sha512, sha3-256, blake3 pour les fichiers que la construction écrit (par défaut sha256). |
| `--progress` (`-p`) | bar, jsonl (un événement JSON par ligne) ou none. |
| `--jurisdiction` (`-j`) | Consignée telle que demandée ; la juridiction propre à l'affaire (co ou fr) fixe la fiche de traçabilité. |
| `--out` (`-o`) | Acceptée et ignorée : toutes les sorties vont dans le dossier de l'affaire. |
| `--tsa-url` | Autorité RFC 3161 (par défaut `http://timestamp.digicert.com`). |
| `--no-timestamp` | Aucune demande d'horodatage (laboratoires hors ligne). |
| `--sign-cert` | Votre certificat `.p12`/`.pfx` : chaque rapport PDF est signé avec lui. |
| `--sign-pass-env` | La variable d'environnement qui contient son mot de passe (par défaut `RV_SIGN_PASSWORD`). |
| `--tool`, `--from`, `--to`, `--clock-skew`, `--max-events`, `--no-timesketch` | Restreignent la construction (Tâche 2). |

## Tâche 2 : Restreindre la chronologie

1. Choisissez ce qu'il faut garder : seulement certains outils (`--tool`), une fenêtre UTC (`--from` et `--to`,
   RFC 3339), une autre tolérance de décalage d'horloge (`--clock-skew`, secondes), une limite d'événements
   (`--max-events`), ou aucun fichier Timesketch (`--no-timesketch`).
2. Construisez avec ces options, par exemple seulement les courriels et les images de novembre 2026 :

   ```powershell
   rv-timeline build --case-dir case --tool rv-mailauth,rv-imgauth --from 2026-11-01T00:00:00Z --to 2026-11-30T00:00:00Z --clock-skew 120 --max-events 100000 --no-timestamp
   ```

3. Lisez le résumé : les autres exécutions sont listées comme ignorées, jamais écartées en silence :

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

**Ce qu'elle écrit :** une nouvelle construction sous `runs/rv-timeline/<RUN-ID>/`, comme pour la Tâche 1 ; ce qui a
été écarté (exécutions ignorées, événements hors de la fenêtre, une limite atteinte) figure dans son journal d'audit et
dans ses rapports.

**Comment lire le résultat :** les signaux sont calculés sur les événements gardés : une fenêtre qui écarte la
réception d'un élément retire aussi ses signaux de réception. Pour un rapport judiciaire, construisez une fois sur
toute l'affaire (Tâche 1) et restreignez dans la vue chronologique ou dans Timesketch ; gardez toute construction
restreinte avec ses options. Le code de sortie 2 signifie une erreur d'utilisation : un outil ou un fuseau d'affichage
inconnu, `--from`/`--to` hors RFC 3339 ou inversés, ou `--max-events 0`.

## Tâche 3 : Vérifier le journal d'audit d'une construction

1. Indiquez à `verify-log` le dossier des journaux de la construction (ou le `audit.jsonl` qu'il contient) :

   ```powershell
   rv-timeline verify-log case\runs\rv-timeline\20261127T100700Z-db4b06\logs
   ```

2. Lisez la sortie :

   ```text
   OK  67 entries, chain intact: case\runs\rv-timeline\20261127T100700Z-db4b06\logs\audit.jsonl
       truncation: the final entry #67 is anchored by the case log (run_finished)
       outputs: 237 verified of 237 recorded (sha256)
   ```

3. Si la construction est horodatée, ajoutez `--tsa-ca <racines de la TSA.pem>` pour vérifier aussi la chaîne de
   certificats de la TSA avec les certificats racines de la TSA elle-même.

**Ce qu'elle écrit :** rien. Elle lit seulement.

**Comment lire le résultat :** `OK` (code de sortie 0) signifie qu'aucune entrée n'a été modifiée, supprimée ni
réordonnée, que le journal se termine toujours par l'entrée consignée par le journal de l'affaire (ligne
`truncation`), que chaque jeton d'horodatage correspond, que le journal de consultation (consultation dans la GUI) est
intact, et que `timeline.jsonl`, chaque rapport, `hashes.csv` et `environment.json` ont toujours les empreintes
consignées par le journal. `BROKEN` (code de sortie 3) liste un problème par ligne. Le code de sortie 1 signifie que le
journal ou le fichier `--tsa-ca` ne peut pas être lu. La révocation du certificat de la TSA n'est jamais vérifiée.

## Tâche 4 : Vérifier toute l'affaire

1. Lancez `verify-case` sur le dossier de l'affaire ; ajoutez `--rehash` là où les éléments enregistrés sont
   accessibles (il relit chaque élément) :

   ```powershell
   rv-timeline verify-case case
   ```

2. Lisez la sortie (après les Tâches 1 et 2 : les sept exécutions d'outils de l'échantillon et les deux
   constructions) :

   ```text
   OK  case RV-SAMPLE-001: 21 case-log entries, 21 registered items, 9 runs verified: case
       outputs: 1081 verified of 1081 recorded by the runs' audit logs
       final case-log entry: #21 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

**Ce qu'elle écrit :** rien. Elle lit seulement.

**Comment lire le résultat :** `OK` (code de sortie 0) signifie que le journal de l'affaire, le registre, le journal
d'audit et le journal de consultation de chaque exécution (de chaque outil Rakvor) et chaque sortie consignée sont
intacts. Les avertissements (par exemple une exécution encore en cours, ou un élément inaccessible pour `--rehash`)
sont affichés mais ne font pas échouer le contrôle. Un dossier d'exécution que le journal de l'affaire n'annonce pas, ou une exécution terminée
dont la fin y manque, est aussi un problème. Les éléments enregistrés sur un chemin réseau sont nommés, pas ouverts,
sauf si vous ajoutez `--allow-network-paths` : ce chemin a été écrit par la personne qui a créé l'affaire. Ajoutez
`--tsa-ca <fichier de CA>` pour vérifier aussi qui a émis les horodatages ; sans lui, c'est un avertissement. `BROKEN` (code de sortie 3) liste chaque contrôle en échec. Le code
de sortie 1 signifie que le dossier n'est pas un dossier d'affaire (pas de `case.json`).

## Tâche 5 : Ajouter l'horodatage après un travail hors ligne

1. Hors ligne, construisez comme d'habitude, ou avec `--no-timestamp` (ou `RV_NO_TIMESTAMP=1`) pour qu'aucune demande
   ne soit envoyée. Sans `--no-timestamp`, le résumé affiche `timestamp: pending`.

   ```powershell
   rv-timeline build --case-dir case --no-timestamp
   ```

2. Une fois le réseau revenu, horodatez le dossier des journaux de la construction :

   ```powershell
   rv-timeline timestamp case\runs\rv-timeline\20261127T100728Z-0a302a\logs
   ```

3. Lisez le résultat : `OK  timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69`.
   Utilisez `--tsa-url` pour choisir une autre autorité, et `--actor` pour nommer l'expert dans la nouvelle entrée
   d'audit.
4. Faites la Tâche 3 sur le même dossier. Elle affiche maintenant la ligne d'horodatage et `TSA signature valid` :

   ```text
   OK  70 entries, chain intact: case\runs\rv-timeline\20261127T100728Z-0a302a\logs\audit.jsonl
       timestamp 2026-11-27T10:07:30Z by http://timestamp.digicert.com covers entry #69: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #69 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       outputs: 237 verified of 238 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00069.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Ce qu'elle écrit :** `timestamp-<SEQ>.tsr` (le jeton RFC 3161) et `timestamp-<SEQ>.json` dans le dossier des
journaux, et l'entrée `timestamp_obtained` dans `audit.jsonl`.

**Comment lire le résultat :** le code de sortie 0 signifie que l'horodatage a été obtenu et journalisé. Le code de
sortie 1 signifie que l'autorité n'a pas pu être jointe ; rien n'a changé, réessayez plus tard. Le code de sortie 3
signifie que le journal manque ou est rompu ; aucun horodatage n'est ajouté à un journal dont la chaîne est rompue. L'horodatage prouve
quand le journal existait, pas que les heures de la chronologie sont vraies.

## Autres commandes

| Commande | Ce qu'elle fait |
| --- | --- |
| `rv-timeline self-test` | Vérifie chaque algorithme d'empreinte avec des valeurs de test publiées. |
| `rv-timeline update-check` | Indique si une version plus récente est publiée. Elle ne fait que prévenir : rien n'est téléchargé. `RV_NO_UPDATE_CHECK=1` la désactive. |
| `rv-timeline describe --json` | Affiche la description de l'outil pour RV Hub. Elle ne lit et n'écrit rien. |

## Codes de sortie

| Code | Signification | Renvoyé par |
| --- | --- | --- |
| 0 | `build` : chaque exécution vérifiée et aucun signal de gravité moyenne ou élevée ; commandes de vérification : tout ce qui est vérifié est intact. | toutes les commandes |
| 1 | Erreur d'exécution : journal de l'affaire verrouillé par un autre outil, sortie non inscriptible, certificat de signature illisible, TSA injoignable (`timestamp` seulement ; `build` affiche `timestamp: pending` et continue), dossier qui n'est pas une affaire (`verify-case`), autotest en échec, ou vérification des mises à jour impossible. | `build`, `verify-log`, `verify-case`, `timestamp`, `self-test`, `update-check` |
| 2 | Erreur d'utilisation : option, outil ou fuseau d'affichage inconnu, plus de deux algorithmes, `--from`/`--to` hors RFC 3339 ou inversés, `--max-events 0`, un dossier qui n'est pas une affaire, `--case` d'une autre affaire. | toutes les commandes (option inconnue) ; `build` |
| 3 | `build` : au moins une exécution exclue ou un signal de gravité moyenne ou élevée, ou le dossier de l'affaire échoue à la vérification (rien n'est écrit) ; un journal rompu, un contrôle de l'affaire en échec ou (pour `update-check`) une version plus récente. | `build`, `verify-log`, `verify-case`, `timestamp`, `update-check` |
| 130 | Annulé avec Ctrl+C : des rapports partiels sont écrits et l'annulation figure dans le journal d'audit. | `build` |

## Où vont les sorties

```mermaid
flowchart TB
    CASE["--case-dir AFFAIRE"] --> RUN["runs/rv-timeline/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-SEQ.tsr/.json · review.jsonl"]
    RUN --> R["reports/<br/>timeline.jsonl · statistics.json/.LANG.html/.LANG.pdf"]
    R --> I["items/NNNNN-nom/<br/>technical · summary · custody"]
    CASE --> CJ["case-log.jsonl<br/>run_started · run_finished"]
    CASE -. "lecture seule" .-> O["runs/&lt;autres outils&gt;/ · evidence/"]
```

Toutes les sorties vont dans le dossier de l'affaire, sous `<CASE>/runs/rv-timeline/<RUN-ID>/` ; `--out` est accepté et
ignoré. Gardez tout le dossier de l'affaire : le dossier des journaux de la construction est la preuve de ce qui a été
lu et fait.

## Aide intégrée

Utilisez **Mode d'emploi** dans la barre du haut. **Fermer** ou Échap ferme le panneau. **Ouvrir le guide** ouvre ce guide.

L'aide s'ouvre sur l'écran actuel. Passez de la création à l'examen dans le panneau. Les actions d'aide rejoignent le journal d'audit de la prochaine exécution.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Créer une chronologie

Comparez les heures des exécutions enregistrées sans ouvrir les éléments de preuve.

1. Choisissez le dossier de l'affaire. Vérifiez l'identifiant de l'affaire et le nombre d'éléments enregistrés.
2. Choisissez les outils et un intervalle UTC. Quittez les champs horaires et numériques pour appliquer la saisie. Les heures et nombres invalides conservent les réglages précédents.
3. Vérifiez les réglages des rapports et de confiance, créez la chronologie puis examinez les exclusions et les limites avant d'interpréter les signaux.
4. Seules les exécutions compatibles qui passent les contrôles de chaîne d'audit, de fin d'exécution et d'empreintes des fichiers d'entrée fournissent des événements.

| Champ (tel qu'affiché) | Ce qu'il signifie | Obligatoire ? | Quoi saisir | Invalide si |
| --- | --- | --- | --- | --- |
| **Langue de l'interface** | Change la langue de l'interface et de l'aide indépendamment des rapports. | Facultatif (par défaut : English) | English, Español, Français | - |
| **Dossier de l'affaire** | Contient les exécutions enregistrées et accueille la nouvelle. | Obligatoire | Saisissez le chemin ou déposez le dossier contenant case.json. | Vide ou impossible d'ouvrir et de vérifier l'affaire. |
| **Parcourir…** | Ouvre le sélecteur Windows de dossier d'affaire. | Bouton | Choisissez le dossier contenant case.json. | - |
| **Ouvrir la dernière chronologie de cette affaire** | Charge les résultats du dernier dossier d'exécution par ordre de nom contenant logs/audit.jsonl. | Bouton | Utilisez ce bouton si une exécution antérieure apparaît. | Exécution inachevée, chaîne invalide ou échec de vérification des fichiers. |
| **Fuseau d'affichage** | Définit l'heure locale affichée avec UTC sans changer l'ordre des événements. | Facultatif (par défaut : UTC) | UTC, America/Bogota, Europe/Paris | - |
| **ou un décalage fixe, p. ex. -05:00** | Remplace le fuseau d'affichage si la saisie est acceptée. | Facultatif (par défaut : Vide) | Saisissez un décalage fixe comme -05:00. Effacer le texte conserve le fuseau. | Fuseau inconnu ou décalage hors de la plage de -14:00 à +14:00. |
| **rv-hashinv** | Inclut les exécutions compatibles de rv-hashinv qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-pdfauth** | Inclut les exécutions compatibles de rv-pdfauth qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-imgauth** | Inclut les exécutions compatibles de rv-imgauth qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-rsmf** | Inclut les exécutions compatibles de rv-rsmf qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-mailauth** | Inclut les exécutions compatibles de rv-mailauth qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-certcheck** | Inclut les exécutions compatibles de rv-certcheck qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **rv-avauth** | Inclut les exécutions compatibles de rv-avauth qui passent les contrôles de source. | Facultatif (par défaut : Activé) | Décochez pour exclure cet outil. | Impossible de décocher le dernier outil sélectionné. |
| **Du (UTC)** | Début UTC inclus. Une date seule commence à 00:00:00. | Facultatif (par défaut : Vide) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Heure invalide ou début après la fin. |
| **Au (UTC)** | Fin UTC incluse. Une date seule se termine à 23:59:59. | Facultatif (par défaut : Vide) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Heure invalide ou fin avant le début. |
| **Décalage d'horloge toléré (s)** | Tolérance des écarts d'horloge entre sources. Un fuseau inconnu peut l'élargir. | Facultatif (par défaut : 300) | Secondes entières de 0 à 604800. | Entier hors limites ou saisie non entière. |
| **Nombre maximal d'événements** | Limite les événements gardés après le filtre horaire. Vérifiez dans le rapport si la couverture est partielle. | Facultatif (par défaut : 5000000) | Entier positif. Espaces, virgules et traits de soulignement ignorés. | Zéro ou entier non signé de 64 bits invalide. |
| **Écrire timeline.jsonl (import Timesketch)** | Écrit la liste des événements pour Timesketch et la visionneuse. | Facultatif (par défaut : Activé) | Laissez coché pour afficher les événements. | - |
| **Langue des rapports** | Choisit les langues des rapports. Les formulaires de garde utilisent l'anglais et le français (France) ou l'espagnol (Colombie). | Facultatif (par défaut : English) | Choisissez une langue ou les trois. | - |
| **Expert** | Identifie l'examinateur dans les rapports et journaux. | Facultatif (par défaut : Utilisateur Windows) | Saisissez un nom ou laissez vide pour utiliser le nom Windows. | - |
| **Horodatage de confiance** | Demande un horodatage RFC 3161 de la tête de chaîne à cet instant. En cas d'échec, il reste en attente. | Facultatif (par défaut : Activé) | Décocher cette case bloque uniquement la demande d'horodatage. Pour éviter aussi la recherche de mises à jour, définissez RV_NO_UPDATE_CHECK=1 avant de lancer l'application. | - |
| **Horodatage de confiance** | Définit l'autorité d'horodatage si la demande est activée. | Facultatif (par défaut : http://timestamp.digicert.com) | URL RFC 3161 (http://, https://) | Adresse invalide ou réponse inutilisable, la demande reste en attente. |
| **Certificat de signature (.p12/.pfx)** | Active la signature des PDF. | Facultatif (par défaut : Vide) | Chemin du fichier PKCS#12 avec clé privée RSA. | Fichier absent ou chargement du certificat impossible. |
| **Parcourir…** | Ouvre le sélecteur de certificat Windows. | Bouton | .p12 / .pfx | - |
| **Mot de passe du certificat** | Déverrouille le certificat choisi en mémoire. | Facultatif (par défaut : Vide) | Saisissez son mot de passe si nécessaire. | Mot de passe incorrect pour le fichier choisi. |
| **Construire la chronologie** | Vérifie les exécutions sources et utilise les données acceptées. | Bouton | Vérifiez les réglages et lancez une fois. | Affaire invalide, exécution en cours ou fichier de signature inutilisable. |
| **Annuler** | Demande un arrêt avant la prochaine exécution source et des rapports partiels si la demande est détectée. Une demande tardive peut rester sans effet. | Bouton | Cliquez pendant la création. | - |
| **Ouvrir le rapport** | Ouvre reports/statistics.LANG.html dans la première langue de rapport. | Bouton | Utilisez après la création. | - |
| **Ouvrir le dossier des journaux** | Ouvre le dossier logs de cette exécution. | Bouton | Utilisez après la création. | - |
| **Ouvrir la vue chronologique** | Affiche les résultats chargés dans la visionneuse. | Bouton | Utilisez sous les signaux. | - |

Ce qu'il écrit et affiche:

- L'affaire consigne la création dans case-log.jsonl. Dans runs/rv-timeline/RUN-ID/, logs/audit.jsonl consigne les empreintes SHA-256 de logs/environment.json, logs/hashes.csv, des rapports suivants et de reports/timeline.jsonl si ce fichier est produit.
- reports/statistics et reports/items/NNNNN-name/{technical,summary,custody} utilisent .json, .LANG.html et .LANG.pdf. Un horodatage réussi ajoute logs/timestamp-SEQ.tsr et .json. Le SHA-256 du jeton est consigné.
- logs/audit.log est une copie lisible qui n'est pas vérifiée. Si la chaîne passe la vérification, aucune entrée modifiée, supprimée ou déplacée n'a été détectée. Détecter une troncature ou une réécriture complète exige un point d'ancrage externe.

### Examiner les événements

Retrouvez les sources des événements. Un signal guide l'examen sans constituer un verdict.

1. Choisissez l'heure affichée en premier. Filtrez la liste puis appliquez les bornes UTC.
2. Sélectionnez un signal pour surligner les événements associés. Sélectionnez une ligne pour voir le fichier, le SHA-256 et le pointeur.

| Champ (tel qu'affiché) | Ce qu'il signifie | Obligatoire ? | Quoi saisir | Invalide si |
| --- | --- | --- | --- | --- |
| **Langue de l'interface** | Change la langue de l'interface et de l'aide indépendamment des rapports. | Facultatif (par défaut : English) | English, Español, Français | - |
| **Retour** | Revient au formulaire et efface les sélections d'événement et de signal. | Bouton | Cliquez pour revenir. | - |
| **Heures d'abord en** | Affiche d'abord le fuseau de la chronologie si le fuseau source est connu. | Facultatif (par défaut : UTC) | Sélectionnez le fuseau de la chronologie. | - |
| **UTC** | Affiche UTC en premier pour les fuseaux connus. Les fuseaux inconnus conservent l'heure source. | Facultatif (par défaut : UTC) | UTC | - |
| **Outil** | Filtre les événements par outil source. | Facultatif (par défaut : Tous) | Choisissez un outil ou tous. | - |
| **Élément de preuve** | Limite les événements à un élément de preuve. | Facultatif (par défaut : Tous) | Choisissez un élément ou tous. | - |
| **Type** | Filtre les événements par type. | Facultatif (par défaut : Tous) | Choisissez un type ou tous. | - |
| **Gravité** | Garde les événements liés à des signaux de gravité au moins égale au seuil choisi. | Facultatif (par défaut : Tous) | Choisissez un minimum ou tous. | - |
| **Du (UTC)** | Début UTC inclus. Une date seule commence à 00:00:00. | Facultatif (par défaut : Vide) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Heure invalide ou début après la fin. |
| **Au (UTC)** | Fin UTC incluse. Une date seule se termine à 23:59:59. | Facultatif (par défaut : Vide) | YYYY-MM-DD [HH:MM[:SS]] UTC / RFC 3339 | Heure invalide ou fin avant le début. |
| **Appliquer** | Applique les bornes UTC saisies aux filtres actuels. | Bouton | Cliquez ou appuyez sur Entrée dans un champ horaire. | Un intervalle invalide conserve le précédent. |
| **Effacer les filtres** | Supprime tous les filtres y compris les deux bornes horaires. | Bouton | Cliquez pour rétablir la liste complète. | - |
| **Signaux** | Surligne les événements associés qui passent les filtres. Certains signaux sont sans lignes. | Bouton | Sélectionnez un signal. Répétez pour le désélectionner. | - |
| **Événement** | Affiche les détails de l'événement et la référence source. | Bouton | Sélectionnez une ligne d'événement. | - |
| **x** | Ferme le panneau de détails de l'événement. | Bouton | Cliquez sur x. | - |

Ce qu'il écrit et affiche:

- Au chargement, la visionneuse vérifie la chaîne d'audit, run_finished et les empreintes enregistrées de statistics.json et, si consigné, timeline.jsonl. Sans ce dernier fichier, aucune ligne d'événement. Une ligne modifiée est refusée à la relecture.
- L'ouverture des résultats, les changements de filtres ou d'ordre des heures et la sélection de signaux ou d'événements sont consignés dans logs/review.jsonl de l'exécution. En cas d'échec, les entrées sont mises en attente pour la prochaine exécution. Les rapports restent inchangés.

Les éléments de preuve ne sont jamais modifiés : les outils Rakvor les lisent seulement. Chaque résultat est un signal, pas un verdict : il dit ce qui a été observé, pas ce que cela prouve.
<!-- help:end -->
