//! L'onglet Moteurs : état des moteurs et de la carte, installation en arrière-plan avec son suivi, annulation d'un
//! téléchargement, retour à la version précédente, libération de la carte. Le travail est dans le cœur
//! (`studio_coeur::moteurs`, `studio_coeur::orchestrateur`) ; ici, le réseau vers GitHub, les fils et les commandes.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::Serialize;
use studio_coeur::carte::{self, Carte, Vram};
use studio_coeur::catalogue::Catalogue;
use studio_coeur::comfy::{self, DOSSIER_TRAVAIL};
use studio_coeur::comfy_serveur::ServeurComfy;
use studio_coeur::emplacements::Emplacements;
use studio_coeur::garde::{Attente, Garde};
use studio_coeur::llama_serveur::ServeurLlama;
use studio_coeur::moteurs::{self, EtatMoteur, Extracteurs, Fiche, Reseau};
use studio_coeur::orchestrateur::Orchestrateur;
use studio_coeur::{Dossier, identite, journal, local, reglages};
use tauri::State;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Le port de ComfyUI, sur `127.0.0.1` (comme en v2).
pub const PORT_COMFYUI: u16 = 8195;
/// Le port de llama-server, sur `127.0.0.1` (comme en v2).
pub const PORT_LLAMA: u16 = 8095;

/// Le port d'un moteur, d'après le nom que lui donne le catalogue.
fn port(nom: &str) -> Option<u16> {
    match nom {
        "comfyui" => Some(PORT_COMFYUI),
        "llama" => Some(PORT_LLAMA),
        _ => None,
    }
}

fn port_occupe(nom: &str) -> bool {
    port(nom).is_some_and(|p| local::port_pris(p, Duration::from_millis(100)))
}

/// L'installation en cours ou la dernière, pour le suivi dans l'onglet.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tache {
    pub id: String,
    pub nom: String,
    pub etape: String,
    pub fait: u64,
    pub total: u64,
    pub erreur: Option<String>,
    pub fini: bool,
}

/// Ce que l'onglet Moteurs affiche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatMoteurs {
    pub carte: Carte,
    pub moteurs: Vec<EtatMoteur>,
    pub tache: Option<Tache>,
    /// Le moteur qui attend que les autres applis rendent la carte graphique, s'il y en a un.
    pub attente: Option<Attente>,
}

/// L'état partagé des moteurs.
pub struct Moteurs {
    catalogue: Catalogue,
    dossier_moteurs: PathBuf,
    dossier: Dossier,
    pub orchestrateur: Arc<Mutex<Orchestrateur>>,
    /// La garde de l'orchestrateur, lue sans son verrou : il est tenu pendant toute l'attente.
    garde: Arc<Garde>,
    tache: Arc<Mutex<Option<Tache>>>,
    annuler: Arc<AtomicBool>,
    /// ✕ Annuler d'une écriture du Scénario (le LLM écrit) : hors du verrou de l'orchestrateur.
    pub ecriture_annulee: Arc<AtomicBool>,
}

impl Moteurs {
    /// Les moteurs de ce lancement, d'après les emplacements décidés.
    ///
    /// # Errors
    /// Le catalogue embarqué ne se lit pas (les tests du cœur le vérifient).
    pub fn new(emplacements: &Emplacements) -> Result<Self, String> {
        let catalogue = Catalogue::embarque()?;
        let dossier = emplacements.dossier.clone();
        let comfyui = comfyui_externe(&dossier).unwrap_or_else(|| {
            let sous_dossier = catalogue
                .moteur("comfyui")
                .map_or("comfyui", |m| m.dossier.as_str());
            emplacements.moteurs.join(sous_dossier)
        });
        let comfy = ServeurComfy::new(
            comfy::Lancement {
                dossier: comfyui,
                port: PORT_COMFYUI,
                chemins_modeles: dossier.cache().join("comfyui_chemins.yaml"),
                travail: dossier.cache().join(DOSSIER_TRAVAIL),
            },
            emplacements.data.clone(),
        );
        let llama = ServeurLlama::new(PORT_LLAMA, emplacements.data.clone());
        let garde = Arc::new(Garde::default());
        Ok(Self {
            catalogue,
            dossier_moteurs: emplacements.moteurs.clone(),
            dossier,
            orchestrateur: Arc::new(Mutex::new(
                Orchestrateur::new(comfy, llama, Arc::clone(&garde))
                    .avec_modeles(emplacements.modeles.clone()),
            )),
            garde,
            tache: Arc::new(Mutex::new(None)),
            annuler: Arc::new(AtomicBool::new(false)),
            ecriture_annulee: Arc::new(AtomicBool::new(false)),
        })
    }
}

