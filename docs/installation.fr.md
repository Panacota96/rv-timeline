> La version de référence est la version anglaise ([installation.md](installation.md)) ; cette traduction la suit.

# Installation et vérification (Windows 10/11)

RV Timeline s'exécute **localement** sur le poste Windows 10 ou 11 (x64) de l'expert. Il ne demande ni droits
d'administrateur, ni environnement d'exécution (runtime C statique), ni réseau, sauf pour l'horodatage RFC 3161
facultatif et la vérification facultative des versions. Cette page couvre : obtenir une version, **prouver qu'il
s'agit de la compilation authentique**, l'installer (zip portable ou programme d'installation par utilisateur), le
self-test au premier lancement, l'usage hors ligne, la compilation à partir des sources pour les auditeurs,
l'emplacement des fichiers et la désinstallation.

Pourquoi la vérification compte : un tribunal peut demander comment vous savez que le programme exécuté est celui
dont un expert a examiné le code source. Les étapes 2–4 et 6 apportent cette réponse ; conservez leur sortie au
dossier ([admissibility.md](admissibility.md#examiner-checklist-before-filing-a-report), étape 3, en anglais).

```mermaid
flowchart TB
    A["1 · Télécharger les fichiers de la version<br/>zip ou setup.exe + SHA256SUMS"] --> B["2 · SHA-256 de chaque fichier<br/>= SHA256SUMS ?"]
    B -->|non| X["Arrêt : ne pas l'utiliser<br/>retélécharger, signaler"]
    B -->|oui| C["3 · Provenance<br/>gh attestation verify"]
    C -->|échec| X
    C -->|ok| D["4 · Authenticode<br/>(quand la version est signée)"]
    D --> E{"5 · Installer"}
    E -->|portable| F["Débloquer + extraire le zip"]
    E -->|programme d'installation| G["setup.exe par utilisateur<br/>sans administrateur"]
    F --> H["6 · self-test + affaire d'exemple<br/>sortie 3, chronologie listée, verify-case"]
    G --> H
    H -->|ok| J["Prêt pour les affaires<br/>conservez les sorties"]
    H -->|différent| X
```

## Prérequis

| Élément | Exigence |
| --- | --- |
| Système d'exploitation | Windows 10 ou 11, x64 (`MinVersion=10.0`, `ArchitecturesAllowed=x64compatible` dans le programme d'installation). Linux/macOS : compiler à partir des sources. |
| Droits | Utilisateur standard. Le programme d'installation est par utilisateur (`PrivilegesRequired=lowest`). |
| Disque | Les deux exécutables et la documentation (quelques Mo). Une construction écrit `timeline.jsonl` (environ 1 Ko par événement), environ 11 fichiers de rapport par élément pour une langue (19 avec `--lang all`) et les journaux, dans le dossier de l'affaire. Au-delà de 250 000 événements, des blocs triés sont écrits temporairement dans le dossier de l'exécution (`tmp/`, supprimé à la fin). |
| Mémoire | Bornée : au-delà de 250 000 événements en mémoire, les événements sont triés sur disque ; la visionneuse de la GUI garde quelques dizaines d'octets par événement et lit les lignes à la demande. |
| Graphisme | Aucun prérequis : la GUI fonctionne aussi sur des machines virtuelles sans pilote GPU (rendu logiciel). |
| Réseau | Aucun, sauf la demande facultative d'horodatage (voir l'[étape 7](#7-usage-hors-ligne-et-sur-poste-isolé)). |
| Vérification des versions | Facultative, simple avertissement : l'application de bureau au démarrage et `rv-timeline update-check` lisent la page publique de la dernière version sur github.com ([Vérification des versions](#vérification-des-versions)) ; `RV_NO_UPDATE_CHECK=1` la désactive. |

## 1. Téléchargement

Fichiers de la version sur la page GitHub Releases du dépôt (`Panacota96/rv-timeline`) :

| Fichier | Ce que c'est |
| --- | --- |
| `rv-timeline-X.Y.Z-windows-x64.zip` | Portable : `rv-timeline.exe`, `rv-timeline-gui.exe`, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs/`, `examples/` |
| `rv-timeline-X.Y.Z-windows-x64-setup.exe` | Programme d'installation Inno Setup, par utilisateur |
| `SHA256SUMS` | SHA-256 du zip, du programme d'installation et du SBOM (format `sha256sum` : `<empreinte>  ./<fichier>`) |
| `sbom.cdx.json` | Nomenclature logicielle CycloneDX (chaque dépendance Rust et sa version) |

Placez-les dans un même dossier, par ex. `C:\Rakvor\downloads\rv-timeline-0.1.0\`.

## 2. Vérifier le téléchargement

```powershell
cd C:\Rakvor\downloads\rv-timeline-0.1.0
Get-Content .\SHA256SUMS | ForEach-Object {
    $hash, $name = $_ -split '\s+', 2
    $name = $name.TrimStart('*').Replace('./', '')
    if (Test-Path $name) {
        $actual = (Get-FileHash -Algorithm SHA256 $name).Hash.ToLower()
        if ($actual -eq $hash) { "OK    $name" } else { "FAIL  $name  (got $actual)" }
    } else { "skip  $name (not downloaded)" }
}
```

```bash
sha256sum -c --ignore-missing SHA256SUMS      # Linux, ou Git Bash sous Windows
```

Chaque fichier téléchargé doit afficher `OK`. `SHA256SUMS` est produit par le même workflow et n'est pas lui-même
attesté : l'étape 3 est le contrôle le plus fort.

## 3. Vérifier la provenance de la compilation

Chaque zip et programme d'installation porte une attestation de provenance de compilation GitHub
(`actions/attest-build-provenance`) : une déclaration signée indiquant que ce fichier précis a été compilé par le
workflow de publication du dépôt à partir d'un commit donné. Sur un poste connecté à internet, avec la CLI GitHub :

```powershell
gh attestation verify .\rv-timeline-0.1.0-windows-x64.zip --repo Panacota96/rv-timeline
gh attestation verify .\rv-timeline-0.1.0-windows-x64-setup.exe --repo Panacota96/rv-timeline
```

La sortie nomme le workflow (`.github/workflows/release.yml`) et le commit source ; notez les deux. Pour un
laboratoire isolé, vérifiez sur un poste connecté et transportez les fichiers vérifiés sur un support protégé en
écriture (la CLI GitHub peut aussi télécharger le paquet d'attestation et la racine de confiance pour des contrôles
hors ligne ; voir `gh attestation verify --help`). `SHA256SUMS` et le SBOM ne sont pas attestés.

## 4. Vérifier la signature Authenticode (versions signées)

Le workflow de publication signe `rv-timeline.exe`, `rv-timeline-gui.exe` et le programme d'installation **uniquement
lorsqu'un certificat de signature de code est configuré** pour le dépôt. Les versions sont signées avec le certificat
de signature de code **interne** de Rakvor (« Rakvor Code Signing (internal) », émis par « Rakvor Internal Code Signing
Root CA »). Ce n'est pas un certificat public : Windows ne lui fait confiance que sur les postes où la racine Rakvor
est installée (les ordinateurs portables de Rakvor, puisque l'outil est utilisé localement et n'est pas distribué).
Les auditeurs et les clients vérifient les versions avec les étapes 2–3 et peuvent inspecter la signature avec
l'empreinte de la racine ci-dessous.

Installez la racine une fois par poste Rakvor (PowerShell, en tant qu'utilisateur qui exécute l'outil ; le fichier est
`packaging/signing/rakvor-code-signing-root.cer` dans le dépôt) :

```powershell
# Vérifiez d'abord l'empreinte ; elle doit être exactement :
#   SHA-256 DC9BA1A2FCD4F0633C5214B7CCEB25BED8F3F7D9EBAF111590250CBCAA83DF60
(New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 .\rakvor-code-signing-root.cer).GetCertHashString([System.Security.Cryptography.HashAlgorithmName]::SHA256)
Import-Certificate -FilePath .\rakvor-code-signing-root.cer -CertStoreLocation Cert:\CurrentUser\Root
```

Windows affiche une boîte de confirmation pour la nouvelle racine ; acceptez-la uniquement si l'empreinte correspond.
Sans la racine, `Get-AuthenticodeSignature` indique `UnknownError` (chaîne vers une racine non approuvée) et
SmartScreen peut quand même avertir au premier lancement. Vérifiez :

```powershell
Get-AuthenticodeSignature .\rv-timeline-0.1.0-windows-x64-setup.exe |
    Format-List Status, StatusMessage, SignerCertificate, TimeStamperCertificate
# après extraction du zip :
Get-AuthenticodeSignature .\rv-timeline.exe, .\rv-timeline-gui.exe | Format-Table Status, Path
```

| Statut | Signification |
| --- | --- |
| `Valid` | Signé et intact ; le signataire doit être « Rakvor Code Signing (internal) » |
| `UnknownError` | Signé, mais la racine Rakvor n'est pas installée sur ce poste (installez-la comme ci-dessus) |
| `NotSigned` | La version a été compilée sans certificat de signature : appuyez-vous sur les étapes 2–3 ; Windows SmartScreen avertira |
| `HashMismatch` / autre | Arrêtez : le fichier a été modifié après sa signature |

Avec le Windows SDK, `signtool verify /pa /v rv-timeline.exe` donne la chaîne complète.

## 5. Installer

### 5a. Zip portable

```powershell
# seulement après les étapes 2–4
Unblock-File .\rv-timeline-0.1.0-windows-x64.zip
Expand-Archive .\rv-timeline-0.1.0-windows-x64.zip -DestinationPath C:\Rakvor\tools\rv-timeline-0.1.0
cd C:\Rakvor\tools\rv-timeline-0.1.0
.\rv-timeline.exe --version
```

Gardez un dossier par version, pour pouvoir relancer une ancienne affaire avec la version exacte consignée dans son
`environment.json`. Facultatif, pour la session en cours seulement : `$env:Path += ";C:\Rakvor\tools\rv-timeline-0.1.0"`.

### 5b. Programme d'installation (par utilisateur, sans administrateur)

Double-cliquez sur `rv-timeline-X.Y.Z-windows-x64-setup.exe` (assistant en anglais, espagnol ou français). Il installe
dans `%LOCALAPPDATA%\Programs\Rakvor\RV Timeline\`, crée un groupe *Rakvor* dans le menu Démarrer (application +
documentation) et propose deux tâches : **Add the rv-timeline command to PATH** (PATH de l'utilisateur, cochée à la
première installation) et une icône sur le bureau. Ouvrez ensuite un **nouveau** terminal pour que le PATH s'applique.

Sans intervention :

```powershell
.\rv-timeline-0.1.0-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS="addtopath"
```

Le programme d'installation copie les exécutables, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs\` et
l'affaire d'exemple (`examples\sample\case\` avec son README) ; les scripts de l'échantillon, les copies altérées et
`expected_timeline.json` sont dans le zip et dans l'arborescence des sources.

<!-- forge:domain -->

### 5c. Bibliothèques natives

Aucune. RV Timeline se compose de deux exécutables autonomes : le hachage, le générateur de PDF, le client RFC 3161 et
le signataire CMS sont compilés à l'intérieur (crates Rust pures, listées dans le SBOM), et le runtime C est lié
statiquement (`.cargo/config.toml`). Il n'y a aucune DLL à vérifier ni à garder à côté des exécutables.
<!-- /forge:domain -->

## 6. Autotest du premier lancement et affaire d'exemple

```powershell
rv-timeline --version
rv-timeline self-test
```

`self-test` affiche `PASS` pour md5, sha1, sha256, sha512, sha3-256 et blake3 (réponses connues pour `"abc"`), code
de sortie 0. Il ne teste que les implémentations d'empreinte. Construisez ensuite la chronologie de l'affaire
d'exemple, un vrai dossier d'affaire écrit par les six outils Rakvor publiés sur des éléments synthétiques
([examples/sample](../examples/sample/README.md), en anglais) :

```powershell
# zip portable ou arborescence des sources : travaille sur une copie (examples\sample\out\case), l'affaire versionnée ne change jamais
.\examples\sample\run.ps1 -Bin .\rv-timeline.exe
```

```bash
examples/sample/run.sh target/release/rv-timeline     # Linux, ou Git Bash
```

```powershell
# programme d'installation (aucun script installé) : construisez sur une copie de l'affaire d'exemple installée
$app = "$env:LOCALAPPDATA\Programs\Rakvor\RV Timeline"
$work = Join-Path $env:TEMP "rv-timeline-check"; Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
Copy-Item -Recurse "$app\examples\sample\case" "$work\case"
rv-timeline build --case-dir "$work\case" --no-timestamp --progress none; $LASTEXITCODE   # 3
rv-timeline verify-case "$work\case"                                                      # OK
```

<!-- forge:domain -->
Le script lance `self-test`, puis `build --hash sha256,md5 --lang all --display-zone America/Bogota`, et échoue sauf
si : `build` sort avec **3** (chaque exécution se vérifie, mais l'échantillon contient des signaux de gravité moyenne et
élevée), `reports\timeline.jsonl` existe et son SHA-256 figure dans l'entrée d'audit `timeline_written`, et
`verify-log` et `verify-case` affichent OK. Résumé attendu (cette version, sortie réelle) :

```text
DONE (to review: excluded runs or medium/high signals)  run <RUN-ID>
  case:     RV-SAMPLE-001
  runs:     verified 7, excluded 0, skipped 0
  events:   154 (zone unknown: 5)  items: 21
  signals:  high 1, medium 5, low 1, info 1
```

Les événements et les signaux exacts sont la vérité de référence de `examples\sample\expected_timeline.json`, obtenue
par un script Python indépendant à partir des sorties des outils eux-mêmes ; `cargo test` les compare dans
l'arborescence des sources.
<!-- /forge:domain -->

Gardez la sortie de la console et le dossier de l'exécution (`examples\sample\out\case\runs\rv-timeline\<RUN-ID>`)
comme trace de cette vérification.

## 7. Usage hors ligne et sur poste isolé

Outre la vérification facultative des versions ([Vérification des versions](#vérification-des-versions)), le **seul**
accès réseau dans le code est la demande d'horodatage RFC 3161 (un HTTP POST d'une empreinte de 32 octets vers la TSA,
[src/core/src/trust.rs](../src/core/src/trust.rs)). Il n'y a ni télémétrie ni contrôle de licence.

| Pour désactiver l'horodatage | Comment |
| --- | --- |
| Une exécution de la CLI | `--no-timestamp` |
| Toutes les exécutions de la CLI sur ce poste / cette session | `$env:RV_NO_TIMESTAMP = "1"` (ou définissez-la comme variable d'environnement de l'utilisateur) |
| GUI | décochez **4. Confiance → Horodatage qualifié** avant *Construire la chronologie* |

Une exécution hors ligne avec l'horodatage activé se termine quand même : elle journalise `timestamp_pending` et le
rapport de statistiques affiche un avertissement. Plus tard, sur une machine qui joint la TSA, lancez
`rv-timeline timestamp <dossier des journaux>` (il revérifie la chaîne, puis ajoute `timestamp_obtained`). Pour
utiliser une TSA interne ou qualifiée, passez `--tsa-url` (voir
[admissibility.md](admissibility.md#63-eidas--regulation-eu-9102014-as-amended-by-eu-20241183-time-stamps), en
anglais). Malgré le libellé de l'application, cet horodatage n'est qualifié au sens d'eIDAS que si l'adresse de la TSA
est celle d'un prestataire de services de confiance qualifié (QTSP) inscrit sur une liste de confiance de l'UE ;
l'adresse par défaut (DigiCert) ne l'est pas. Le système d'exploitation n'impose pas la restriction réseau ; sur un
poste connecté, une règle sortante du Pare-feu Windows pour `rv-timeline.exe` / `rv-timeline-gui.exe` n'autorisant que
l'hôte de la TSA l'impose.

## 8. Compiler à partir des sources pour les auditeurs

### Chaîne d'outils

| Élément | Version |
| --- | --- |
| Rust | Fixée par [rust-toolchain.toml](../rust-toolchain.toml) : **1.97.0** avec rustfmt et clippy ; `rustup` l'installe et la sélectionne automatiquement dans l'arborescence des sources. `Cargo.toml` déclare `rust-version = "1.88"` (édition 2024) comme minimum. Pour reproduire exactement une version publiée, utilisez le compilateur consigné dans le `environment.json` de cette version → `tool.rustc` (p. ex. `rustc 1.97.0 (2d8144b78 2026-07-07)`). |
| Éditeur de liens Windows | Visual Studio 2022 Build Tools, charge de travail *Desktop development with C++* (MSVC + Windows SDK) ; cible `x86_64-pc-windows-msvc`. Le CRT statique est défini dans `.cargo/config.toml`. |
| Linux | Aucun paquet système n'est nécessaire pour compiler la CLI. |
| Facultatif | Python 3.12 avec `blake3 jsonschema pyhanko` pour les vérificateurs indépendants et les tests de confiance (`RV_TEST_PYTHON=python`). |

### Compilation

```powershell
git clone https://github.com/Panacota96/rv-timeline.git
cd rv-timeline
git checkout v0.1.0                       # l'étiquette de la version examinée
rustc --version                           # doit afficher la 1.97.0 fixée
cargo build --release --locked -p rv-timeline-cli -p rv-timeline-gui
.\target\release\rv-timeline.exe self-test
.\examples\sample\run.ps1 -Bin .\target\release\rv-timeline.exe
cargo test --workspace --locked            # tests unitaires + d'intégration (les tests de confiance sont ignorés sans pyhanko)
```

```bash
# Linux
cargo build --release --locked -p rv-timeline-cli
target/release/rv-timeline self-test && examples/sample/run.sh target/release/rv-timeline
run=$(ls examples/sample/out/case/runs/rv-timeline | tail -n 1)
python3 tests/verify_chain.py examples/sample/out/case/runs/rv-timeline/$run/logs
# entre profils : un dossier d'affaire écrit par le profil Python doit se vérifier avec cette version
python3 tests/golden/unpack.py tests/golden/case-by-python.zip.b64 /tmp/golden
target/release/rv-timeline verify-case /tmp/golden/CASE-GOLDEN
```

`--locked` refuse de compiler si `Cargo.lock` devait changer : l'ensemble des dépendances est donc celui listé dans
`environment.json` → `dependencies` et dans `sbom.cdx.json`. La version du produit vient de `version.txt` ; les
versions des crates dans `Cargo.toml` restent fixes, si bien qu'une version publiée ne modifie jamais le fichier de
verrouillage.

### Reproduire les empreintes d'une version

Soyez précis sur ce qui peut ou non correspondre bit à bit dans cette version (lacune G22) :

| Artefact | Identique bit à bit à la version publiée ? | Comment le vérifier |
| --- | --- | --- |
| Fichiers de `docs/`, `examples/` | Oui (depuis git ; fins de ligne LF sauf `*.ps1`, `*.iss`) | `git ls-files` + `Get-FileHash` face au zip extrait |
| `rv-timeline.exe`, `rv-timeline-gui.exe` | **Non garanti** : les chemins ne sont pas réécrits et l'en-tête PE porte des données de l'édition de liens. Le compilateur est celui fixé dans `rust-toolchain.toml` (les deux workflows lancent `rustup toolchain install`, qui lit ce fichier ; confirmez avec `environment.json` → `tool.rustc` d'une exécution de la version) | L'attestation de provenance (étape 3) lie le binaire publié au workflow et au commit ; comparez ensuite le comportement (ci-dessous) |
| zip, programme d'installation | Non (horodatages de l'archive) | Attestation (étape 3) |

**Équivalence fonctionnelle** : construisez l'affaire d'exemple avec le binaire publié et avec votre compilation
(chacun sur sa propre copie de `examples/sample/case`), puis comparez les chronologies. `timeline.jsonl` ne contient
aucune valeur propre à l'exécution, les deux fichiers doivent donc avoir le **même SHA-256** ; les signaux doivent
aussi être identiques :

```bash
sha256sum <release-copy>/runs/rv-timeline/*/reports/timeline.jsonl <your-copy>/runs/rv-timeline/*/reports/timeline.jsonl
python - <release-copy>/runs/rv-timeline/*/reports/statistics.json <your-copy>/runs/rv-timeline/*/reports/statistics.json <<'EOF'
import json, sys
a, b = (json.load(open(p, encoding="utf-8"))["timeline"]["signals"] for p in sys.argv[1:3])
strip = lambda s: [(x["code"], x["severity"], x["events"], x["params"]) for x in s]
print("identical signals" if strip(a) == strip(b) else "DIFFERENT signals")
EOF
```

## 9. Emplacement des fichiers

| Quoi | Emplacement |
| --- | --- |
| Programme (installation) | `%LOCALAPPDATA%\Programs\Rakvor\RV Timeline\` (`rv-timeline.exe`, `rv-timeline-gui.exe`, `docs\`, `examples\sample\case\`, `unins000.exe`) |
| Programme (portable) | le dossier que vous avez extrait |
| Entrée du PATH (tâche du programme d'installation) | variable d'environnement de l'utilisateur `Path` (`HKCU\Environment`) |
| Sorties de la construction | toujours dans le dossier de l'affaire : `<CASE>\runs\rv-timeline\<RUN-ID>\` (`logs\`, `reports\`) ; `--out` est accepté et ignoré |
| Dossier de l'affaire | créé par rv-hashinv à la réception (`case.json`, `case-log.jsonl`, `evidence\`, `runs\`) ; rv-timeline en demande un existant |
| Réglages de la GUI | non conservés : chaque lancement repart des valeurs par défaut ; chaque modification faite avant une exécution est consignée dans le journal d'audit de cette exécution (`ui_*`) |
| Certificat de signature | là où vous le gardez ; seuls son chemin, son sujet et son empreinte SHA-256 sont journalisés, jamais le mot de passe |
| Données locales, caches, fichiers temporaires | aucun |

## 10. Désinstaller

- **Programme d'installation :** *Paramètres → Applications → Applications installées → RV Timeline → Désinstaller*,
  ou lancez `"%LOCALAPPDATA%\Programs\Rakvor\RV Timeline\unins000.exe"`. Il supprime les fichiers installés et les
  raccourcis. **L'entrée du PATH de l'utilisateur n'est pas supprimée** dans cette version ; supprimez-la avec :

  ```powershell
  $dir = "$env:LOCALAPPDATA\Programs\Rakvor\RV Timeline"
  $p = [Environment]::GetEnvironmentVariable("Path", "User").Split(";") | Where-Object { $_ -and $_ -ne $dir }
  [Environment]::SetEnvironmentVariable("Path", ($p -join ";"), "User")
  ```

- **Portable :** supprimez le dossier.
- **Conservés volontairement** (dans les deux cas) : les sorties des exécutions et les dossiers d'affaire (pièces de
  l'affaire). Gardez le zip de la version et `SHA256SUMS` de chaque version utilisée dans une affaire, pour pouvoir la
  relancer.

## 11. Dépannage de l'installation

| Symptôme | Cause et solution |
| --- | --- |
| SmartScreen « Windows a protégé votre ordinateur » (éditeur inconnu) | SmartScreen juge un fichier sur la **réputation** d'un certificat de confiance publique ; la racine interne Rakvor n'en est pas un, donc l'avertissement apparaît même lorsque la signature est `Valid` (et toujours quand elle est `NotSigned`). Uniquement après réussite des étapes 2–4 : *Informations complémentaires → Exécuter quand même*, ou retirez d'abord la marque de fichier téléchargé avec `Unblock-File .\<fichier>` (sur le zip, **avant** de l'extraire). L'avertissement ne disparaît définitivement qu'avec un certificat public (voir `docs/release-process.md` §5). |
| `rv-timeline` n'est pas reconnu | La tâche PATH n'a pas été choisie, ou le terminal a été ouvert avant l'installation : ouvrez un nouveau terminal ou utilisez le chemin complet. |
| `self-test` affiche `FAIL` | N'utilisez pas cette compilation pour des éléments de preuve ; retéléchargez et refaites les étapes 2–4. |
| Le résumé de l'échantillon diffère de l'étape 6 | Mauvaise version ou affaire d'exemple modifiée ; lancez `rv-timeline verify-case examples\sample\case` et comparez `environment.json` avec les notes de version. |
| Toutes les exécutions de l'échantillon sont exclues avec `unsupported_version` | La version lit d'autres versions d'outils que celles avec lesquelles l'échantillon a été écrit ; utilisez la version correspondante. |
| Fenêtre de la GUI vide ou très lente sur une machine virtuelle | Sans pilote GPU, le rendu logiciel est utilisé ; donnez plus de CPU à la machine virtuelle. |
| La compilation à partir des sources télécharge un autre compilateur | C'est attendu : rustup installe la 1.97.0 fixée dans `rust-toolchain.toml`. Hors ligne, installez-la au préalable (`rustup toolchain install 1.97.0 --profile minimal`). |

## Vérification des versions

Une version plus récente est-elle publiée ? L'outil peut vous le dire ; il ne se met jamais à jour tout seul.

| | |
| --- | --- |
| Quand | L'application de bureau vérifie une fois au démarrage, en arrière-plan (un bandeau avec la page de la version n'apparaît que lorsqu'une version plus récente existe). La CLI ne vérifie qu'avec `rv-timeline update-check` (`--json` pour les scripts ; sortie 0 = dernière, 3 = version plus récente, 1 = vérification impossible). Aucune autre commande ne contacte le réseau pour cela. RV Hub vérifie chaque outil qu'il liste. |
| Ce qui est envoyé | Un HTTPS GET de `https://github.com/Panacota96/rv-timeline/releases/latest` (la redirection est lue, pas suivie) avec `User-Agent: rv-timeline/<version>` et aucun autre en-tête, cookie ni paramètre : rien sur l'affaire, les éléments, l'expert ou le poste. |
| Ce que cela fait | Cela nomme la version plus récente et sa page. Rien n'est jamais téléchargé ni installé : téléchargez la version et vérifiez-la (`SHA256SUMS`, chaîne Authenticode jusqu'à la racine Rakvor) comme dans [Vérifier le téléchargement](#2-vérifier-le-téléchargement) avant usage. |
| Audit | La vérification ne fait pas partie d'une exécution et n'est inscrite dans aucun journal d'audit ; une vérification en échec ou lente (hors ligne, délai de 5 s) ne bloque jamais l'outil. |
| La désactiver | `RV_NO_UPDATE_CHECK=1` (toute valeur sauf vide ou `0`), ou le fichier `update-check-off` dans `%APPDATA%\Rakvor` (écrit par le réglage de RV Hub) : désactivée pour chaque outil Rakvor de ce poste. |
| Code | [src/core/src/update.rs](../src/core/src/update.rs) (partagé, identique octet pour octet, par chaque outil Rakvor) |
