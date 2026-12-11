# Fiche projet : Aria Studio

Ce que cette appli a de propre. À relire avant toute modification, et à tenir à jour quand l'appli change. Relevée sur le
code de `refonte/v3` (la version 3, Rust et Tauri 2) le 2026-11-26 ; chaque ligne renvoie au fichier qui fait foi, et ce qui
n'a pas pu être lu est écrit « non vérifié ». La fiche de la v2 (Python) est celle de `main` : les écarts entre les deux sont
à la fin.

| | |
| --- | --- |
| Nom | Aria Studio (dépôt `ZedjeK/Aria-Studio`, exe `Aria-Studio.exe`, identifiant `io.github.zedjek.aria-studio`) : `coeur/src/identite.rs`, `appli/tauri.conf.json`. |
| Promesse | Un studio de génération d'images et de vidéos 100 % local : un LLM local écrit le prompt, ComfyUI le tourne, dans une fenêtre à lui, sans navigateur. |
| Topics GitHub | `comfyui` `llama-cpp` `image-generation` `video-generation` `text-to-image` `local-ai` `offline` |
| Capture du README | Pas encore faite (`docs/capture.png`) : à prendre avant la 3.0.0, la page Plateau avec des créations de démonstration, sans chemin ni nom de profil. |
| Élément orange du logo | Le clap de cinéma (`docs/logo.svg`, source unique : son commentaire d'en-tête ; `docs/logo.png` et `interface/src/lib/logo.svg` en sont tirés). L'icône Windows `appli/icons/icon.ico` est encore celle de la famille : `tools/icone.ps1` n'a pas tourné (voir les écarts). |
| Fond animé | Une grille de points que des gouttes, des cercles qui grandissent, allument au hasard en cyan, en bleu et en orange ; leur place, leur départ, leur taille et leur couleur sont tirés au hasard à chaque passage. Un passage dure 14 s (lente), 7 s (normale) ou 3,5 s (rapide) ; 2 à 5 gouttes par défaut, de 1 à 12 ; vitesse normale ; actif d'office. Zone des pages seulement, jamais sous le menu ; en pause quand la fenêtre est réduite ou rangée dans l'icône (signal de `appli/src/visibilite.rs`, que WebView2 ne donne pas à la page), 30 images par seconde au plus, coupé si Windows demande moins d'animations. Réglages : Paramètres → Fond animé, gardés dans `reglages.json`, section `fond` (`actif`, `vitesse`, `minimum`, `maximum`). C'est le motif propre à Studio, qui remplace celui par défaut du modèle (`interface/src/lib/composants/FondGouttes.svelte`, calcul dans `interface/src/lib/gouttes.ts`, règles communes dans `interface/src/lib/fond.ts`, réglages dans `coeur/src/reglages.rs`). |
| Stack | Rust 1.100.0, édition 2024 (`rust-toolchain.toml`, `Cargo.toml`) ; fenêtre Tauri 2.13 sur WebView2 ; interface Svelte 5.60, TypeScript 6, Vite 8 (`interface/package.json`) ; HTTPS par `ureq` avec les certificats de Windows (`appli/Cargo.toml`), WebSocket par `tungstenite` (`coeur/Cargo.toml`) ; YAML par `serde-saphyr`. Moteurs téléchargés : ComfyUI portable v0.42.1, llama.cpp b11734 et le fork PrismML (`catalogue/moteurs.yaml`). Un seul exe, rien à extraire au lancement (`build.ps1`). |
| Droits administrateur | Non. Aucune élévation dans le code ni dans le build : `appli/build.rs` et `appli/Cargo.toml` ne demandent aucun niveau d'exécution (recherche de `requireAdministrator` sans résultat) ; le manifeste Windows que Tauri ajoute à l'exe n'a pas été relu : non vérifié. |
| Démarrage automatique | Désactivé par défaut. « Démarrer avec Windows » (menu de l'icône, ou Paramètres → Démarrage) écrit la valeur « Aria Studio » sous la clé `Run` de l'utilisateur (`HKCU`), vers l'exe en cours, avec `--silencieux` : l'icône seule, sans fenêtre. L'état est relu dans le registre à chaque affichage, une désactivation faite dans Windows est respectée ; après une installation, la valeur vise l'exe installé. Ni tâche planifiée, ni service (`coeur/src/demarrage.rs`, `appli/src/demarrage_auto.rs`, `interface/src/MenuIcone.svelte`). |
| Installation par l'exe | Oui. Lancé depuis un zip décompressé (avec son `fichiers.txt` à côté), l'exe propose « Installer » (et, dans une version d'essai seulement, « Lancer sans installer ») : installer copie ce que liste `fichiers.txt` (l'exe, `LICENCES-TIERS.txt`, `BUILDINFO.txt`) dans `%USERPROFILE%\.Aria-Studio\programme`, sans la marque « téléchargé depuis Internet », garde la version 3 d'avant dans `sauvegardes\versions\` (une v2 installée est gardée entière dans `programme.precedent\`), puis relance depuis là. Pas de proposition depuis `programme\`. Dans une version d'essai (`X.Y.Z-essai.N`) seulement, pas non plus de proposition avec `--portable`, avec un dossier `data\` à côté de l'exe, ni après « Ne plus me proposer » (`installation.proposee` dans `reglages.json`, réactivable dans Paramètres → Installation) ; une version publiée propose toujours, et fermer la fenêtre ferme l'appli (`identite::est_essai`). Lancé depuis l'aperçu du zip de l'Explorateur (l'exe seul, sans `fichiers.txt`) ou depuis un zip décompressé à moitié, il dit de décompresser d'abord et s'arrête, sans rien installer (`installation::lancement` du socle, `appli/src/erreur_fatale.rs`). Le raccourci du Bureau est une case décochée d'office (`coeur/src/installation.rs`, `appli/src/installation.rs`, `interface/src/Installation.svelte`). |
| Port local | Aucun port pour l'interface : la fenêtre parle à l'exe par le canal interne de Tauri, pas par HTTP (`appli/tauri.conf.json` : la CSP est `default-src 'self' ipc:`, sans `connect-src`). ComfyUI sur `127.0.0.1:8195` et llama-server sur `127.0.0.1:8095` (`coeur/src/comfy.rs`, `coeur/src/llama.rs`), sans `--enable-cors-header`. Le canal du MCP écoute sur `127.0.0.1`, sur un port choisi par Windows à chaque lancement (`coeur/src/mcp.rs`). `docs/PORTS.md` du dépôt modèle liste 8095 et 8195 pour Aria Studio, qui concordent, mais aussi 8075, que la v3 n'écoute plus : à retirer là-bas. |
| Données de l'utilisateur | `%USERPROFILE%\.Aria-Studio` : `reglages.json` (tous les réglages et choix, au format du socle : ceux de Studio sous la clé `appli` ; le `reglages.json` d'une v2 est converti une seule fois au lancement, après copie dans `sauvegardes\reglages-avant-socle-….json`), `journal.json` (les 500 dernières opérations, au format du socle ; le journal d'une v2 est converti une seule fois au lancement, après copie dans `sauvegardes\journal-avant-socle-….json`), `sauvegardes\` (une copie de `reglages.json` avant chaque changement, les 20 dernières ; `versions\` : la version d'avant du programme), `cache\` (ce qui se recalcule, le cache de WebView2, `cache\comfyui\`, `cache\session.json` du MCP, `cache\mise-a-jour\`), `secrets\`, `data\` (rushes, clips, séquences, voix, personnages, castings, journaux des moteurs), `modeles\`, `moteurs\`, `programme\`. Mode portable, dans une version d'essai seulement : si `data\` existe à côté de l'exe (et que l'exe n'est pas dans `.Aria-Studio`), tout vit à côté de l'exe et les moteurs vont dans `services\` (module `donnees` du socle `aria-coeur`, `coeur/src/emplacements.rs`). |
| Données secrètes | Les clés Civitai et Hugging Face, saisies dans Réglages → Emplacements et clés. Chiffrées par DPAPI pour le compte de l'utilisateur (avec le nom de l'exe comme entropie), un fichier `.dpapi` par secret dans `secrets\` ; jamais en clair dans `reglages.json`, le journal ni les sauvegardes, jamais renvoyées à l'interface (qui ne reçoit que l'origine de la clé) ni au LLM (`aucun_secret_ne_part`). Les clés de la v2 (Gestionnaire d'identification Windows, cibles `Aria-Studio/civitai` et `Aria-Studio/huggingface`) sont recopiées dans `secrets\` au lancement, sans rien retirer du coffre Windows. Repli : variables `CIVITAI_TOKEN` et `HF_TOKEN`. La protection ne joue pas contre un programme lancé sous le même compte Windows (module `secrets` du socle `aria-coeur`, `coeur/src/cles.rs`, `coeur/src/expliquer.rs`). |
| Écritures hors du dossier de données | Voir la liste ci-dessous. |
| Connexions sortantes | Voir la liste ci-dessous. |
| Composants tiers embarqués | Dans l'exe : les polices Space Grotesk et IBM Plex Mono (SIL OFL 1.1), le chargeur WebView2 (`webview2-com`, licence Microsoft), les graphes de workflow dérivés des modèles de ComfyUI (MIT, Comfy Org), les crates compilées dans l'exe et les paquets npm de l'interface. Téléchargés à la demande : ComfyUI, llama.cpp, le fork PrismML de llama.cpp (épinglés dans `catalogue/moteurs.yaml`, avec leur SHA-256), les modèles et les LLM, chacun sous sa licence. Tout est dans `LICENCES-TIERS.txt`, que `tools/licences-tierces.ps1` régénère et que `tools/tester.ps1` contrôle. |
| Réussite de la v0.1 | À partir du zip, sur une machine propre : lancer `Aria-Studio.exe`, installer ComfyUI et un LLM depuis l'assistant, puis produire une image depuis le Scénario, sans toucher à un fichier ni à une ligne de commande. Critère fixé par l'auteur le 2026-11-13 pour la v2, repris pour la v3 ; pas encore mesuré sur une machine propre (`docs/migration/ESSAI-V3.md`, essai rapide). |

## Écritures hors du dossier de données

- **Registre Windows** : la valeur « Aria Studio » de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, seulement si
  « Démarrer avec Windows » est coché (décoché d'office) ; décocher la retire (`coeur/src/demarrage.rs`). « Désinstaller »
  la retire aussi, avec sa trace `StartupApproved`, mais seulement si elle lance cette appli : l'entrée d'une v2
  installée à côté reste (`appli/src/desinstallation.rs`).
- **Raccourci du Bureau** : « Aria Studio.lnk », seulement si la case est cochée à l'installation (décochée d'office).
  Bureau de l'utilisateur seulement, vers `programme\Aria-Studio.exe` ; un raccourci déjà là n'est mis à jour que si la case
  « Mettre à jour le raccourci du Bureau » est cochée (`appli/src/installation.rs`).
- **Désinstallation** (Paramètres → Désinstallation) : elle retire le démarrage, le raccourci du Bureau s'il pointe vers
  l'appli, puis `programme\` (tout de suite si l'exe en cours n'en vient pas, sinon par une copie de l'exe rangée dans
  `cache\desinstallation\`, lancée avec `--finir-desinstallation <pid>`, qui attend la fermeture de l'appli ; code de la
  copie : `aria_coeur::fenetre::desinstallation::finir`). Les données restent ; avec la case « Supprimer aussi mes
  données » (décochée d'office), la copie efface `%USERPROFILE%\.Aria-Studio` (moteurs compris s'ils y sont),
  seulement si le dossier porte bien ce nom dans le profil. Les modèles restent toujours : `modeles\`, et un dossier
  choisi à côté ; s'ils sont mêlés au reste des données, l'effacement est refusé (`coeur/src/modeles_gardes.rs`). Le
  dossier des modèles choisi ailleurs n'est jamais touché. `programme.precedent\` (la v2 gardée) n'est jamais supprimé à
  part : le bilan le signale.
- **Diagnostic** (Paramètres → Diagnostic) : un texte copié dans le presse-papiers, jamais envoyé. Il reprend le diagnostic
  du socle sauf le contenu des réglages de Studio (mots du filtre de sécurité, phrases témoins, favoris, chemins),
  réduits au nom de leurs sections (`coeur/src/diagnostic.rs`). Le journal y est tel quel, titres de séquences compris :
  l'utilisateur le relit avant de le coller.
- **Dossier des modèles** choisi par l'utilisateur (Réglages → Emplacements et clés, `emplacements.modeles`). Sa corbeille
  vit dedans, dans `.corbeille\` : un modèle supprimé y est renommé (`coeur/src/collection.rs`). La v3 crée dans ce dossier les dossiers de
  famille qui manquent (`<nature>\<Famille>\modeles`, `loras`…, `coeur/src/modeles.rs`), y compris dans les modèles d'une
  v2 reprise pour un essai ; rien d'autre n'y est écrit par la reprise (`coeur/src/reprise.rs`).
- **Mise à jour intégrée** : elle remplace l'exe et ses fichiers là où il tourne. Installée, c'est `programme\` ; lancée
  depuis un zip décompressé ou en mode portable, c'est le dossier de l'exe, hors du dossier de données. La version
  d'avant est gardée dans `sauvegardes\versions\` (`coeur/src/mises_a_jour.rs`, `appli/src/mise_a_jour.rs`). Elle est
  refusée pendant un rendu, une écriture du LLM ou l'installation d'un moteur ; un téléchargement de modèle ne la retient
  pas.
- **ComfyUI externe** (« J'ai déjà ComfyUI ») : Aria n'écrit rien dans son dossier. Elle le lance avec ses dossiers
  d'entrées, de sorties et de temporaires dans `cache\comfyui\` : les entrées et les temporaires y sont vidés avant chaque
  lancement, une sortie est effacée dès qu'Aria l'a récupérée (`coeur/src/comfy.rs`). ComfyUI peut encore écrire lui-même
  dans son dossier `user\`, et recréer `input\` s'il manque : non vérifié en détail.
- **Les moteurs eux-mêmes** (ComfyUI, llama-server, leur Python) peuvent écrire dans `%TEMP%` ou un cache : non vérifié.
- **Notifications Windows** (la fin d'une image, d'une retouche, d'un clip, d'une séquence ou d'un casting) : une
  notification locale de Windows (WinRT), qui ne passe par aucun réseau ; Aria n'écrit rien pour elle. Elle emprunte
  l'identité de PowerShell, que Windows connaît toujours : son en-tête porte ce nom, et Windows y range lui-même son
  réglage de notification, ce qui n'est pas du fait d'Aria. Les deux choix (`notifications.active`, `notifications.son`)
  vivent dans `reglages.json` (`appli/src/notifications.rs`).
- **L'Explorateur et le navigateur** sont lancés, sans rien écrire, pour ouvrir un dossier d'Aria ou la page d'une release
  ou d'un modèle (`appli/src/lieux.rs`, `appli/src/mise_a_jour.rs`).
- **Le cache de WebView2** est dans `cache\` du dossier de données (test `le_cache_de_webview2_est_dans_le_dossier_de_donnees`
  du module `donnees` du socle `aria-coeur`) ; que WebView2 n'écrive rien d'autre ailleurs : non vérifié.

Rien dans `%APPDATA%`, `%LOCALAPPDATA%`, une tâche planifiée ou un service, dans le code d'`appli/` et de `coeur/` ; dans le
registre, seulement la valeur de démarrage ci-dessus.

## Connexions sortantes

Toutes en HTTPS, avec les certificats et le proxy de Windows (`appli/src/mise_a_jour.rs`, `appli/src/telechargements.rs`,
`appli/src/moteurs.rs`), sous l'agent `Aria-Studio/<version>`. Les redirections de ces hôtes vers leurs serveurs de fichiers
sont suivies, sans liste d'hôtes dans le code ; l'empreinte SHA-256 fait foi.

| Destination | Pourquoi | Quand |
| --- | --- | --- |
| `api.github.com` (`/repos/ZedjeK/Aria-Studio/releases/latest`) | Chercher une nouvelle version. Une requête anonyme, rien d'autre. Une préversion ou un brouillon n'est jamais retenu. | Au lancement si « Chercher une nouvelle version au lancement » est coché (Paramètres → Mises à jour, coché d'office) ; bouton « Vérifier maintenant ». |
| `github.com` (`/ZedjeK/Aria-Studio/releases/download/…`, puis le serveur de fichiers de GitHub) | Mise à jour intégrée : télécharger le zip de la dernière release ; sa taille (500 Mo au plus) et son SHA-256 sont ceux annoncés par GitHub, et ce qu'il devient décompressé est plafonné à 2 Go, compté sur les octets réellement écrits (`coeur/src/mises_a_jour.rs`). Adresse refusée si elle ne commence pas par ce préfixe. | Sur le clic « Installer la mise à jour », après confirmation. |
| `github.com` (releases de ComfyUI, de llama.cpp et de PrismML, adresses de `catalogue/moteurs.yaml`) | Télécharger les moteurs ; SHA-256 vérifié contre le catalogue. | Sur clic (assistant, Réglages → Moteurs). |
| `huggingface.co` (`/api/models/…`, `/<dépôt>/resolve/…`, `/<dépôt>/raw/…/README.md`, `/api/whoami-v2`) | Recherche de modèles, fichiers et README d'un dépôt, téléchargement des modèles et des LLM (SHA-256 des fiches), test de la clé. | Sur action de l'utilisateur (recherche, téléchargement, lien collé, « Tester »). |
| `civitai.com` (`/api/v1/…`, `/api/download/models/…`, `/api/v1/me`) | Recherche, fiches (mots déclencheurs, force des LoRA), téléchargement, test de la clé, « Retrouver les sources » par empreinte SHA-256. | Sur action de l'utilisateur. |
| `image.civitai.com` | Vignettes des résultats de recherche, lues par l'exe (la CSP de la fenêtre n'accepte que `'self'` et `blob:`), seulement si l'adresse commence par `https://image.civitai.com/`. | Quand l'utilisateur ouvre la recherche de modèles. |
| `127.0.0.1` | ComfyUI (HTTP et WebSocket), llama-server et le canal du MCP : pas une sortie du PC. | En marche. |

`civitai.red` n'est jamais appelé par Aria : seule la page d'un modèle à contenu adulte est ouverte dans le navigateur
(`coeur/src/decouvrir.rs`, `page_civitai`) ; un lien `civitai.red` collé est lu par l'API de `civitai.com`.

Aucune télémétrie, rien n'est envoyé à l'auteur. Ce qui n'est pas vérifié : les appels éventuels de ComfyUI et de
llama-server eux-mêmes ; ceux de WebView2 (le moteur web de Microsoft) vers Microsoft ; la façon dont `ureq` suit une
redirection vers un autre hôte au-delà de ce que dit le commentaire de `appli/src/telechargements.rs` (la clé n'est pas
renvoyée).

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

- **Fond animé** : le motif est celui de Studio (une grille de points allumée par des gouttes), qui remplace le motif par
  défaut du modèle : c'est une différence voulue, que le contrat prévoit (chaque appli dit ce qu'elle fait). Les quatre
  réglages obligatoires existent. Le motif n'a pas encore été vu dans l'exe : seul le calcul est testé (`gouttes.test.ts`).
- **Logo et icône** : `tools/icone.ps1` n'a pas tourné (il demande Microsoft Edge) : `appli/icons/icon.ico` est l'icône de
  la famille, pas celle d'Aria Studio avec son clap orange.
- **Tout se restaure** : une copie de `reglages.json` est faite avant chaque changement, mais aucune page ne la restaure
  (la v2 avait Réglages → Historique). Le journal ne se restaure pas non plus.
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
  provenance repose sur le compte de l'auteur, les releases immuables et l'attestation jointe ; le README le dit). Les
  releases immuables sont activées sur le dépôt (relu le 2026-11-26 : `enabled: true`), et le zip de la 2.4.0 porte deux
  attestations selon l'API de GitHub ; elles n'ont pas été vérifiées avec `gh attestation verify` ici.