impl Moteurs {
    /// Le moteur en cours d'installation, pour l'icône de notification.
    pub fn installation_en_cours(&self) -> Option<String> {
        let tache = self.tache.lock().ok()?;
        tache.as_ref().filter(|t| !t.fini).map(|t| t.nom.clone())
    }

    /// Un moteur travaille-t-il : le LLM écrit, un rendu, une mise en place ? Leur verrou est tenu tout du long. Un
    /// verrou pris un instant (une lecture d'état) ne compte pas : il est redemandé pendant une seconde.
    pub fn au_travail(&self) -> bool {
        verrou_tenu(&self.orchestrateur, Duration::from_secs(1))
    }

    /// Rend la carte graphique (voir [`liberer_carte`]), pour le menu de l'icône.
    ///
    /// # Errors
    /// Les moteurs ne se sont pas libérés.
    pub fn liberer(&self) -> Result<(), String> {
        liberer_la_carte(&self.orchestrateur, &self.dossier)
    }
}

/// Prend ce verrou en l'attendant au plus `delai`. Laissé par un fil qui a paniqué, il se prend aussi : plus personne
/// ne travaille.
fn prendre<T>(verrou: &Mutex<T>, delai: Duration) -> Option<MutexGuard<'_, T>> {
    let fin = Instant::now() + delai;
    loop {
        match verrou.try_lock() {
            Ok(garde) => return Some(garde),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() < fin => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}

/// Ce verrou reste-t-il pris pendant tout ce délai ?
fn verrou_tenu<T>(verrou: &Mutex<T>, delai: Duration) -> bool {
    prendre(verrou, delai).is_none()
}

/// Le ComfyUI de l'utilisateur, s'il en a choisi un (`emplacements.comfyui` de `reglages.json`, comme en v2), ou
/// celui d'une v2 reprise pour un essai.
fn comfyui_externe(dossier: &Dossier) -> Option<PathBuf> {
    studio_coeur::emplacements::moteur_externe(dossier, "comfyui")
}

/// Les moteurs pris ailleurs que dans le dossier d'Aria : le ComfyUI choisi.
fn externes(dossier: &Dossier) -> std::collections::BTreeMap<String, PathBuf> {
    ["comfyui", "llama", "llama-prism"]
        .into_iter()
        .filter_map(|id| studio_coeur::emplacements::moteur_externe(dossier, id).map(|c| (id.to_owned(), c)))
        .collect()
}

/// Les outils d'extraction des 7z de ce PC, et leur lancement.
#[cfg(windows)]
fn outils() -> (Extracteurs, moteurs::systeme::Systeme) {
    (moteurs::systeme::extracteurs(), moteurs::systeme::Systeme)
}

/// Hors de Windows, il n'y a ni tar de Windows ni 7-Zip à chercher.
#[cfg(not(windows))]
fn outils() -> (Extracteurs, SansOutil) {
    (Extracteurs::default(), SansOutil)
}

#[cfg(not(windows))]
struct SansOutil;

#[cfg(not(windows))]
impl moteurs::Lanceur for SansOutil {
    fn lancer(&self, _commande: &[std::ffi::OsString]) -> io::Result<moteurs::Sortie> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "seulement sous Windows",
        ))
    }
}

/// GitHub en HTTPS, avec les certificats et le proxy de Windows (comme les mises à jour) ; les redirections vers
/// le serveur de fichiers de GitHub sont suivies, l'empreinte SHA-256 fait foi.
struct Github(Agent);

impl Github {
    fn new() -> Self {
        Self(
            Agent::config_builder()
                .https_only(true)
                .timeout_connect(Some(Duration::from_secs(30)))
                .timeout_per_read(Some(Duration::from_secs(120)))
                .http_status_as_error(false)
                .user_agent(format!("{}/{}", identite::NOM_EXE, identite::VERSION))
                .tls_config(
                    TlsConfig::builder()
                        .provider(TlsProvider::NativeTls)
                        .root_certs(RootCerts::PlatformVerifier)
                        .build(),
                )
                .build()
                .into(),
        )
    }
}

