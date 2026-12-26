> La version de référence est la version anglaise ([usage.md](usage.md)) ; cette traduction la suit.

# Guide d'utilisation : de la réception à la chronologie de l'affaire

Ce guide accompagne l'expert dans une affaire de bout en bout : enregistrer les éléments avec **RV HashInv**, les
examiner avec les outils d'analyse, construire la chronologie avec **RV Timeline**, la lire (rapports, visionneuse de
bureau, Timesketch) et vérifier toute l'affaire avant de la remettre. Les tâches courantes en bref :
[quick-guide.fr.md](quick-guide.fr.md). Chaque option : [usage-cli.md](usage-cli.md) (généré à partir de `--help`, en
anglais). L'application de bureau : [usage-gui.fr.md](usage-gui.fr.md). Pourquoi chaque étape fonctionne :
[theory.md](theory.md) (en anglais). Ce que contient chaque sortie : [reports.md](reports.md) (en anglais).

```mermaid
sequenceDiagram
    participant E as Expert
    participant H as rv-hashinv (réception)
    participant A as outils d'analyse
    participant T as rv-timeline
    participant C as Dossier de l'affaire
    participant S as Timesketch
    E->>H: scan -i EVIDENCE --case-dir CASE --case ID
    H->>C: case.json, registre (E0001…), runs/rv-hashinv/RUN
    E->>A: rv-pdfauth / rv-imgauth / rv-mailauth / rv-certcheck analyze, rv-rsmf convert (--case-dir CASE)
    A->>C: runs/TOOL/RUN (chaque élément revérifié avec le registre)
    E->>T: build --case-dir CASE --display-zone …
    T->>C: vérifier chaque exécution, la lire, runs/rv-timeline/RUN (timeline.jsonl, rapports)
    E->>T: rv-timeline-gui : visionneuse de la chronologie
    T->>C: review.jsonl (consultation, ancrée à run_finished)
    E->>S: importer timeline.jsonl
    E->>T: verify-case CASE, verify-log RUN/logs
```

## Sommaire