- **Installation par l'exe** : le contrat veut qu'elle se teste par un vrai clic sur « Installer » avant la release : ce
  clic n'a pas été fait (les tests couvrent le noyau, sur des dossiers de test). Le raccourci du Bureau n'a aucun test. La
  vérification des droits du dossier n'est pas faite, et le contrat ne l'exige pas : l'appli n'est jamais élevée.
- **Pont de mise à jour depuis la v2** : jamais essayé sur une vraie v2 installée (`tools/essai-pont-v2.ps1` et
  `docs/migration/ESSAI-PONT.md` sont prêts, pas rejoués).
- **Fonctions jamais essayées en vrai** : celles qui passent par un vrai LLM (contrôle qualité, directions, vérifier,
  choisir, expliquer), le menu de l'icône et le serveur MCP branché à Claude Code (`docs/migration/PARITE.md`).

## Écarts au contrat v2.9.0 du modèle

Relevés le 2026-12-05 en comparant `refonte/v3` au dépôt modèle (`ZedjeK/Aria-Modele`, v2.3.0, décisions 0007 à 0014),
puis relus le 2026-12-09 à la montée vers la v2.6.0 (décisions 0015 et 0016) et le 2026-12-11 à la montée vers la
v2.7.0 (décision 0017, sans effet ici : Studio n'est jamais élevée), puis le 2026-12-11 à la montée vers la v2.9.0 (les
commandes du socle sont préfixées `socle_` : aucune de Studio n'est masquée). Ils sont l'objet de la migration de la v3 vers le
socle partagé.

- **Socle partagé** (décision 0007) : `studio-coeur` (`coeur/`) et `aria-appli` (`appli/`) dépendent de l'`aria-coeur`
  du modèle, épinglé sur le tag `v2.9.0` (`coeur/Cargo.toml`, `appli/Cargo.toml`). Studio en prend `donnees`, `secrets`,
  `journal`, `reglages` (son fichier, son format), `sauvegardes` (le module, que Studio n'utilise pas encore : voir
  « Sauvegardes »), `Erreur`, la version d'essai (`mises_a_jour::{Actuelle, lire_actuelle, SUFFIXE_ESSAI}`,
  `identite::est_essai_la`), le registre commun et la désinstallation. Les autres modules du contrat (installation, le
  reste des mises à jour…) restent des copies locales, à remplacer un par un. `interface/` est le code de l'appli ; il
  prend de l'archive `aria-interface-2.9.0.tgz` du modèle (`interface/package.json`) les composants qu'elle exporte
  (`ASavoir`, `Bandeau`, `Bouton`, `CarteChoix`, `Dialogue`, `Jauge`, `Panneau`, `SousOnglets`). Le reste (menu
  latéral, barre de titre, état en direct, fonds animés, dialogues, Journal, Paramètres) attend la bascule sur la
  fenêtre du socle.
