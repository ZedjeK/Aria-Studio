# Fiche projet : Aria Studio

Ce que cette appli a de propre. À relire avant toute modification, et à tenir à jour quand l'appli change. Relevée le
2026-11-26 sur le code de la version 3 (Rust et Tauri 2), alors sur la branche `refonte/v3`, devenue `main`, puis relue en
partie le 2026-12-24 ; chaque ligne renvoie au fichier qui fait foi, et ce qui n'a pas pu être lu est écrit
« non vérifié ». La v2 (Python) est sous le tag `v2.4.0` : les écarts entre les deux fiches sont à la fin.

| | |
| --- | --- |
| Nom | Aria Studio (dépôt `ZedjeK/Aria-Studio`, exe `Aria-Studio.exe`, identifiant `io.github.zedjek.aria-studio`) : `coeur/src/identite.rs`, `appli/tauri.conf.json`. |
| Promesse | Un studio de génération d'images et de vidéos 100 % local : un LLM local écrit le prompt, ComfyUI le tourne, dans une fenêtre à lui, sans navigateur. |
| Topics GitHub | `comfyui` `llama-cpp` `image-generation` `video-generation` `text-to-image` `local-ai` `offline` |
| Capture du README | `docs/capture.png` : la page Scénario avec le logo de la cartouche (exe construit sur la branche de la PR 399, 3.0.0 + cartouche), prise dans Windows Sandbox le 2026-12-19 avec un profil neuf, la fenêtre seule rognée : ni chemin ni nom de profil. À refaire avec des créations de démonstration quand l'auteur en aura. |
| Symbole du logo | Un cadre d'image avec le triangle de lecture (`docs/symbole.svg`, décision 0016), choisi par l'auteur le 2026-12-18 parmi trois dessins (un clap, ce cadre, un objectif). Le A de la famille est celui du modèle (`docs/logo.svg`, qui ne se modifie pas). `tools/icone.ps1` assemble la cartouche (`docs/cartouche.svg`), la mini-cartouche (`docs/icone.svg`) et l'aperçu GitHub (`docs/apercu-github.svg`), puis en tire `appli/icons/icon.ico`, `interface/src/logo.svg` (le menu), `docs/logo.png` et `docs/apercu-github.png`. |
| Fond animé | Le motif par défaut du modèle : des points qui traversent la zone des pages, avec les règles et les réglages du socle (actif d'office, vitesse normale, 2 à 5 éléments par passage par défaut, de 1 à 12). Zone des pages seulement, jamais sous le menu ; en pause quand la fenêtre est réduite ou rangée dans l'icône (signal du socle, que WebView2 ne donne pas à la page), en image fixe si Windows demande moins d'animations. Réglages : Paramètres → Fond animé, gardés dans `reglages.json`, section `fond` (`actif`, `vitesse`, `minimum`, `maximum`). Studio n'a plus de motif à lui : la grille de points allumée par des gouttes des versions d'essai est retirée (voir les écarts). |
| Stack | Rust 1.100.0, édition 2024 (`rust-toolchain.toml`, `Cargo.toml`) ; fenêtre Tauri 2.13 sur WebView2 ; interface Svelte 5.61, TypeScript 7.1, Vite 8.4 (`interface/package.json`) ; HTTPS par `ureq` avec les certificats de Windows (`appli/Cargo.toml`), WebSocket par `tungstenite` (`coeur/Cargo.toml`) ; YAML par `serde-saphyr`. Moteurs téléchargés : ComfyUI portable v0.42.1, llama.cpp b11734 et le fork PrismML (`catalogue/moteurs.yaml`). Un seul exe, rien à extraire au lancement (`build.ps1`). |
| Droits administrateur | Non. Aucune élévation dans le code ni dans le build : `appli/build.rs` et `appli/Cargo.toml` ne demandent aucun niveau d'exécution (recherche de `requireAdministrator` sans résultat) ; le manifeste Windows que Tauri ajoute à l'exe n'a pas été relu : non vérifié. |
| Démarrage automatique | Désactivé par défaut. « Démarrer avec Windows » (menu de l'icône, ou Paramètres → Démarrage) écrit la valeur « Aria Studio » sous la clé `Run` de l'utilisateur (`HKCU`), vers l'exe en cours, avec `--silencieux` : l'icône seule, sans fenêtre. L'état est relu dans le registre à chaque affichage, une désactivation faite dans Windows est respectée ; après une installation, la valeur vise l'exe installé. Ni tâche planifiée, ni service (module `demarrage_auto` du socle `aria-coeur`, menu de l'icône du socle). |
| Installation par l'exe | Oui, celle du socle (décision 0008). Lancé depuis un zip décompressé (avec son `fichiers.txt` à côté), l'exe propose « Installer » : installer copie ce que liste `fichiers.txt` (l'exe, `LICENCES-TIERS.txt`, `BUILDINFO.txt`) dans `%USERPROFILE%\.Aria-Studio\programme`, sans la marque « téléchargé depuis Internet », garde la version d'avant dans `sauvegardes\versions\` (une v2 installée est gardée entière dans `programme.precedent\`), puis relance depuis là. Pas de proposition depuis `programme\` ; refuser la proposition ferme l'appli, sans rien installer. Lancé depuis l'aperçu du zip de l'Explorateur (l'exe seul, sans `fichiers.txt`) ou depuis un zip décompressé à moitié, il dit de décompresser d'abord et s'arrête (`aria_coeur::installation::lancement`, `aria_coeur::fenetre`). Le raccourci du Bureau est une case décochée d'office. Plus de « Lancer sans installer » ni de mode portable : voir les écarts. |
| Port local | Aucun port pour l'interface : la fenêtre parle à l'exe par le canal interne de Tauri, pas par HTTP (`appli/tauri.conf.json` : la CSP est `default-src 'self' ipc:`, sans `connect-src`). ComfyUI sur `127.0.0.1:8195` et llama-server sur `127.0.0.1:8095` (`coeur/src/comfy.rs`, `coeur/src/llama.rs`), sans `--enable-cors-header`. Le canal du MCP écoute sur `127.0.0.1`, sur un port choisi par Windows à chaque lancement (`coeur/src/mcp.rs`). `docs/PORTS.md` du dépôt modèle liste 8095 et 8195 pour Aria Studio, qui concordent, mais aussi 8075, que la v3 n'écoute plus : à retirer là-bas. |
| Données de l'utilisateur | `%USERPROFILE%\.Aria-Studio` : `reglages.json` (tous les réglages et choix, au format du socle : ceux de Studio sous la clé `appli` ; le `reglages.json` d'une v2 est converti une seule fois au lancement, après copie dans `sauvegardes\reglages-avant-socle-….json`), `journal.json` (les 500 dernières opérations, au format du socle ; le journal d'une v2 est converti une seule fois au lancement, après copie dans `sauvegardes\journal-avant-socle-….json`), `sauvegardes\` (une copie de `reglages.json` avant chaque changement, les 20 dernières ; `versions\` : la version d'avant du programme), `cache\` (ce qui se recalcule, le cache de WebView2, `cache\comfyui\`, `cache\session.json` du MCP, `cache\mise-a-jour\`), `secrets\`, `data\` (rushes, clips, séquences, voix, personnages, castings, journaux des moteurs), `modeles\`, `moteurs\`, `programme\`. (module `donnees` du socle `aria-coeur`, `coeur/src/emplacements.rs`). |
| Données secrètes | Les clés Civitai et Hugging Face, saisies dans Réglages → Emplacements et clés. Chiffrées par DPAPI pour le compte de l'utilisateur (avec le nom de l'exe comme entropie), un fichier `.dpapi` par secret dans `secrets\` ; jamais en clair dans `reglages.json`, le journal ni les sauvegardes, jamais renvoyées à l'interface (qui ne reçoit que l'origine de la clé) ni au LLM (`aucun_secret_ne_part`). Les clés de la v2 (Gestionnaire d'identification Windows, cibles `Aria-Studio/civitai` et `Aria-Studio/huggingface`) sont recopiées dans `secrets\` au lancement, sans rien retirer du coffre Windows. Repli : variables `CIVITAI_TOKEN` et `HF_TOKEN`. La protection ne joue pas contre un programme lancé sous le même compte Windows (module `secrets` du socle `aria-coeur`, `coeur/src/cles.rs`, `coeur/src/expliquer.rs`). |
| Écritures hors du dossier de données | Voir la liste ci-dessous. |
| Connexions sortantes | Voir la liste ci-dessous. |
| Composants tiers embarqués | Dans l'exe : les polices Space Grotesk et IBM Plex Mono (SIL OFL 1.1), le chargeur WebView2 (`webview2-com`, licence Microsoft), les graphes de workflow dérivés des modèles de ComfyUI (MIT, Comfy Org), les crates compilées dans l'exe et les paquets npm de l'interface. Téléchargés à la demande : ComfyUI, llama.cpp, le fork PrismML de llama.cpp (épinglés dans `catalogue/moteurs.yaml`, avec leur SHA-256), les modèles et les LLM, chacun sous sa licence. Tout est dans `LICENCES-TIERS.txt`, que `tools/licences-tierces.ps1` régénère et que `tools/tester.ps1` contrôle. |
| Budget | Exe : 11,0 Mo (10,5 Mio, 11 015 168 octets) pour la 3.0.1 (`build.ps1` du 2026-12-19) ; le zip publié de la 3.0.2 pèse 5 152 129 octets. Délai d'ouverture : la fenêtre apparaît à 0,3 s et son contenu est dessiné à 0,6–0,7 s, sur le PC de l'auteur (5 lancements, profil jetable, mesuré avant la 3.0.2) ; dans Windows Sandbox, 2,2 à 8,9 s pour la 3.0.2 (le bac est irrégulier). Au repos, zip publié de la 3.0.2 dans Windows Sandbox, après deux minutes : 191 Mo privés, 547 Mo d'ensemble de travail, 8 processus, processeur 0,02 % (issue « Recette v3.0.2 »). Aucun plafond n'est fixé. |
| Réussite de la v0.1 | À partir du zip, sur une machine propre : lancer `Aria-Studio.exe`, installer ComfyUI et un LLM depuis l'assistant, puis produire une image depuis le Scénario, sans toucher à un fichier ni à une ligne de commande. Critère fixé par l'auteur le 2026-11-13 pour la v2, repris pour la v3 ; pas encore mesuré sur une machine propre (`docs/migration/ESSAI-V3.md`, essai rapide). |

## Écritures hors du dossier de données

- **Registre Windows** : la valeur « Aria Studio » de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, seulement si
  « Démarrer avec Windows » est coché (décoché d'office) ; décocher la retire (module `demarrage_auto` du socle). « Désinstaller »
  la retire aussi, avec sa trace `StartupApproved`, mais seulement si elle lance cette appli : l'entrée d'une v2
  installée à côté reste (module `desinstallation` du socle). Le rangement de l'ancienne version (Paramètres), avec
  l'accord de l'utilisateur, retire aussi la valeur « Aria Studio » de la v2 et la note dans
  `sauvegardes\ancienne-version-<date>\demarrage.json` (module `ancienne_version` du socle).
- **Inscription des notifications** : `HKCU\Software\Classes\AppUserModelId\Aria.Studio` (le nom « Aria Studio » et
  l'icône), écrite à la première notification, retirée par « Désinstaller » (`aria_coeur::fenetre::notifications`).
- **Raccourci du Bureau** : « Aria Studio.lnk », seulement si la case est cochée à l'installation (décochée d'office).
  Bureau de l'utilisateur seulement, vers `programme\Aria-Studio.exe` ; un raccourci déjà là n'est mis à jour que si la case
  « Mettre à jour le raccourci du Bureau » est cochée (module `installation` du socle).
- **Désinstallation** (Paramètres → Installation → « Désinstaller ») : elle retire le démarrage, le raccourci du Bureau s'il pointe vers
  l'appli, puis `programme\` (tout de suite si l'exe en cours n'en vient pas, sinon par une copie de l'exe rangée dans
  `cache\desinstallation\`, lancée avec `--finir-desinstallation <pid>`, qui attend la fermeture de l'appli ; code de la
  copie : `aria_coeur::fenetre::desinstallation::finir`). Les données restent ; avec la case « Supprimer aussi mes
  données » (décochée d'office), la copie efface `%USERPROFILE%\.Aria-Studio` (moteurs compris s'ils y sont),
  seulement si le dossier porte bien ce nom dans le profil. Le dialogue nomme ce qui part (`Appli::contenu_des_donnees`, `appli/src/main.rs`). Les modèles restent toujours : `modeles\`, et un dossier
  choisi à côté ; s'ils sont mêlés au reste des données, l'effacement est refusé (`coeur/src/modeles_gardes.rs`,
  `appli/src/gardes.rs`, par `Appli::garder_a_l_effacement` et `garder_selon` du socle). Le
  dossier des modèles choisi ailleurs n'est jamais touché. `programme.precedent\` (la v2 gardée) n'est jamais supprimé à
  part : le bilan le signale.
- **Diagnostic** (Journal → Exporter le diagnostic) : un texte copié dans le presse-papiers, jamais envoyé. C'est celui du
  socle ; Studio déclare ses réglages propres privés (`Appli::diagnostic_sans_reglages_propres`, `appli/src/main.rs`) :
  le diagnostic n'en donne que les noms (mots du filtre de sécurité, phrases témoins, favoris, chemins), et remplace les
  lignes du journal qui en citent les valeurs. Le reste du journal y est tel quel. Studio n'y écrit
  ni titre de séquence, ni nom de dossier de rushes, ni chemin du ComfyUI choisi, ni nom d'un modèle déposé à la main
  (décision 0022) ; il y garde le nom des modèles pris chez une source, et un message d'erreur peut citer un chemin :
  l'utilisateur relit le texte avant de le coller.
- **Dossier des modèles** choisi par l'utilisateur (Réglages → Emplacements et clés, `emplacements.modeles`). Sa corbeille
  vit dedans, dans `.corbeille\` : un modèle supprimé y est renommé (`coeur/src/collection.rs`). La v3 crée dans ce dossier les dossiers de
  famille qui manquent (`<nature>\<Famille>\modeles`, `loras`…, `coeur/src/modeles.rs`).
- **Mise à jour intégrée** : elle remplace l'exe et ses fichiers là où il tourne. Installée, c'est `programme\` ; lancée
  depuis un zip décompressé, c'est le dossier de l'exe, hors du dossier de données. La version d'avant est gardée dans
  `sauvegardes\versions\` (module `mise_a_jour` du socle). Elle est refusée pendant un rendu, une écriture du LLM ou
  l'installation d'un moteur ; un téléchargement de modèle ne la retient pas (`Appli::empecher_mise_a_jour`,
  `appli/src/main.rs`).
- **ComfyUI externe** (« J'ai déjà ComfyUI ») : Aria n'écrit rien dans son dossier. Elle le lance avec ses dossiers
  d'entrées, de sorties et de temporaires dans `cache\comfyui\` : les entrées et les temporaires y sont vidés avant chaque
  lancement, une sortie est effacée dès qu'Aria l'a récupérée (`coeur/src/comfy.rs`). ComfyUI peut encore écrire lui-même
  dans son dossier `user\`, et recréer `input\` s'il manque : non vérifié en détail.
- **Les moteurs eux-mêmes** (ComfyUI, llama-server, leur Python) peuvent écrire dans `%TEMP%` ou un cache : non vérifié.
- **Notifications Windows** (la fin d'une image, d'une retouche, d'un clip, d'une séquence ou d'un casting) : une
  notification locale de Windows (WinRT), qui ne passe par aucun réseau, sans son. Elle n'est pas montrée quand la fenêtre
  d'Aria est devant. Le choix (`notifications`) vit dans `reglages.json` (Paramètres → Notifications) ; l'inscription
  auprès de Windows est dans le registre (voir plus haut) (`aria_coeur::fenetre::notifications`,
  `appli/src/notifications.rs`).
- **L'Explorateur et le navigateur** sont lancés, sans rien écrire, pour ouvrir un dossier d'Aria ou la page d'une release
  ou d'un modèle (`appli/src/lieux.rs`, mise à jour du socle).
- **Le cache de WebView2** est dans `cache\` du dossier de données (test `le_cache_de_webview2_est_dans_le_dossier_de_donnees`
  du module `donnees` du socle `aria-coeur`) ; que WebView2 n'écrive rien d'autre ailleurs : non vérifié.

Rien dans `%APPDATA%`, `%LOCALAPPDATA%`, une tâche planifiée ou un service, dans le code d'`appli/` et de `coeur/` ; dans le
registre, seulement la valeur de démarrage et l'inscription des notifications ci-dessus (et, au rangement d'une v2, le
retrait de son entrée de démarrage).

## Connexions sortantes

Toutes en HTTPS, avec les certificats et le proxy de Windows (`aria_coeur::http`, `appli/src/telechargements.rs`,
`appli/src/moteurs.rs`), sous l'agent `Aria-Studio/<version>`. Les redirections de ces hôtes vers leurs serveurs de fichiers
sont suivies, sans liste d'hôtes dans le code ; l'empreinte SHA-256 fait foi.

| Destination | Pourquoi | Quand |
| --- | --- | --- |
| `api.github.com` (`/repos/ZedjeK/Aria-Studio/releases/latest`) | Chercher une nouvelle version. Une requête anonyme, rien d'autre. Une préversion ou un brouillon n'est jamais retenu. | Au lancement, puis une fois par jour tant que l'appli reste ouverte ou dans son icône (une recherche ratée se refait l'heure suivante), si « Chercher une nouvelle version au lancement, puis une fois par jour » est coché (Paramètres → Mises à jour, coché d'office) ; bouton « Vérifier maintenant ». |
| `github.com` (`/ZedjeK/Aria-Studio/releases/download/…`, puis le serveur de fichiers de GitHub) | Mise à jour intégrée : télécharger le zip de la dernière release ; sa taille (500 Mo au plus) et son SHA-256 sont ceux annoncés par GitHub, et ce qu'il devient décompressé est plafonné à 2 Go, compté sur les octets réellement écrits (`coeur/src/mises_a_jour.rs`). Adresse refusée si elle ne commence pas par ce préfixe. | Sur le clic « Installer la mise à jour », après confirmation. |
| `github.com` (releases de ComfyUI, de llama.cpp et de PrismML, adresses de `catalogue/moteurs.yaml`) | Télécharger les moteurs ; SHA-256 vérifié contre le catalogue. | Sur clic (assistant, Réglages → Moteurs). |
| `huggingface.co` (`/api/models/…`, `/<dépôt>/resolve/…`, `/<dépôt>/raw/…/README.md`, `/api/whoami-v2`) | Recherche de modèles, fichiers et README d'un dépôt, téléchargement des modèles et des LLM (SHA-256 des fiches), test de la clé. | Sur action de l'utilisateur (recherche, téléchargement, lien collé, « Tester »). |
| `civitai.com` (`/api/v1/…`, `/api/download/models/…`, `/api/v1/me`) | Recherche, fiches (mots déclencheurs, force des LoRA), téléchargement, test de la clé, « Retrouver les sources » par empreinte SHA-256. | Sur action de l'utilisateur. |
| `image.civitai.com` | Vignettes des résultats de recherche, lues par l'exe (la CSP de la fenêtre n'accepte que `'self'` et `blob:`), seulement si l'adresse commence par `https://image.civitai.com/`. | Quand l'utilisateur ouvre la recherche de modèles. |
| `127.0.0.1` | ComfyUI (HTTP et WebSocket), llama-server et le canal du MCP : pas une sortie du PC. | En marche. |

`civitai.red` n'est jamais appelé par Aria : seule la page d'un modèle à contenu adulte est ouverte dans le navigateur
(`coeur/src/decouvrir.rs`, `page_civitai`) ; un lien `civitai.red` collé est lu par l'API de `civitai.com`.

Aucune télémétrie, rien n'est envoyé à l'auteur. Dans la fenêtre, SmartScreen (socle) et le correcteur orthographique
du navigateur (`interface/index.html`) sont coupés depuis la v2.11.0. Ce qui n'est pas vérifié : les appels éventuels de
ComfyUI et de llama-server eux-mêmes ; les autres appels de WebView2 (le moteur web de Microsoft) vers Microsoft ; la
façon dont `ureq` suit une redirection vers un autre hôte au-delà de ce que dit le commentaire de
`appli/src/telechargements.rs` (la clé n'est pas renvoyée).

**Serveur MCP pour Claude** (`Aria-Studio.exe --mcp`, à déclarer soi-même dans Claude, commande dans Réglages → Claude
(MCP)) : pas une connexion d'Aria. Claude lance l'exe et lui parle sur l'entrée et la sortie standard ; le relais lit le port
et le jeton dans `cache\session.json` et n'appelle que le canal local d'Aria sur `127.0.0.1`. Aucun port ni secret en plus.
Ce que ses outils rendent (état, prompts écrits, fiches des images : idée, prompt, modèle, seed) part ensuite vers Claude,
donc vers le compte Claude de l'utilisateur ; les images elles-mêmes ne sont pas rendues, seulement leur chemin. Outils
limités à lire, écrire un prompt et lancer un rendu : rien ne supprime, ne déplace, ne règle ni n'installe
(`coeur/src/mcp.rs`, `appli/src/mcp.rs`).

## Écarts connus au contrat des applis Aria

Ils sont décrits ici pour que personne ne les découvre par accident ; chacun est traité par une PR à part ou fera l'objet
d'une dérogation écrite.

- **Fond animé** : Studio n'a plus de motif propre. Le motif par défaut du modèle (des points qui traversent la zone)
  remplace la grille de points allumée par des gouttes des versions d'essai : `MotifFond` du socle dessine un élément à
  la fois, sur une traversée, et ne peut pas porter une grille ni l'orange. Retrouver le dessin demande un fond complet
  dans `Fenetre`, donc une version du modèle. Le code des gouttes reste dans l'historique du dépôt (`FondGouttes.svelte`,
  `gouttes.ts`, avant la bascule).
- **Tout se restaure** : Studio copie `reglages.json` avant chacun de ses changements, mais la page Journal ne sait pas
  restaurer ces copies (elle les liste « à restaurer à la main » ; la v2 avait Réglages → Historique) : voir
  « Sauvegardes » plus bas. Le journal ne se restaure pas non plus.
- **Clés de la v2** : elles sont recopiées dans `secrets\`, mais l'entrée du Gestionnaire d'identification Windows reste
  en place (hors du dossier de données) et aucune commande ne la retire encore ; elle ne devait l'être qu'avec l'accord
  de l'utilisateur.
- **Réseau local** : pas de serveur web, donc ni `Host`, ni `Origin`, ni CORS à contrôler pour l'interface. Le canal du
  MCP écoute sur la boucle locale seulement et exige un jeton neuf à chaque lancement, mais ce jeton est lisible dans
  `cache\session.json` par un programme du même compte. Dérogation technique, comme en v2 : ComfyUI n'a aucune option de clé
  d'accès ; il garde son refus des autres sites du navigateur (Aria ne lui passe jamais `--enable-cors-header`, un test le
  vérifie), mais un programme local peut lui parler. llama-server reçoit une clé neuve à chaque démarrage
  (`LLAMA_API_KEY`, jamais écrite).
- **Mises à jour** : l'exe vérifie la taille et le SHA-256 annoncés par GitHub, pas l'attestation de provenance (la
  provenance repose sur le compte de l'auteur, les releases immuables et l'attestation jointe ; le README le dit). La
  release 3.0.2 est marquée immuable par l'API de GitHub (relu le 2026-12-24), et l'attestation de son zip a été vérifiée
  avec `gh attestation verify` à sa recette.
- **Installation par l'exe** : le vrai clic sur « Installer » et le raccourci du Bureau ont été essayés dans Windows
  Sandbox (issue « Recette v3.0.2 ») ; le raccourci n'a pas de test automatique dans Studio. La vérification des droits du
  dossier n'est pas faite, et le contrat ne l'exige pas : l'appli n'est jamais élevée.
- **Pont de mise à jour depuis la v2** : essayé dans Windows Sandbox depuis une vraie v2.4.0 installée, par son bouton,
  avec un faux GitHub local (`docs/releases/v3.0.0.md`) ; jamais sur une v2 d'un vrai PC, ni rejoué avec le zip de la
  3.0.2.
- **Essais réels** : le 2026-12-13 sur `3.0.0-essai.3` (RTX 4080 SUPER, moteurs et modèles d'une v2), image, retouche avec
  consigne traduite, clip, écriture et vérification par le LLM. Depuis (`docs/releases/v3.0.0.md`) : un essai de voix, un
  casting d'images et un casting d'écriture sur la même carte, les cinq outils du MCP interrogés directement, et le menu
  de l'icône dans Windows Sandbox. **Jamais essayés en vrai** : contrôle qualité, directions, choisir, expliquer, une
  séquence tournée jusqu'au bout, une voix gardée comme référence d'une séquence, la Retouche au pinceau et le serveur MCP
  branché à Claude Code.

## Écarts au contrat du modèle (socle v2.22.0)

Relevés le 2026-12-05 en comparant `refonte/v3` au dépôt modèle (`ZedjeK/Aria-Modele`, v2.3.0, décisions 0007 à 0014),
puis relus le 2026-12-09 à la montée vers la v2.6.0 (décisions 0015 et 0016) et le 2026-12-11 à la montée vers la
v2.7.0 (décision 0017, sans effet ici : Studio n'est jamais élevée), puis le 2026-12-11 à la montée vers la v2.9.0 (les
commandes du socle sont préfixées `socle_` : aucune de Studio n'est masquée), puis le 2026-12-11 à la bascule sur la
fenêtre du socle (v2.10.0), puis le 2026-12-18 à la montée vers la v2.15.0, puis le 2026-12-19 vers la v2.16.4 et la v2.17.0, cette dernière par la
PR « Monter le socle » du workflow repris du modèle (relevé de `verifier-socle.ps1 -Ref v2.17.0`), puis le 2026-12-22 vers la v2.19.0
(montée faite à la main) et le 2026-12-23 vers la v2.20.0 (« Monter le socle » ; `verifier-socle.ps1 -Ref v2.20.0` :
45 fichiers identiques). Reprises de la v2.20.0 : `avant_de_quitter`, `repeterVisible`, `moteurs::oublier_modele`.
Puis le 2026-12-25 vers la v2.22.0, v2.21.0 comprise (« Monter le socle » ; `verifier-socle.ps1 -Ref v2.22.0` :
51 fichiers identiques). Reprises : `Appli::contenu_des_donnees`, le journal sans nom choisi (décision 0022) et le kit
d'essai au bac (`tools/essai-bac-appli.ps1`). Pas pris : l'écran « en cours » (décision 0024) et le module `corbeille`
(décision 0023).

- **Socle partagé** (décision 0007) : `studio-coeur` (`coeur/`) et `aria-appli` (`appli/`) dépendent de l'`aria-coeur`
  du modèle, épinglé sur le tag `v2.22.0` (`coeur/Cargo.toml`, `appli/Cargo.toml`, avec les fonctions `fenetre` et
  `notifications`). Studio en prend `donnees`, `secrets`, `journal`, `reglages` (son fichier, son format), `Erreur`, la
  version d'essai (`mises_a_jour::{Actuelle, lire_actuelle, SUFFIXE_ESSAI}`, `identite::est_essai_la`), le registre
  commun, la désinstallation et toute la fenêtre. `interface/` est le code de l'appli ; il prend de l'archive
  `aria-interface-2.22.0.tgz` du modèle (`interface/package.json`) la fenêtre (`Fenetre`) et ses composants.
- **Fenêtre du socle** : `appli/src/main.rs` passe par `aria_coeur::fenetre::lancer` et `Appli`. Le socle fait le
  lancement, l'instance unique, `--quitter`, l'installation, la fenêtre, l'icône de notification et son menu, les
  mises à jour, le Journal, les Paramètres, la désinstallation, la surveillance de la fenêtre vide et la boîte d'un
  plantage. Studio y ajoute : un greffon de démarrage (moteurs, Plateau, téléchargements, canal MCP, reprise des clés de
  la v2 : `appli/src/lancement.rs`), les lignes de son menu d'icône (`appli/src/icone.rs`), ses modèles gardés à
  l'effacement (`appli/src/gardes.rs`), ses réglages propres privés dans le diagnostic, et la mise à jour refusée pendant
  un rendu. Le journal et `reglages.json` d'une v2 sont convertis avant tout ce que le socle écrit
  (`convertir_les_anciens_formats`, `appli/src/main.rs`). Studio reste en dehors de `Appli` pour `--mcp` et pour la mise à
  jour demandée par la v2 (`--mise-a-jour`), qui n'ouvrent aucune fenêtre.
- **Ce qui change pour l'utilisateur** : le Journal et les Paramètres sont ceux du socle ; l'état de l'icône est celui du
  socle (trois phrases, plus les lignes ComfyUI, LLM et VRAM de l'ancien menu) ; la pastille « VRAM » remplace
  l'infobulle de la jauge ; le son des notifications, « Lancer sans installer », « Ne plus me proposer », le mode portable
  (`data\` à côté de l'exe, `--portable`) et la reprise d'une v2 pour un essai portable sont retirés. Les restes de la v2
  (`programme.precedent\`, `aria.yaml`, l'entrée de démarrage « Aria Studio ») sont déclarés (`Appli::ancienne_version`,
  `coeur/src/ancienne_v2.rs`) : une fois la reprise notée, les Paramètres proposent de les ranger dans
  `sauvegardes\ancienne-version-<date>\`, avec l'accord de l'utilisateur. Studio écrit lui-même le témoin de reprise
  (`sauvegardes\reprise.json`) sans passer par `Appli::reprendre`, qui copierait tout le dossier de données, modèles et
  moteurs compris.
- **Clients HTTP** : `appli/src/moteurs.rs` et `telechargements.rs` construisent leur client `ureq` à la
  main (fournisseur TLS choisi), au lieu d'`aria_coeur::http::client` ; `clippy.toml` n'a pas la liste
  `disallowed-methods` du modèle (v2.5.0), qui les refuserait.
- **Logo** (décision 0016) : repris le 2026-12-18. `docs/logo.svg` est le A du modèle, `docs/symbole.svg` le symbole de
  Studio et `tools/icone.ps1` celui de la stack `rust-tauri` du modèle (v2.19.0), qui rend avec Microsoft Edge. Le logo du
  menu est `interface/src/logo.svg`, comme dans le modèle (Studio le gardait dans `interface/src/lib/`).
- **Vitrine GitHub** (v2.7.0) : le plan de `tools/vitrine.ps1` a été appliqué le 2026-12-18, à la sortie de la 3.0.0
  (description, site web = la dernière release, sujets ; le sujet `fastapi` de la v2 est aussi retiré). Le script ne
  signale plus que l'image de partage, qui se pose à la main dans les réglages du dépôt, onglet « Social preview » :
  `docs/apercu-github.png`, tirée par `tools/icone.ps1`.
- **Monter le socle** : `monter-socle.yml` et `tools/monter-socle.ps1` sont repris du modèle (v2.19.0, avec l'étape
  « Fichiers du socle commun ») le 2026-12-22, après une première reprise le 2026-12-19, la v3
  étant la branche par défaut, sans écart : le script monte ensemble tous les `Cargo.toml` qui prennent `aria-coeur`
  (`appli/` et `coeur/` ici) et refuse deux versions différentes ; Node vient de `tests.yml`, qui le fixe. Cela remplace
  le contournement posé dans la PR 400, retiré à la livraison de l'issue `socle` Aria-Modele#379. Le réglage Actions
  « créer des PR » est autorisé depuis le 2026-12-19 (`default_workflow_permissions` reste `read`). Le workflow a tourné
  une fois, à la main, avant cette reprise (PR 401) ; le fichier repris a tourné à la main le 2026-12-19 et ouvert la PR 408 (socle
  v2.17.0). Le 2026-12-25, il a été repris de la v2.22.0, en deux jobs : un seul écart, les pas de licences, où
  Studio installe les paquets de l'interface puis lance `tools/licences-tierces.ps1 -Ecrire`. `LICENCES-TIERS.txt` suit
  donc `Cargo.lock` dans la PR de montée elle-même (première fois sous Linux : PR 439).
- **Contrôles locaux** : `tools/tester.ps1` lance `cargo deny` (sauté en local s'il n'est pas installé) et `cargo check`
  sans les tests (repris du modèle), mais ni PSScriptAnalyzer ni le contrôle du runtime Visual C++, et `tests.yml` n'a pas
  d'étape PSScriptAnalyzer.
- **Sauvegardes** : Studio garde ses 20 dernières copies de `reglages.json` sous un nom à lui
  (`reglages-AAAAMMJJ-HHMMSS-micro.json`) et ne passe pas par `aria_coeur::sauvegardes`, qui note chaque copie dans
  `sauvegardes\index.json` pour la restaurer d'un clic et ne supprime jamais rien. Ses copies ne sont donc pas
  restaurables par les pages du socle, et il en supprime au-delà de 20 (`coeur/src/reglages.rs`). Un changement fait dans
  Paramètres (écrit par le socle) n'en fait pas. Passer par les copies du socle, et renoncer à ce plafond, reste un choix
  ouvert.
- **Installation pour toutes** (décision 0008) : faite, par celle du socle. Chaque exe propose de s'installer, refuser ferme
  l'appli, et il n'existe ni « Lancer sans installer », ni `--portable`, ni mode portable (`data\` à côté de l'exe). La
  reprise automatique du `data\` d'une v2 portable, que la décision 0008 prévoit, n'est pas faite : un utilisateur de la
  v2 en portable doit y copier son dossier `data\` (`docs/migration/ESSAI-V3.md`).
- **Modèles et moteurs partagés** (décision 0009), **en partie**. Fait : une nouvelle installation range ses modèles
  dans le dossier commun `%USERPROFILE%\.Aria\modeles` (ou là où `ailleurs.txt` l'a déplacé). Un dossier `.Aria-Studio\modeles` qui contient déjà des fichiers
  (la v2 et les premières v3) reste le dossier des modèles : rien ne se déplace sans l'accord de l'utilisateur, et un
  retour à la v2 retrouve ses modèles. Le dossier choisi dans Réglages passe avant (`modeles_par_defaut`,
  `coeur/src/emplacements.rs`). **Pas fait** : la migration des modèles existants vers le dossier commun, les moteurs
  (`moteurs\` ou `services\`, remplacés sur place avec `.prev`, au lieu d'une version par dossier avec plage et essai),
  le choix du dossier des modèles propre à Studio (le contrat n'en connaît qu'un pour toute la famille, déplaçable une
  fois), et les téléchargements de « Rechercher » (lien choisi par l'utilisateur : l'empreinte n'est vérifiée que si la
  source en donne une, `coeur/src/telechargement.rs` ; le contrat veut une source épinglée, taille et SHA-256, dans le
  dossier commun). **Registre** : quand les modèles sont
  dans le dossier commun, Studio les déclare à `usage.json` au lancement (`coeur/src/usage_commun.rs`, sous le verrou du
  dossier commun, un échec n'est qu'une ligne du journal), nommés par leur chemin relatif dans `modeles\` avec des
  `/` ; il refuse de mettre à la corbeille un modèle qu'une autre appli déclare, en disant laquelle (sans bouton
  « le faire quand même » : à ajouter quand une autre appli s'en servira). Les téléchargements ne sont pas faits sous
  le verrou du dossier commun, qui ne sert qu'au registre. Je n'ai pas vu d'autre appli Aria qui lise ou écrive ce
  dossier (Établi est une appli Python qui prend un dossier de moteur donné par l'utilisateur ; la recherche de code
  GitHub ne rend rien, je n'ai donc pas pu le vérifier pour les autres) : la convention de nom des modèles dans le
  registre reste à fixer avec elles.
- **Fichiers du socle commun** : identiques à ceux du modèle v2.22.0 (`.\tools\verifier-socle.ps1` ne
  signale plus rien : 51 fichiers identiques), `tools/verifier-release.ps1` et `docs/releases/LISEZ-MOI.md` compris : la v2.3.0 accepte les tags
  `vX.Y.Z-essai.N` (décision 0014). Elle exige aussi l'empreinte de `Cargo.lock` dans `LICENCES-TIERS.txt` : Studio la
  pose par `tools/licences-tierces.ps1` (et non par le `tools/licences-rust.ps1` de la stack du modèle), dans sa
  partie générée. Toute mise à jour de `Cargo.lock`, même celle d'une dépendance qui n'est pas dans l'exe, demande donc
  `.\tools\licences-tierces.ps1 -Ecrire` : sans cela le contrôle de `tools\tester.ps1` échoue.

## Ce qui a changé depuis la fiche de la v2

- **Stack** : Python, FastAPI, interface web dans le navigateur et lanceur C# remplacés par un exe Rust (Tauri 2) avec une
  interface Svelte 5 dans sa propre fenêtre.
- **Port local** : le port 8075 de l'interface n'existe plus ; il reste ComfyUI (8195) et llama-server (8095), plus un
  canal de MCP à port aléatoire.
- **Secrets** : du Gestionnaire d'identification Windows vers DPAPI dans `secrets\`, dans le dossier de données.
- **Instance unique** : relancer l'exe ramène la fenêtre existante au lieu d'ouvrir un nouvel onglet.
- **Réseau** : plus de jeton, de `Host` ni d'`Origin` pour l'interface ; les vignettes de Civitai passent par l'exe, plus
  par le navigateur ; la mise à jour ne télécharge plus de `.sha256` mais compare l'empreinte annoncée par GitHub.
- **Mises à jour** : au lancement puis une fois par jour, quand le réglage est coché, plus « au lancement, si la
  dernière vérification a plus d'un jour ».
- **Démarrage automatique** : plus réservé à Aria installée dans `programme\` ; il vise l'exe en cours.
- **Écrit en plus** : l'écriture de la mise à jour dans le dossier de l'exe quand il n'est pas installé.
- **Licences** : `LICENCES-TIERS.txt` est généré (crates, paquets npm) au lieu d'être gardé par un test Python.