impl Reseau for Github {
    fn ouvrir(&self, adresse: &str, depuis: u64) -> io::Result<(u16, Box<dyn Read>)> {
        let mut requete = self.0.get(adresse);
        if depuis > 0 {
            requete = requete.header("Range", format!("bytes={depuis}-"));
        }
        let reponse = requete.call().map_err(io::Error::other)?;
        let statut = reponse.status().as_u16();
        Ok((statut, Box::new(reponse.into_body().into_reader())))
    }
}

/// De quoi lire l'état des moteurs hors du fil de l'interface (l'assistant en a besoin aussi).
pub(crate) fn lecteur_etats(etat: &Moteurs) -> impl FnOnce() -> Vec<EtatMoteur> + Send + 'static {
    let catalogue = etat.catalogue.clone();
    let dossier_moteurs = etat.dossier_moteurs.clone();
    let dossier = etat.dossier.clone();
    move || {
        let externes = externes(&dossier);
        let (extracteurs, _) = outils();
        moteurs::etat(&catalogue, &dossier_moteurs, &externes, &extracteurs, port_occupe)
    }
}

/// L'état des moteurs et de la carte.
#[tauri::command]
pub async fn lire_moteurs(moteurs: State<'_, Moteurs>) -> Result<EtatMoteurs, String> {
    let catalogue = moteurs.catalogue.clone();
    let dossier_moteurs = moteurs.dossier_moteurs.clone();
    let dossier = moteurs.dossier.clone();
    let tache = moteurs.tache.lock().ok().and_then(|t| t.clone());
    let attente = moteurs.garde.attente();
    // NVML, tar --version et les ports : à faire hors du fil de l'interface.
    tauri::async_runtime::spawn_blocking(move || {
        let externes = externes(&dossier);
        let (extracteurs, _) = outils();
        EtatMoteurs {
            carte: carte::lire(catalogue.pilote_min),
            moteurs: moteurs::etat(&catalogue, &dossier_moteurs, &externes, &extracteurs, port_occupe),
            tache,
            attente,
        }
    })
    .await
    .map_err(|e| format!("état des moteurs illisible : {e}"))
}

/// La VRAM utilisée et totale de la carte à l'instant (NVML), pour le fond des pastilles de l'état en direct ;
/// rien sans carte NVIDIA.
#[tauri::command]
pub async fn lire_vram() -> Result<Option<Vram>, String> {
    // NVML : à lire hors du fil de l'interface.
    tauri::async_runtime::spawn_blocking(carte::vram_directe)
        .await
        .map_err(|e| format!("VRAM illisible : {e}"))
}

/// Lance l'installation d'un moteur en arrière-plan ; son avancement se lit avec [`lire_moteurs`].
#[tauri::command]
pub fn installer_moteur(moteurs: State<'_, Moteurs>, id: String) -> Result<(), String> {
    let nom = moteurs
        .catalogue
        .moteur(&id)
        .map(|m| m.nom.clone())
        .ok_or_else(|| format!("Moteur inconnu : {id}"))?;
    {
        let mut tache = moteurs
            .tache
            .lock()
            .map_err(|_| "suivi des installations indisponible".to_owned())?;
        if let Some(en_cours) = tache.as_ref().filter(|t| !t.fini) {
            return Err(format!("Une installation est déjà en cours ({})", en_cours.nom));
        }
        *tache = Some(Tache {
            id: id.clone(),
            nom,
            etape: "Préparation".to_owned(),
            ..Tache::default()
        });
    }
    moteurs.annuler.store(false, Ordering::Relaxed);
    let catalogue = moteurs.catalogue.clone();
    let dossier_moteurs = moteurs.dossier_moteurs.clone();
    let dossier = moteurs.dossier.clone();
    let orchestrateur = Arc::clone(&moteurs.orchestrateur);
    let tache = Arc::clone(&moteurs.tache);
    let annuler = Arc::clone(&moteurs.annuler);
    std::thread::spawn(move || {
        let resultat = installer(
            &catalogue,
            &id,
            &dossier_moteurs,
            &orchestrateur,
            &tache,
            &annuler,
        );
        match &resultat {
            Ok(fiche) => journal::noter(
                &dossier,
                "Moteur installé",
                &format!("{id} {}", fiche.version),
                journal::Resultat::Ok,
                None,
            ),
            Err(erreur) => journal::noter(
                &dossier,
                "Installation d'un moteur en échec",
                &id,
                journal::Resultat::Erreur,
                Some(erreur),
            ),
        }
        if let Ok(mut suivi) = tache.lock()
            && let Some(suivi) = suivi.as_mut()
        {
            suivi.fini = true;
            match resultat {
                Ok(_) => suivi.etape = "Installé ✓".to_owned(),
                Err(erreur) => suivi.erreur = Some(erreur),
            }
        }
    });
    Ok(())
}