- **Fenêtre de Studio, pas celle du socle** : Studio construit sa fenêtre lui-même (`tauri::Builder`,
  `appli/src/main.rs`) au lieu de passer par `Appli` du socle. Ce que les v2.4.0 à v2.9.0 du modèle apportent par ce
  chemin ne joue donc pas chez lui, sauf ce qu'il reprend à son compte : la surveillance de la fenêtre vide, les
  erreurs de l'interface et la boîte d'un plantage (`appli/src/surveillance.rs`), les modèles gardés à l'effacement
  (`GARDES` dans `appli/src/desinstallation.rs`), la mise à jour refusée pendant un rendu (`appli/src/mise_a_jour.rs`)
  et `--quitter` (`appli/src/main.rs`). Manquent : `Appli::ancienne_version` (les restes de la v2 ne sont pas déclarés
  : `ancienne` vaut `None`, donc rien ne propose de les ranger), le menu latéral, les pages larges et le motif du fond
  de l'interface du socle.
- **Clients HTTP** : `appli/src/mise_a_jour.rs`, `moteurs.rs` et `telechargements.rs` construisent leur client `ureq` à la
  main (fournisseur TLS choisi), au lieu d'`aria_coeur::http::client` ; `clippy.toml` n'a pas la liste
  `disallowed-methods` du modèle (v2.5.0), qui les refuserait.
