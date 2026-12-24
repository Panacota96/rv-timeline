> La version de référence est la version anglaise ([usage-gui.md](usage-gui.md)) ; cette traduction la suit.

# Utiliser l'application de bureau (Windows 10/11)

Lancez **RV Timeline** depuis le menu Démarrer (programme d'installation) ou double-cliquez sur `rv-timeline-gui.exe`
(zip portable). Elle utilise le même moteur que `rv-timeline build`, ne demande aucun autre logiciel et fonctionne
aussi sur des machines virtuelles sans pilote graphique (rendu logiciel). La langue de l'interface (English, Español,
Français, en haut à droite) change tous les libellés d'un coup et est indépendante de la langue des rapports.

![Fenêtre principale après la construction de la chronologie de l'affaire d'exemple : exécutions examinées et signaux](images/gui-main.png)

## Mode d'emploi (aide intégrée)

Le bouton **Mode d'emploi** (barre du haut, à droite) ouvre un panneau au-dessus de la fenêtre : à quoi elle sert, les
étapes dans l'ordre, un tableau de chaque champ et bouton (son libellé tel qu'affiché, ce qu'il signifie, s'il est
obligatoire et, s'il est facultatif, sa valeur par défaut, quoi saisir, ce qui le rend invalide), ce que l'exécution
écrit et où, et le chemin du guide complet dans le dossier d'installation (`docs\quick-guide.fr.md`, dans la langue de
l'interface). **Fermer** ou Échap le ferme. Dans le formulaire, les champs obligatoires se terminent par ` *`, et le
survol d'un champ affiche la même signification. L'ouverture et la fermeture du panneau sont consignées avec vos
autres choix (`ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed`). Le même texte, généré depuis les mêmes
données, est dans [quick-guide.fr.md](quick-guide.fr.md) (« Aide intégrée »).

```mermaid
flowchart LR
    B["Mode d'emploi<br/>(barre du haut)"] --> P["Panneau d'aide"]
    P --> S["à quoi elle sert · étapes"]
    P --> F["tableau des champs<br/>libellé · sens · obligatoire/défaut · saisie · invalide si"]
    P --> O["sorties<br/>journaux + rapports ou runs/rv-timeline/RUN-ID"]
    P --> G["docs\quick-guide*.md<br/>dans le dossier d'installation"]
    D[("i18n/LANG.json<br/>section help")] --> P
    D --> Q["tableaux du guide rapide<br/>(générés, testés)"]
    D --> T["texte au survol et * sur<br/>les champs obligatoires"]
```

Pendant une exécution, la fenêtre ignore les fichiers et dossiers déposés et affiche un avis. Si le traitement s'arrête de façon inattendue, l'application marque l'exécution comme échouée. Son dossier est incomplet.

L'aide s'ouvre sur l'écran actuel. Passez de la création à l'examen dans le panneau. Les actions d'aide rejoignent le journal d'audit de la prochaine exécution.

## Déroulement

```mermaid
flowchart TD
    A["1 · Dossier de l'affaire<br/>parcourir, saisir, glisser-déposer, ou depuis RV Hub"] --> B["2 · Chronologie<br/>fuseau d'affichage, outils, fenêtre UTC,<br/>décalage d'horloge, maximum d'événements, Timesketch"]
    B --> C["3 · Rapports<br/>langue, expert"]
    C --> T["4 · Confiance<br/>horodatage, certificat de signature<br/>(fiche de traçabilité fixée par l'affaire)"]
    T --> D["Construire la chronologie"]
    D --> E{"En cours"}
    E -->|"exécutions faites / total, écoulé, restant"| E
    E -->|Annuler| F["rapports partiels + run_cancelled dans le journal"]
    E -->|terminé| G["Résultats : exécutions examinées, signaux<br/>Ouvrir le rapport · Ouvrir le dossier des journaux"]
    L["Ouvrir la dernière chronologie de cette affaire"] --> G
    G --> V["Ouvrir la vue chronologique<br/>empreintes contrôlées → visionneuse"]
    V --> R[("review.jsonl<br/>affichée / refusée, filtres, fuseau,<br/>signal choisi, événement consulté")]
```

## La fenêtre