fn installer(
    catalogue: &Catalogue,
    id: &str,
    dossier_moteurs: &Path,
    orchestrateur: &Mutex<Orchestrateur>,
    tache: &Mutex<Option<Tache>>,
    annuler: &AtomicBool,
) -> Result<Fiche, String> {
    let moteur = catalogue
        .moteur(id)
        .ok_or_else(|| format!("Moteur inconnu : {id}"))?;
    std::fs::create_dir_all(dossier_moteurs).map_err(|e| format!("{} : {e}", dossier_moteurs.display()))?;
    let libre = crate::disque::espace(dossier_moteurs).ok().map(|e| e.libre);
    let mut progression = |etape: &str, fait: u64, total: u64| {
        if let Ok(mut suivi) = tache.lock()
            && let Some(suivi) = suivi.as_mut()
        {
            etape.clone_into(&mut suivi.etape);
            suivi.fait = fait;
            suivi.total = total;
        }
        !annuler.load(Ordering::Relaxed)
    };
    let (extracteurs, lanceur) = outils();
    // Le moteur est arrêté par l'orchestrateur au moment de l'échange, pas avant : on télécharge pendant qu'il
    // sert encore.
    let prepare = moteurs::preparer(
        catalogue,
        id,
        dossier_moteurs,
        libre,
        false,
        &Github::new(),
        &extracteurs,
        &lanceur,
        &mut progression,
    )?;
    let _ = progression("Mise en place (attend la fin d'une génération en cours)", 0, 0);
    let mut orchestrateur = orchestrateur
        .lock()
        .map_err(|_| "orchestrateur des moteurs indisponible".to_owned())?;
    orchestrateur.sans_moteur(id);
    moteurs::mettre_en_place(prepare, port_occupe(&moteur.port))
}

/// Annule l'installation en cours, seulement pendant un téléchargement (le `.part` est gardé pour reprendre).
#[tauri::command]
pub fn annuler_installation_moteur(moteurs: State<'_, Moteurs>) {
    let telechargement = moteurs
        .tache
        .lock()
        .ok()
        .and_then(|t| {
            t.as_ref()
                .map(|t| !t.fini && t.etape.starts_with("Téléchargement"))
        })
        .unwrap_or(false);
    if telechargement {
        moteurs.annuler.store(true, Ordering::Relaxed);
    }
}

/// Revient à la version précédente d'un moteur ; rend la version qui revient (rien si elle avait été posée à la
/// main).
#[tauri::command]
pub async fn revenir_moteur(moteurs: State<'_, Moteurs>, id: String) -> Result<Option<String>, String> {
    let catalogue = moteurs.catalogue.clone();
    let dossier_moteurs = moteurs.dossier_moteurs.clone();
    let dossier = moteurs.dossier.clone();
    let orchestrateur = Arc::clone(&moteurs.orchestrateur);
    let tache = Arc::clone(&moteurs.tache);
    tauri::async_runtime::spawn_blocking(move || {
        let port = catalogue.moteur(&id).map(|m| m.port.clone()).unwrap_or_default();
        let fiche = {
            let mut orchestrateur = orchestrateur
                .lock()
                .map_err(|_| "orchestrateur des moteurs indisponible".to_owned())?;
            orchestrateur.sans_moteur(&id);
            moteurs::revenir(&catalogue, &id, &dossier_moteurs, port_occupe(&port))?
        };
        let version = fiche.map(|f| f.version);
        journal::noter(
            &dossier,
            "Moteur : retour à la version précédente",
            &format!("{id} {}", version.as_deref().unwrap_or("posée à la main")),
            journal::Resultat::Ok,
            None,
        );
        // Le message « Installé ✓ » de ce moteur ne vaut plus.
        if let Ok(mut suivi) = tache.lock()
            && suivi.as_ref().is_some_and(|t| t.fini && t.id == id)
        {
            *suivi = None;
        }
        Ok(version)
    })
    .await
    .map_err(|e| format!("retour impossible : {e}"))?
}