- **Logo** (décision 0016) : `docs/logo.svg` est encore le dessin de Studio (le clap), pas le A commun du modèle ;
  `docs/symbole.svg` n'existe pas et `tools/icone.ps1` n'a pas tourné. `.\tools\verifier-socle.ps1` signale donc
  `docs/logo.svg` comme différent.
- **Vitrine GitHub** (v2.7.0) : `tools/vitrine.ps1` n'a pas été lancé. La description et les sujets du dépôt sont encore
  ceux de la v2, qui est la version publiée ; il se lance à la sortie de la 3.0.0.
- **Monter le socle** : le workflow `monter-socle.yml` n'est pas repris. Planifié, il ne tournerait que sur la branche
  par défaut, la v2 : la montée se fait à la main jusqu'à la bascule, crate (`Cargo.toml`) et archive
  (`interface/package.json`) ensemble.
- **Contrôles locaux** : `tools/tester.ps1` lance `cargo check` sans les tests (repris du modèle), mais ni
  PSScriptAnalyzer ni `cargo deny` ni le contrôle du runtime Visual C++, et `tests.yml` n'a pas d'étape
  PSScriptAnalyzer.
- **Sauvegardes** : Studio garde ses 20 dernières copies de `reglages.json` sous un nom à lui
  (`reglages-AAAAMMJJ-HHMMSS-micro.json`) et ne passe pas par `aria_coeur::sauvegardes`, qui note chaque copie dans
  `sauvegardes\index.json` pour la restaurer d'un clic et ne supprime jamais rien. Ses copies ne sont donc pas
  restaurables par les pages du socle, et il en supprime au-delà de 20 (`coeur/src/reglages.rs`). Choisir de passer
  par celles du socle, et de renoncer à ce plafond, est à faire au remplacement de la fenêtre.