- [1. Avant de commencer](#1-avant-de-commencer)
- [2. Parcours d'une affaire](#2-parcours-dune-affaire) (avec [RV Hub](#26-démarrer-depuis-rv-hub---case-dir-et-describe---json))
- [3. Lire les sorties](#3-lire-les-sorties)
- [4. Interpréter chaque signal](#4-interpréter-chaque-signal)
- [5. Restreindre une construction](#5-restreindre-une-construction)
- [6. Horodatages](#6-horodatages)
- [7. Signer les rapports avec le certificat de l'expert](#7-signer-les-rapports-avec-le-certificat-de-lexpert)
- [8. Vérifier une construction](#8-vérifier-une-construction)
- [9. Dépannage](#9-dépannage)

## 1. Avant de commencer

| Contrôle | Comment |
| --- | --- |
| L'outil installé est la version authentique et fonctionne | [installation.fr.md](installation.fr.md), étapes 2–6 : `SHA256SUMS`, provenance, Authenticode, `rv-timeline self-test`, l'affaire d'exemple |
| Le dossier de l'affaire existe et est intact | Créé par rv-hashinv à la réception ; `rv-timeline verify-case <CASE>` sort avec 0 |
| Les exécutions d'analyse sont terminées et de versions prises en charge | rv-hashinv 0.4.x–0.7.x, rv-pdfauth 0.4.x–0.6.x, rv-imgauth 0.3.x–0.5.x, rv-rsmf 0.3.x–0.5.x, rv-mailauth 0.2.x–0.4.x, rv-certcheck 0.2.x–0.4.x, rv-avauth 0.2.x–0.4.x ; les exécutions de RV Hub et RV Report sont ignorées, pas exclues ([theory.md B3](theory.md#b3-run-discovery-and-verification), en anglais) ; les autres versions sont exclues, jamais devinées |
| Le fuseau de chaque source est documenté | Réglages de l'appareil notés à la collecte (menu de l'appareil photo, réglages du téléphone, fuseau du serveur de messagerie) ; pour les exports de discussion, le fuseau donné à rv-rsmf avec `--timezone`. Une source sans fuseau reste « fuseau inconnu » ([theory.md A5](theory.md#a5-times-without-a-time-zone), en anglais) |
| L'horloge du poste | Synchronisée (source de temps notée) ; le journal d'audit de la construction et les références d'`EVENT_IN_FUTURE` utilisent les heures des exécutions |
| Base légale | Mandat et base de protection des données ([admissibility.md](admissibility.md#55-personal-data), en anglais) |

## 2. Parcours d'une affaire

Les commandes et sorties ci-dessous sont réelles : l'affaire d'exemple ([examples/sample](../examples/sample/README.md),
en anglais), écrite par les six outils publiés, construite avec cette version (chemins abrégés, horodatages
désactivés).

### 2.1 Réception avec RV HashInv

rv-hashinv ouvre le dossier de l'affaire et enregistre chaque fichier une seule fois (identifiants `E0001`…), avec
l'heure de réception qui ancre les signaux de réception de la chronologie. rv-timeline est un outil au **rôle
d'analyse** : il n'écrit jamais le registre ([case-folder.md](case-folder.md), en anglais).

```powershell
rv-hashinv scan -i R:\evidence -r --case-dir R:\case --case RV-SAMPLE-001 --jurisdiction co --hash sha256,md5 --actor "Ana Ruiz"
```

### 2.2 Les outils d'analyse

Chaque outil hache de nouveau les éléments qu'il examine, les compare au registre et écrit son exécution sous
`runs/<tool>/<RUN-ID>/` (les commandes qui ont écrit l'affaire d'exemple, tirées de `tests/make_sample_case.sh`) :

```powershell
rv-pdfauth   analyze -i R:\evidence\pdf    --case-dir R:\case --hash sha256,md5
rv-imgauth   analyze -i R:\evidence\images --case-dir R:\case --hash sha256,md5 --maps none
rv-rsmf      convert -i R:\evidence\chat -r --timezone Europe/Paris --case-dir R:\case --hash sha256,md5
rv-mailauth  analyze -i R:\evidence\mail   --dkim-keys R:\inputs\dkim-keys.txt --own-domain acme.example --case-dir R:\case --hash sha256,md5
rv-certcheck analyze -i R:\evidence\certs  --anchor R:\anchors\rakvor-lab-root.crt --at 2026-06-01T00:00:00Z --case-dir R:\case --hash sha256,md5
```

Laissez chaque exécution se terminer : une exécution annulée ou en échec est exclue de la chronologie
(`not_finished`). Les exécutions hors ligne peuvent être horodatées plus tard avec la commande `timestamp` de chaque
outil ; la chronologie n'exige pas de jeton, mais les affiche comme événements `run.timestamped`.

### 2.3 Construire la chronologie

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

Le code de sortie 3 signifie ici « à examiner » : chaque exécution a été vérifiée, et l'échantillon contient des signaux
de gravité moyenne et élevée. La même commande sur la copie altérée `digest-mismatch` (une sortie de rv-imgauth modifiée
après son exécution ; écrivez les trois copies avec
`python tests/make_sample_case.py tamper examples/sample/case <dossier>`) écarte cette exécution et dit pourquoi :

```text
  runs:     verified 6, excluded 1, skipped 0
  events:   132 (zone unknown: 3)  items: 21
  signals:  high 0, medium 5, low 1, info 1
  excluded: runs/rv-imgauth/20261113T232757Z-cbb6f3 (digest_mismatch: reports/items/00003-future-exif.jpg/metadata.json: md5 differs from logs/audit.jsonl)
```

L'`EXIF_AFTER_INTAKE` planté disparaît avec l'exécution exclue : ses événements ne sont pas du tout dans la
chronologie.

Un chemin sur un partage réseau a été écrit par la personne qui a créé l'affaire : aucun outil ne l'ouvre de lui-même.
`verify-case` le nomme et ne l'ouvre qu'avec `--allow-network-paths`. Une exécution qui prend ses éléments dans le
registre s'arrête et indique lequel est concerné : ajoutez ce fichier, ou son dossier, aux entrées.

### 2.4 Examen dans l'application de bureau

Lancez **RV Timeline**, choisissez le dossier de l'affaire, **Ouvrir la dernière chronologie de cette affaire** (ou
construisez-la), puis **Ouvrir la vue chronologique** : chaque événement en UTC et dans le fuseau d'affichage, des
filtres par outil, élément, type, gravité et fenêtre UTC, des signaux qui surlignent leurs événements, et la citation de
chaque événement. Chaque vue, filtre et sélection est consigné dans le `review.jsonl` de la construction
([usage-gui.fr.md](usage-gui.fr.md)).

### 2.5 Timesketch

`reports/timeline.jsonl` est au format d'import JSONL de Timesketch (`message`, `datetime`, `timestamp_desc` plus des
attributs `rakvor_*`, [reports.md](reports.md#timelinejsonl-fields), en anglais). Dans Timesketch : *Upload timeline*
→ choisissez le fichier → donnez-lui un nom qui comprend la référence de l'affaire et l'identifiant de l'exécution
rv-timeline. Cherchez `rakvor_zone:"unknown"` pour voir les événements de fuseau inconnu (leur `datetime` est l'heure
murale lue comme UTC), `rakvor_event_id:"…"` pour trouver les événements cités par un signal,
`rakvor_tool:"rv-mailauth"` pour vous limiter à une source. Gardez les annotations de Timesketch séparées des sorties de
l'outil : elles sont le travail de l'expert, pas une partie de la construction auditée. L'import envoie le fichier au
serveur Timesketch : vérifiez où il s'exécute et qui peut le lire (données personnelles,
[admissibility.md](admissibility.md#55-personal-data), en anglais).

### 2.6 Démarrer depuis RV Hub (`--case-dir` et `describe --json`)

RV Hub (le lanceur de Rakvor) trouve les outils installés et les ouvre sur un dossier d'affaire :

- **`rv-timeline-gui.exe --case-dir <CASE>`** démarre l'application de bureau avec **Dossier de l'affaire** renseigné
  (`--case-dir=<CASE>` fonctionne aussi). Le préréglage est écrit dans le journal d'audit de la construction comme
  `ui_case_dir_from_launcher` suivi de `ui_case_dir_changed` ; un `--case-dir` sans dossier est ignoré, affiché dans
  la fenêtre et journalisé comme `ui_launch_argument_ignored`.
- **`rv-timeline describe --json`** affiche un objet JSON (clés triées, schéma
  [`schemas/describe.schema.json`](../schemas/describe.schema.json), `rakvor.describe/1`) que lit RV Hub. Il ne lit et
  n'écrit rien.

| Champ | Valeur pour rv-timeline |
| --- | --- |
| `tool`, `title`, `version` | `rv-timeline`, `RV Timeline`, la version du produit (`version.txt`) |
| `role` | `analysis` (lit le registre ; ne l'écrit jamais) |
| `main_verb` | `build` |
| `accepts` | `json`, `jsonl`, sans signature : son entrée est un dossier d'affaire, RV Hub ne le suggère donc jamais pour un fichier d'élément |
| `case_formats`, `log_formats` | `rakvor.case/1` ; les journaux d'audit et de consultation |
| `cli_exe`, `gui_exe` | `rv-timeline.exe`, `rv-timeline-gui.exe` |
| `exit_codes` | 0, 1, 2, 3, 130 (section 9) |

### 2.7 Vérifier toute l'affaire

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

`verify-log` hache de nouveau chaque fichier consigné par le journal d'audit de la construction (`timeline.jsonl`,
rapports, `hashes.csv`, `environment.json`) ; `verify-case` fait de même pour chaque exécution de l'affaire et affiche
`outputs: N verified of M recorded by the runs' audit logs`. Une sortie modifiée, supprimée ou remplacée est nommée
(`output reports/timeline.jsonl: sha256 differs from audit entry #…`) et donne la sortie 3. `verify-case` affiche aussi
`review logs: <n> entries, chains intact` ; après une consultation dans la GUI, `verify-log` affiche
`review.jsonl: <n> entries, chain intact`. Remettez ensuite le dossier de l'affaire complet.

## 3. Lire les sorties

```text
R:\case\runs\rv-timeline\<RUN-ID>\
  logs\audit.jsonl             every run discovered / verified / read / excluded / skipped, every digest
  logs\hashes.csv              the case files the build read (205 rows for the sample)
  logs\review.jsonl            GUI viewing after the build (when any)
  reports\timeline.jsonl       154 events, Timesketch format
  reports\statistics.<lang>.html|.pdf|.json   runs table, events per tool and kind, signals, limitations
  reports\items\00013-future-exif.jpg\technical.<lang>.html   the item's events (UTC, display zone, original, citation) and signals
```

Commencez par le **rapport de statistiques** : le tableau des *exécutions examinées* (toute exécution exclue ou
ignorée, avec sa raison), puis les signaux, puis les éléments qui ont des signaux. Dans le rapport technique d'un
élément, chaque ligne d'événement montre l'heure UTC, l'heure dans le fuseau d'affichage (ou « fuseau inconnu, tel
qu'écrit »), la formulation d'origine, le type, l'outil et la citation (fichier de sortie et pointeur JSON) : ouvrez ce
fichier dans le dossier de l'exécution de l'outil pour voir la valeur dans son contexte. Les formats de sortie en
détail : [reports.md](reports.md) (en anglais).

## 4. Interpréter chaque signal

Chaque signal est une **différence entre sources**, jamais une conclusion. Avant de vous y fier, confrontez les
explications innocentes qu'il énumère ([reports.md](reports.md#signals-catalogue), en anglais) à ce que vous savez des
appareils.

| Signal | Premiers contrôles |
| --- | --- |
| `EXIF_AFTER_INTAKE` | Les autres photos de l'appareil (même décalage ?), le fuseau dans l'EXIF (paramètre `zone`), l'empreinte de la photo comparée au registre (rapport de rv-imgauth), l'historique XMP. |
| `FILE_MODIFIED_AFTER_INTAKE` | Quelle exécution a vu la nouvelle heure (événements cités) ; si le contenu correspond toujours au registre (contrôle de l'affaire par l'outil d'analyse) ; comment la copie a été manipulée après la réception. |
| `MAIL_DATE_AFTER_FIRST_HOP` | Les autres sauts, le fuseau de l'expéditeur, le résultat DKIM de rv-mailauth et les constatations de type `TIMEZONE_INCONSISTENT` du message. |
| `PDF_REVISION_BEFORE_PREVIOUS` | Le rapport des révisions de rv-pdfauth (ce qui a changé dans cette révision), l'heure de signature CMS de toute signature et le jeton RFC 3161. |
| `EVENT_IN_FUTURE` | L'horloge de l'appareil (ses autres fichiers), des dates prévues (contrats, événements), le fuseau. |
| `CLOCK_SKEW_SUSPECTED` | Si le décalage correspond à une différence de fuseaux (multiples de 3 600 s) ou à une erreur d'horloge connue ; il explique souvent d'autres signaux sur le même élément. |
| `RUN_NOT_VERIFIED` | La raison : `not_finished` (relancez l'outil), `unsupported_version` (utilisez une version prise en charge), `chain_broken` / `digest_mismatch` / `timestamp_invalid` (enquêtez ; ne réparez jamais un journal à la main). |
| `ZONE_UNKNOWN_EVENTS` | Quelles sources (`tools`) ; établissez leur fuseau d'après les notes de collecte avant de vous fier à leur ordre. |

## 5. Restreindre une construction

| Besoin | Option | Consigné comme |
| --- | --- | --- |
| Seulement certains outils | `--tool rv-mailauth,rv-imgauth` | `run_skipped` (`tool_filter`) pour chaque autre exécution |
| Une fenêtre de temps | `--from 2026-11-01T00:00:00Z --to 2026-11-08T00:00:00Z` (RFC 3339, un décalage est accepté) | `events_outside_filters` par exécution, `events_filtered_out` |
| Une limite de taille | `--max-events 100000` | `event_cap_reached`, les exécutions suivantes `run_skipped` (`max_events`), `TL_MAX_EVENTS` |
| Une autre tolérance | `--clock-skew 120` (secondes) | `run_started`, le `tolerance_s` de chaque signal, `TL_CLOCK_SKEW` |
| Pas de fichier Timesketch | `--no-timesketch` | `run_started` ; la visionneuse de la GUI n'a alors rien à lister |

Les signaux sont calculés sur les événements **conservés** : une fenêtre qui exclut la réception d'un élément retire
aussi ses signaux de réception. Pour un rapport judiciaire, construisez une fois sur toute l'affaire et restreignez dans
la visionneuse ou dans Timesketch ; gardez toute construction restreinte avec ses options.

## 6. Horodatages

Par défaut, la construction demande à une autorité RFC 3161 (`--tsa-url`, par défaut `http://timestamp.digicert.com`)
d'horodater la tête de sa chaîne d'audit. Hors ligne, utilisez `--no-timestamp` (ou `RV_NO_TIMESTAMP=1`) ; une
construction qui ne joint pas la TSA se termine avec `timestamp_pending`. Ajoutez le jeton plus tard :

```powershell
rv-timeline timestamp R:\case\runs\rv-timeline\<RUN-ID>\logs
rv-timeline verify-log R:\case\runs\rv-timeline\<RUN-ID>\logs --tsa-ca digicert-tsa-roots.pem
# → … TSA signature valid (signer: …); chain validated to … (revocation not checked)
```

Contrôle indépendant avec OpenSSL (l'empreinte est le `head` de `timestamp-<N>.json`) :
`openssl ts -verify -digest <head> -in timestamp-<N>.tsr -CAfile tsa-roots.pem` → `Verification: OK` (signature et
chaîne seulement, pas la révocation : établissez l'état du certificat de la TSA à genTime d'après des éléments CRL/OCSP,
[ADR 0002](adr/0002-tsa-token-verification.md), en anglais).

## 7. Signer les rapports avec le certificat de l'expert

```powershell
$env:RV_SIGN_PASSWORD = Read-Host -AsSecureString | ConvertFrom-SecureString -AsPlainText
rv-timeline build --case-dir R:\case --sign-cert C:\certs\ana-ruiz.p12 --lang es
Remove-Item Env:\RV_SIGN_PASSWORD
```

Chaque PDF est signé (certificats RSA seulement) ; le sujet du certificat et son empreinte SHA-256 sont journalisés
(`signing_certificate_loaded`) et imprimés sur chaque rapport ; le mot de passe n'est jamais journalisé. Vérifiez avec
`pyhanko sign validate --pretend-trust <cert> <fichier.pdf>` ou Acrobat
([theory.md B13](theory.md#b13-signed-pdf-reports-and-custody-forms), en anglais).

## 8. Vérifier une construction

N'importe qui (vous, un collègue, un expert adverse) peut contrôler une construction avec le dossier de l'affaire :

| Étape | Commande | Prouve |
| --- | --- | --- |
| 1 | `rv-timeline verify-log <RUN>\logs` (sortie 0 intact, 3 rompu, tronqué ou une sortie modifiée) | Aucune entrée modifiée, supprimée ni réordonnée ; les jetons d'horodatage correspondent ; le journal atteint la dernière entrée consignée par le journal de l'affaire ; `review.jsonl` intact et ancré à cette construction ; chaque sortie consignée par le journal a toujours ses empreintes (ligne `outputs:`) |
| 2 | `python tests/verify_chain.py <RUN>/logs` (arborescence des sources) | Pareil, avec une implémentation indépendante ; hache aussi de nouveau les fichiers listés dans `hashes.csv` et chaque sortie consignée par le journal d'audit |
| 3 | `rv-timeline verify-case <CASE>` (ajoutez `--rehash` là où les éléments sont accessibles) | Chaque exécution, celle de la construction comprise, est celle que le journal de l'affaire a annoncée et est complète, avec chaque sortie consignée inchangée ; le registre est intact |
| 4 | Étape 1 (ligne `outputs:`) ; script ci-dessous pour un contrôle indépendant | `timeline.jsonl`, chaque rapport, `environment.json` et `hashes.csv` ont toujours les empreintes consignées dans le journal |
| 5 | Reconstruisez sur une **copie** de l'affaire avec les mêmes options | Le même SHA-256 de `timeline.jsonl` ([theory.md B14](theory.md#b14-determinism-and-repeatability), en anglais) |
| 6 | `python tests/validate_reports.py <RUN>/reports` | Chaque rapport JSON respecte son schéma |

L'étape 4 est intégrée à `verify-log` et `verify-case`. Pour la contrôler avec un code qui tient sur un écran (une
implémentation indépendante, p. ex. pour un expert adverse), hachez de nouveau chaque fichier consigné par la
construction :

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

Un seul fichier en PowerShell : `(Get-FileHash <fichier> -Algorithm SHA256).Hash.ToLower()` puis cherchez la valeur
dans `audit.jsonl`.

## 9. Dépannage

### Codes de sortie

| Commande | 0 | 1 | 2 | 3 | 130 |
| --- | --- | --- | --- | --- | --- |
| `build` | construite ; chaque exécution vérifiée, aucun signal moyen/élevé | erreur d'exécution (journal de l'affaire verrouillé, sortie non inscriptible, certificat illisible) | erreur d'utilisation (option, outil ou fuseau d'affichage inconnu, trois algorithmes, langue non prise en charge, `--from`/`--to` hors RFC 3339 ou inversés, `--max-events 0`, dossier qui n'est pas une affaire, `--case` d'une autre affaire) | construite avec ≥ 1 exécution exclue ou ≥ 1 signal moyen/élevé ; ou l'affaire échoue à la vérification (rien n'est écrit) | annulée (Ctrl+C), rapports partiels écrits |
| `verify-log` | intact | journal ou `--tsa-ca` illisible | — | chaîne rompue, jeton non conforme, tronqué, ou une sortie consignée modifiée, supprimée ou remplacée | — |
| `verify-case` | affaire intacte (avertissements affichés) | pas un dossier d'affaire (pas de `case.json`) | — | au moins un contrôle a échoué | — |
| `timestamp` | obtenu et journalisé | TSA injoignable (rien n'a changé) | — | journal absent ou rompu (rien n'est ajouté) | — |
| `self-test` | tout réussit | un échec : n'utilisez pas ce programme | — | — | — |
| `describe` | description affichée | — | erreur d'utilisation | — | — |

### Situations courantes

| Situation | Solution |
| --- | --- |
| Une exécution est exclue `not_finished` | L'exécution de l'outil a été annulée ou a échoué, ou le journal de l'affaire n'a pas de `run_finished` pour elle : relancez cet outil sur l'affaire, puis reconstruisez. |
| Une exécution est exclue `unsupported_version` | L'affaire contient une exécution d'une version d'outil que ce rv-timeline ne lit pas ; le rapport de statistiques liste les versions prises en charge. Utilisez une version prise en charge de l'outil, ou attendez un lecteur. |
| Une exécution est exclue `unsupported_tool` | Un dossier d'exécution d'un outil pour lequel rv-timeline n'a pas de lecteur (par exemple un outil Rakvor plus récent) ; ses événements manquent. |
| Une exécution est exclue `chain_broken`, `digest_mismatch` ou `timestamp_invalid` | La trace de l'exécution, une sortie ou un horodatage a changé après l'exécution, ou une sortie a été supprimée (les rapports imprimés comptent aussi : restaurez-les depuis une copie). Ne la réparez **pas** : lancez `verify-case`, enquêtez, documentez ; relancez l'outil dans une nouvelle exécution si nécessaire. |
| `the case folder … fails verification; a broken case is never extended` (sortie 3) | Le journal de l'affaire, `case.json` ou le registre ont changé. Rien n'a été écrit. Enquêtez avec `verify-case` ; ne modifiez jamais un journal d'affaire à la main. |
| `the case log is locked by <tool> (…); try again when it has finished` | Un autre outil écrit ; attendez et relancez. Un verrou de plus de 10 minutes est signalé comme périmé et n'est jamais supprimé automatiquement. |
| `--from`/`--to` refusés | Utilisez RFC 3339 avec un fuseau : `2026-11-01T00:00:00Z` ou `2026-11-01T00:00:00-05:00`. |
| `unknown display zone '…'` | Seulement `UTC`, un décalage fixe (`-05:00`, `+0100`), `America/Bogota` ou `Europe/Paris` (pas de base tz). |
| Moins d'événements que prévu pour un élément | L'outil source n'a pas écrit cette heure, le lecteur a ignoré une valeur qu'il n'a pas pu analyser (`TL_TIMES_SKIPPED` dans les rapports ; `times_skipped` et des exemples dans l'entrée d'audit `run_read` de l'exécution), l'outil source a ignoré un lien ou un fichier spécial de son entrée (`TL_INPUT_SKIPPED`), la fenêtre ou la limite l'a écartée, ou l'exécution est exclue. Consultez le rapport de l'outil source pour l'élément. |
| Des événements portent `registry_match: differs` | L'exécution d'analyse a examiné une copie qui ne correspondait pas au registre (son propre rapport a `EVIDENCE_HASH_MISMATCH_WITH_CASE`) : ces heures décrivent un autre fichier. Trouvez la bonne copie et relancez cet outil. |
| Une exécution est exclue `unreadable` avec un chemin hors de l'affaire | Un chemin de sortie consigné n'est pas un simple chemin relatif, ou un lien symbolique ou une jonction dans le dossier de l'exécution mène hors du dossier de l'affaire : la construction refuse de le suivre. Enquêtez sur la façon dont le dossier de l'affaire a été constitué. |
| `warning: timestamp pending (…)` | Voir [Horodatages](#6-horodatages). |
| `truncated: …` (`verify-log`) | Des entrées ont été retirées de la fin du journal ; enquêtez, ne réparez pas. |