/// Ce chemin mène-t-il à un lecteur réseau (ou à un partage UNC) ? Demandé à Windows, lettre du lecteur seulement.
#[cfg(windows)]
fn lecteur_reseau(chemin: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::core::PCWSTR;

    /// `GetDriveType` : un lecteur réseau.
    const DRIVE_REMOTE: u32 = 4;
    let Some(Component::Prefix(prefixe)) = chemin.components().next() else {
        return false;
    };
    let lettre = match prefixe.kind() {
        Prefix::Disk(l) | Prefix::VerbatimDisk(l) => l,
        Prefix::UNC(..) | Prefix::VerbatimUNC(..) => return true,
        _ => return false,
    };
    let racine: Vec<u16> = format!("{}:\\", char::from(lettre))
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY : `racine` se termine par un zéro et vit jusqu'à la fin de l'appel ; Windows ne fait que la lire.
    #[allow(unsafe_code)]
    let genre = unsafe { GetDriveTypeW(PCWSTR(racine.as_ptr())) };
    genre == DRIVE_REMOTE
}

/// Hors de Windows, pas de lecteur réseau à lettre.
#[cfg(not(windows))]
fn lecteur_reseau(_chemin: &Path) -> bool {
    false
}

/// « J'ai déjà ComfyUI », comme en v2 : un ComfyUI portable de ce PC, vérifié en le lançant une fois (jusqu'à une
/// minute) pour lire ses nœuds, puis utilisé tout de suite (`emplacements.comfyui` de `reglages.json`). Rien :
/// revenir au ComfyUI d'Aria.
#[tauri::command]
pub async fn choisir_comfyui(moteurs: State<'_, Moteurs>, chemin: Option<String>) -> Result<(), String> {
    let catalogue = moteurs.catalogue.clone();
    let dossier_moteurs = moteurs.dossier_moteurs.clone();
    let dossier = moteurs.dossier.clone();
    let orchestrateur = Arc::clone(&moteurs.orchestrateur);
    if moteurs
        .tache
        .lock()
        .map_err(|_| "suivi des installations indisponible".to_owned())?
        .as_ref()
        .is_some_and(|t| !t.fini)
    {
        return Err("Une installation est en cours : attends qu'elle finisse".to_owned());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let moteur = catalogue
            .moteur("comfyui")
            .ok_or_else(|| "ComfyUI absent du catalogue".to_owned())?;
        let celui_d_aria = dossier_moteurs.join(&moteur.dossier);
        let choisi = chemin
            .filter(|c| !c.trim().is_empty())
            .map(|c| moteurs::examiner_comfyui(&c, &celui_d_aria, &moteur.version, lecteur_reseau))
            .transpose()?;
        let mut orchestrateur = orchestrateur
            .lock()
            .map_err(|_| "orchestrateur des moteurs indisponible".to_owned())?;
        orchestrateur.sans_moteur("comfyui");
        if let Some(choisi) = &choisi {
            if orchestrateur.comfy.est_pret() {
                return Err(
                    "Un ComfyUI tourne déjà sur le port d'Aria : arrête-le avant la vérification".to_owned(),
                );
            }
            let ancien = orchestrateur.comfy.lancement().dossier.clone();
            orchestrateur.comfy.changer_de_dossier(choisi.clone());
            let connus = orchestrateur.comfyui().and_then(|c| c.noeuds());
            orchestrateur.sans_moteur("comfyui");
            let probleme = match connus {
                Ok(connus) => {
                    let manquants = moteurs::noeuds_manquants(&connus);
                    (!manquants.is_empty()).then(|| {
                        format!(
                            "Il manque à ce ComfyUI des nœuds dont Aria se sert : {}",
                            manquants.join(", ")
                        )
                    })
                }
                Err(e) => Some(format!("Ce ComfyUI ne démarre pas : {e}")),
            };
            if let Some(probleme) = probleme {
                orchestrateur.comfy.changer_de_dossier(ancien);
                return Err(probleme);
            }
        }
        reglages::modifier_section(&dossier, "emplacements", |s| match &choisi {
            Some(d) => {
                s.insert(
                    "comfyui".to_owned(),
                    serde_json::Value::String(d.display().to_string()),
                );
            }
            None => {
                s.remove("comfyui");
            }
        })
        .map_err(|e| e.to_string())?;
        // Sans le chemin : il dit comment l'utilisateur range son PC.
        let objet = if choisi.is_some() {
            "le tien"
        } else {
            "celui d'Aria"
        };
        orchestrateur
            .comfy
            .changer_de_dossier(choisi.unwrap_or(celui_d_aria));
        journal::noter(&dossier, "ComfyUI choisi", objet, journal::Resultat::Ok, None);
        Ok(())
    })
    .await
    .map_err(|e| format!("choix de ComfyUI impossible : {e}"))?
}