- **Installation pour toutes** (décision 0008) : « Lancer sans installer », `--portable` et le mode portable (`data\` à
  côté de l'exe) existent encore, mais **seulement dans une version d'essai** (`X.Y.Z-essai.N`) : ils isolent l'essai
  d'une v2 installée (`docs/migration/ESSAI-V3.md`). Une version publiée les refuse : elle propose toujours de
  s'installer, sans « Ne plus me proposer », et fermer la fenêtre ferme l'appli (`identite::est_essai`,
  `coeur/src/installation.rs`, `coeur/src/emplacements.rs`, `appli/src/installation.rs`,
  `interface/src/Installation.svelte`). La reprise automatique du `data\` d'une v2 portable vers l'installation, que
  la décision 0008 prévoit, n'est pas faite : un utilisateur de la v2 en portable doit y copier son dossier `data\`.
- **Modèles et moteurs partagés** (décision 0009), **en partie**. Fait : une nouvelle installation range ses modèles
  dans le dossier commun `%USERPROFILE%\.Aria\modeles` (ou là où `ailleurs.txt` l'a déplacé), sauf en mode portable d'un
  essai, qui n'écrit jamais chez les autres applis. Un dossier `.Aria-Studio\modeles` qui contient déjà des fichiers
  (la v2 et les premières v3) reste le dossier des modèles : rien ne se déplace sans l'accord de l'utilisateur, et un
  retour à la v2 retrouve ses modèles. Le dossier choisi dans Réglages passe avant (`modeles_par_defaut`,
  `coeur/src/emplacements.rs`). **Pas fait** : la migration des modèles existants vers le dossier commun, les moteurs
  (`moteurs\` ou `services\`, remplacés sur place avec `.prev`, au lieu d'une version par dossier avec plage et essai),
  le choix du dossier des modèles propre à Studio (le contrat n'en connaît qu'un pour toute la famille, déplaçable une
  fois), et les téléchargements de « Découvrir » (lien choisi par l'utilisateur, sans empreinte connue d'avance : le
  contrat veut une source épinglée, taille et SHA-256, dans le dossier commun). **Registre** : quand les modèles sont
  dans le dossier commun, Studio les déclare à `usage.json` au lancement (`coeur/src/usage_commun.rs`, sous le verrou du
  dossier commun, un échec n'est qu'une ligne du journal), nommés par leur chemin relatif dans `modeles\` avec des
  `/` ; il refuse de mettre à la corbeille un modèle qu'une autre appli déclare, en disant laquelle (sans bouton
  « le faire quand même » : à ajouter quand une autre appli s'en servira). Les téléchargements ne sont pas faits sous
  le verrou du dossier commun, qui ne sert qu'au registre. Je n'ai pas vu d'autre appli Aria qui lise ou écrive ce
  dossier (Établi est une appli Python qui prend un dossier de moteur donné par l'utilisateur ; la recherche de code
  GitHub ne rend rien, je n'ai donc pas pu le vérifier pour les autres) : la convention de nom des modèles dans le
  registre reste à fixer avec elles.
- **Fichiers du socle commun** : identiques à ceux du modèle v2.9.0 (`.\tools\verifier-socle.ps1 -Ref v2.9.0` ne
  signale que `docs/logo.svg`, voir « Logo »), `tools/verifier-release.ps1` et `docs/releases/LISEZ-MOI.md` compris : la v2.3.0 accepte les tags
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
- **Mises à jour** : au lancement, quand le réglage est coché, plus « si la dernière vérification a plus d'un jour ».
- **Démarrage automatique** : plus réservé à Aria installée dans `programme\` ; il vise l'exe en cours.
- **Écrit en plus** : l'écriture de la mise à jour dans le dossier de l'exe quand il n'est pas installé.
- **Licences** : `LICENCES-TIERS.txt` est généré (crates, paquets npm) au lieu d'être gardé par un test Python.