| Zone | Ce qu'elle fait |
| --- | --- |
| **1. Dossier de l'affaire** | *Parcourir…*, saisissez ou collez un chemin, ou glissez le dossier sur la fenêtre (ou sur l'icône du `.exe`). L'affaire est ouverte et vérifiée aussitôt : la ligne en dessous affiche la référence de l'affaire, le nombre d'éléments enregistrés et le dossier de sortie (`<case>\runs\rv-timeline\<RUN-ID>`, non modifiable). **Ouvrir la dernière chronologie de cette affaire** ouvre la construction terminée la plus récente sans reconstruire. |
| **2. Chronologie** | *Fuseau d'affichage* (UTC, America/Bogota, Europe/Paris, ou un décalage fixe saisi comme `-05:00`) ; *Outils lus* (une case par outil ; au moins une reste cochée ; toutes cochées = chaque outil pris en charge) ; *Du / Au (UTC)* (`YYYY-MM-DD [HH:MM:SS]` ; une heure RFC 3339 avec décalage convient aussi ; une date seule couvre toute la journée) ; *Décalage d'horloge toléré (s)* (de 0 à 604 800) ; *Nombre maximal d'événements* ; *Écrire timeline.jsonl (import Timesketch)*. |
| **3. Rapports** | Langue des rapports (English, Español, Français, ou les trois) et nom de l'expert (par défaut votre utilisateur Windows). Empreintes des fichiers de la construction : SHA-256. |
| **4. Confiance** | La *Fiche de possession* est fixée par le dossier de l'affaire (affichée, non modifiable) ; *Horodatage de confiance* (coché par défaut ; adresse de la TSA modifiable) ; *Certificat de signature* (`.p12`/`.pfx`) et son mot de passe (gardé en mémoire uniquement, jamais journalisé) pour que chaque PDF soit signé. |
| **Construire la chronologie / Annuler** | Actif dès qu'un dossier de l'affaire est choisi et que chaque réglage est valide. Pendant une construction, les réglages sont verrouillés et le bouton devient *Annuler*. Fermer la fenêtre pendant une exécution l'annule aussi : la fenêtre reste ouverte jusqu'à ce que les rapports partiels et le journal d'audit soient complets (une demande d'horodatage en cours peut prendre jusqu'à 15 secondes, et un fichier sur un stockage qui ne répond pas, davantage). Si l'exécution elle-même échoue ou si le journal de l'affaire ne peut pas être complété, l'erreur s'affiche et il faut refermer la fenêtre. |
| **Progression** | Barre selon les exécutions examinées (`7 / 8 runs`), temps écoulé et temps restant estimé. |
| **Résultats** | Nombres (éléments, signaux élevés / moyens / faibles / info), **Ouvrir le rapport** (page des statistiques dans la langue des rapports), **Ouvrir le dossier des journaux**, le tableau **Exécutions examinées** (outil, version, exécution, état *Verified* / *Excluded* / *not read*, événements, raison) et les **Signaux**, chacun avec ce qu'il montre et ce qu'il ne prouve pas. **Ouvrir la vue chronologique** ouvre la visionneuse. |

Les messages de validation s'affichent à côté du champ et bloquent la construction jusqu'à leur correction (par exemple
« The start of the window is after its end. », « Clock skew: a whole number of seconds, at most 604800 (7 days). »,
« At least one tool must be read. »). Ils ne sont pas journalisés : aucune construction, et donc aucun journal,
n'existe encore.

## La visionneuse de la chronologie