/// Rend la carte graphique : ComfyUI vide sa VRAM, llama-server s'arrête.
#[tauri::command]
pub async fn liberer_carte(moteurs: State<'_, Moteurs>) -> Result<(), String> {
    let orchestrateur = Arc::clone(&moteurs.orchestrateur);
    let dossier = moteurs.dossier.clone();
    tauri::async_runtime::spawn_blocking(move || liberer_la_carte(&orchestrateur, &dossier))
        .await
        .map_err(|e| format!("libération impossible : {e}"))?
}

/// Le travail de [`liberer_carte`], aussi lancé par le menu de l'icône : bloque tant qu'un rendu tient les moteurs.
fn liberer_la_carte(orchestrateur: &Mutex<Orchestrateur>, dossier: &Dossier) -> Result<(), String> {
    orchestrateur
        .lock()
        .map_err(|_| "orchestrateur des moteurs indisponible".to_owned())?
        .liberer()?;
    journal::noter(
        dossier,
        "Carte graphique libérée",
        "",
        journal::Resultat::Ok,
        None,
    );
    Ok(())
}

/// Au lancement d'Aria, hors du fil de l'interface : reprend un ComfyUI resté seul.
pub fn reprendre(moteurs: &Moteurs) {
    let orchestrateur = Arc::clone(&moteurs.orchestrateur);
    std::thread::spawn(move || {
        if let Ok(mut orchestrateur) = orchestrateur.lock() {
            orchestrateur.reprendre();
        }
    });
}

/// Demande à ce qui travaille de s'arrêter : l'écriture du LLM et la mise en place d'un moteur.
pub fn annuler_les_travaux(moteurs: &Moteurs) {
    // Compté comme un ✕ : une écriture encore en attente ne rabaissera pas le drapeau.
    crate::scenario::annuler_les_ecritures(moteurs);
    moteurs.annuler.store(true, Ordering::Relaxed);
}

/// Comme [`arreter`], sans attendre plus de `delai` qu'un moteur lâche la carte : faux s'il travaille encore.
pub fn arreter_sans_attendre(moteurs: &Moteurs, delai: Duration) -> bool {
    let Some(mut orchestrateur) = prendre(&moteurs.orchestrateur, delai) else {
        return false;
    };
    orchestrateur.arreter();
    true
}

/// Ce que la fermeture attend qu'un moteur lâche la carte.
const ATTENTE_FERMETURE: Duration = Duration::from_secs(3);

/// À la fermeture d'Aria : les moteurs qu'elle a lancés s'arrêtent. Quitter aboutit toujours : un moteur qui travaille
/// encore n'est pas attendu, Windows l'arrête avec Aria.
pub fn arreter(moteurs: &Moteurs) {
    arreter_sans_attendre(moteurs, ATTENTE_FERMETURE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_verrou_libre_se_prend_et_un_verrou_tenu_s_abandonne() {
        let verrou = Mutex::new(1);
        let garde = prendre(&verrou, Duration::ZERO).unwrap();
        assert!(prendre(&verrou, Duration::from_millis(100)).is_none());
        drop(garde);
        assert_eq!(*prendre(&verrou, Duration::ZERO).unwrap(), 1);
    }

    #[test]
    fn un_verrou_tenu_se_voit_et_un_verrou_pris_un_instant_ne_compte_pas() {
        let verrou = Arc::new(Mutex::new(()));
        assert!(!verrou_tenu(&verrou, Duration::ZERO));
        let garde = verrou.lock().unwrap();
        assert!(verrou_tenu(&verrou, Duration::from_millis(100)));
        let copie = Arc::clone(&verrou);
        let attente = std::thread::spawn(move || verrou_tenu(&copie, Duration::from_secs(20)));
        drop(garde);
        assert!(!attente.join().unwrap());
    }

    #[test]
    fn quitter_aboutit_meme_quand_un_moteur_travaille() {
        let temp = tempfile::tempdir().unwrap();
        let emplacements = Emplacements::decider(&Dossier::a(temp.path().join(".Aria-Studio")));
        let moteurs = Arc::new(Moteurs::new(&emplacements).unwrap());
        // Une génération, ou une attente de la carte, tient l'orchestrateur.
        let occupe = moteurs.orchestrateur.lock().unwrap();
        let copie = Arc::clone(&moteurs);
        let (envoi, reception) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            arreter(&copie);
            let _ = envoi.send(());
        });
        let fini = reception.recv_timeout(Duration::from_secs(10));
        drop(occupe);
        assert!(fini.is_ok(), "la fermeture attend le moteur sans fin");
    }
}