![Visionneuse de la chronologie : l'affaire d'exemple, EVENT_IN_FUTURE sélectionné, ses trois événements EXIF surlignés, les détails de l'événement en dessous](images/gui-timeline.png)

La visionneuse affiche une construction terminée **uniquement** à partir de ses sorties auditées, et seulement quand
elles correspondent encore au journal d'audit :

```mermaid
sequenceDiagram
    participant U as Expert
    participant G as GUI
    participant A as audit.jsonl (chaîne vérifiée, run_finished présent)
    participant F as reports/statistics.json, timeline.jsonl
    participant R as review.jsonl
    U->>G: Ouvrir la vue chronologique
    G->>A: vérifier la chaîne ; empreintes de statistics_report_written et timeline_written
    G->>F: empreinte de statistics.json ; une lecture séquentielle de timeline.jsonl (empreinte + index des lignes)
    alt empreintes égales
        G-->>U: visionneuse (exécutions, signaux, événements)
        G->>R: ui_timeline_viewed {fichiers + empreintes}
    else une empreinte diffère ou un fichier manque
        G-->>U: « La chronologie n'a pas été affichée : » + raison
        G->>R: ui_timeline_refused {reason}
    end
    U->>G: défiler
    G->>F: se positionner + lire seulement les lignes visibles, empreinte de la ligne = empreinte indexée ?
```

| Partie | Affiche |
| --- | --- |
| En-tête | Identifiant de la construction, `affichés / total des événements`, *Heures d'abord en* **UTC** ou dans le fuseau d'affichage de la construction (bascule) |
| Filtres | Outil, Élément de preuve, Type, Gravité (événements cités par un signal d'au moins cette gravité), Du / Au (UTC) ; **Appliquer**, **Effacer les filtres** |
| Signaux (à gauche) | Chaque signal avec sa gravité ; en choisir un affiche ce qu'il montre et ce qu'il ne prouve pas, surligne ses événements et fait défiler jusqu'au premier. « Un signal n'est pas un verdict. » |
| Liste des événements | Une ligne par événement : heure UTC et heure dans le fuseau d'affichage (événements de fuseau inconnu : « fuseau inconnu, tel qu'écrit », jamais convertis), libellé du type, identifiant de l'élément, chemin et sous-élément, la formulation d'origine entre guillemets, l'outil, l'exécution et la citation (fichier de sortie et pointeur JSON ou ligne du journal) |
| Détails de l'événement (en bas) | UTC, heure dans le fuseau d'affichage, valeur d'origine, type (libellé et clé), élément (identifiant, chemin, SHA-256), exécution de l'outil (outil, version, identifiant d'exécution, dossier de l'exécution), citation (fichier, son SHA-256, pointeur), détails |

La liste est **virtualisée** : la visionneuse indexe `timeline.jsonl` une fois (quelques dizaines d'octets par
événement : décalage, longueur, empreinte de la ligne, heure, outil, élément, type, indicateur de fuseau, gravité du
signal la plus haute) et ne lit que les lignes à l'écran, en revérifiant l'empreinte de chaque ligne avec l'index. Des
chronologies de millions d'événements s'ouvrent sans être chargées en mémoire. Une construction faite avec
`--no-timesketch` n'a pas de `timeline.jsonl` : la visionneuse le dit et n'affiche que les exécutions et les signaux.

Si le journal de consultation ne peut pas être écrit (par exemple un dossier de l'affaire en lecture seule), la ligne
d'état le dit et l'entrée est notée dans le préambule d'audit de la construction suivante. `rv-timeline verify-log
<RUN>\logs` et `verify-case` contrôlent le journal de consultation et affichent son nombre d'entrées
([usage.fr.md](usage.fr.md#8-vérifier-une-construction)).

## Dossier de l'affaire et RV Hub

La GUI ne fonctionne que dans un dossier d'affaire existant ([case-folder.md](case-folder.md), en anglais) :
enregistrez d'abord les éléments avec RV HashInv et lancez les outils d'analyse. RV Hub ouvre l'application avec le
dossier de l'affaire déjà renseigné : `rv-timeline-gui.exe --case-dir <CASE>` (ou `--case-dir=<CASE>`). Le journal
d'audit commence alors par `ui_case_dir_from_launcher` ; un `--case-dir` sans dossier est ignoré, affiché dans la
fenêtre et journalisé comme `ui_launch_argument_ignored`.

## Ce que la GUI consigne

Vos choix font partie de la trace des éléments de preuve. Avant le début de la construction, la GUI les écrit dans le
journal d'audit de la construction (préambule d'audit, chacun avec l'heure où il a été fait) ; la consultation après la
construction va dans le journal de consultation de la construction.

| Action | Consignée sous |
| --- | --- |
| Dossier de l'affaire (choisi ou depuis RV Hub) | `ui_case_dir_changed`, `ui_case_dir_from_launcher`, `ui_launch_argument_ignored` |
| Réglages de la chronologie | `ui_display_zone_changed`, `ui_tools_filter_changed`, `ui_window_changed`, `ui_clock_skew_changed`, `ui_max_events_changed`, `ui_timesketch_changed` |
| Langue des rapports et de l'interface | `ui_language_changed`, `ui_interface_language_changed` |
| Réglages de confiance | `ui_timestamp_changed`, `ui_signing_certificate_changed` (le chemin seulement, jamais le mot de passe) |
| Appuyer sur *Construire la chronologie* | `ui_start_clicked` (réglages finaux) |
| Appuyer sur *Annuler* | `run_cancelled` |
| Fermer la fenêtre pendant une exécution | `run_cancelled` si des fichiers étaient encore en cours de traitement, puis `run_finished` |
| Ouvrir la vue chronologique | `ui_timeline_viewed` ou `ui_timeline_refused` dans `review.jsonl` |
| Filtres, bascule de fuseau, signal, événement | `ui_timeline_filter_changed`, `ui_timeline_zone_toggled`, `ui_signal_selected`, `ui_event_viewed` (avec la citation de l'événement) dans `review.jsonl` |

## Mêmes résultats que la ligne de commande

Une construction dans la GUI de la même affaire avec les mêmes réglages donne le même `timeline.jsonl` (même SHA-256)
et les mêmes signaux que `rv-timeline build` ; `environment.json` consigne `"frontend": "gui"` et les réglages
utilisés. Les captures de cette page proviennent de `cargo run -p rv-timeline-gui --example gui_screenshot --
docs/images` sur une copie de l'affaire d'exemple.
