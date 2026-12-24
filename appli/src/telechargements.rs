//! La page Modèles, première partie : les workflows livrés et les LLM du catalogue, ce qui leur manque, et la file
//! de téléchargement (Hugging Face et Civitai, avec les clés de Réglages). Le travail est dans le cœur
//! (`studio_coeur::telechargement`, `studio_coeur::installations`) ; ici, le HTTPS, les clés et les commandes.

use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use studio_coeur::cles::{self, Source};
use studio_coeur::collection::{self, Collection, Corbeille, ReglageLora};
use studio_coeur::emplacements::Emplacements;
use studio_coeur::installations::{self, EtatLlm, EtatWorkflow};
use studio_coeur::telechargement::{Contexte, Reseau, Tache, Telechargeur};
use studio_coeur::usages::{self, Usages};
use studio_coeur::{Dossier, identite};
use tauri::State;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::disque;

/// Hugging Face et Civitai en HTTPS, avec les certificats et le proxy de Windows. Les redirections vers leurs serveurs
/// de fichiers sont suivies (sans la clé, que ureq ne renvoie pas à un autre hôte) ; l'empreinte SHA-256 fait foi.
pub(crate) struct Https(Agent);

impl Https {
    pub(crate) fn new() -> Self {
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

impl Reseau for Https {
    fn ouvrir(
        &self,
        adresse: &str,
        entetes: &[(String, String)],
        depuis: u64,
    ) -> io::Result<(u16, Box<dyn Read>)> {
        let mut requete = self.0.get(adresse);
        for (nom, valeur) in entetes {
            requete = requete.header(nom.as_str(), valeur.as_str());
        }
        if depuis > 0 {
            requete = requete.header("Range", format!("bytes={depuis}-"));
        }
        let reponse = requete.call().map_err(io::Error::other)?;
        let statut = reponse.status().as_u16();
        Ok((statut, Box::new(reponse.into_body().into_reader())))
    }
}

/// La clé d'une source, lue à chaque téléchargement (une clé collée entre-temps sert aussitôt).
#[cfg(windows)]
fn cle_de(dossier: &Dossier, source: Source) -> Option<String> {
    let protection = studio_coeur::secrets::Dpapi;
    let coffre = studio_coeur::secrets::Coffre::du_dossier(dossier, &protection);
    cles::cle(&coffre, source)
}

/// Hors de Windows, pas de coffre : la variable d'environnement seule.
#[cfg(not(windows))]
fn cle_de(_dossier: &Dossier, source: Source) -> Option<String> {
    std::env::var(source.variable())
        .ok()
        .filter(|v| !v.trim().is_empty())
}

/// La file de ce lancement.
pub fn demarrer(emplacements: &Emplacements) -> Arc<Telechargeur> {
    let dossier = emplacements.dossier.clone();
    let pour_les_cles = dossier.clone();
    Arc::new(Telechargeur::demarrer(
        Contexte {
            dossier,
            data: emplacements.data.clone(),
            modeles: emplacements.modeles.clone(),
            entetes: Box::new(move |source| {
                Source::depuis(source)
                    .and_then(|s| cle_de(&pour_les_cles, s))
                    .map(|cle| vec![("Authorization".to_owned(), format!("Bearer {cle}"))])
                    .unwrap_or_default()
            }),
            espace_libre: Box::new(|chemin| disque::espace(chemin).ok().map(|e| e.libre)),
        },
        Https::new(),
    ))
}

/// Ce que montre la page Modèles.
#[derive(Debug, Clone, Serialize)]
pub struct EtatModeles {
    pub workflows: Vec<EtatWorkflow>,
    pub llm: Vec<EtatLlm>,
    pub taches: Vec<Tache>,
}

async fn hors_interface<T: Send + 'static>(
    file: &State<'_, Arc<Telechargeur>>,
    travail: impl FnOnce(&Telechargeur) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let file = Arc::clone(file);
    tauri::async_runtime::spawn_blocking(move || travail(&file))
        .await
        .map_err(|e| format!("Modèles indisponibles : {e}"))?
}

/// Les workflows, les LLM du catalogue et la file.
#[tauri::command]
pub async fn etat_modeles(file: State<'_, Arc<Telechargeur>>) -> Result<EtatModeles, String> {
    hors_interface(&file, |f| {
        let modeles = &f.contexte().modeles;
        Ok(EtatModeles {
            workflows: installations::workflows(modeles, &reglages_des_workflows(&f.contexte().dossier)),
            llm: installations::llm(modeles),
            taches: f.taches(),
        })
    })
    .await
}

/// La file de téléchargement.
#[tauri::command]
pub fn lire_telechargements(file: State<'_, Arc<Telechargeur>>) -> Vec<Tache> {
    file.taches()
}

/// Les steps validés par l'utilisateur : un checkpoint à valider ne dispense pas du modèle d'origine.
fn reglages_des_workflows(dossier: &Dossier) -> serde_json::Map<String, serde_json::Value> {
    studio_coeur::reglages::section(dossier, "workflows").unwrap_or_default()
}

/// Ce qu'une mise en file a donné.
pub(crate) struct EnFile {
    /// Les téléchargements ajoutés.
    pub ajoutes: Vec<String>,
    /// Les fichiers que la file avait déjà.
    pub deja_en_file: Vec<String>,
}

/// Met en file ce qui manque, comme la v2 : un fichier déjà dans la file n'est pas une erreur. Un fichier déjà installé
/// sous un autre nom n'empêche pas les suivants ; sa raison se dit quand il ne reste rien d'autre à mettre en file.
pub(crate) fn mettre_en_file(
    file: &Telechargeur,
    a_faire: Vec<(studio_coeur::telechargement::Fiche, String)>,
) -> Result<EnFile, String> {
    let mut envoi = EnFile {
        ajoutes: Vec::new(),
        deja_en_file: Vec::new(),
    };
    let mut deja_ailleurs = None;
    for (fiche, dossier) in a_faire {
        let nom = fiche.nom.clone();
        match file.ajouter(fiche, &dossier) {
            Ok(tache) => envoi.ajoutes.push(tache.id),
            Err(e) if e == "Ce fichier est déjà dans la file" => envoi.deja_en_file.push(nom),
            Err(e) if e.starts_with("Déjà installé sous un autre nom") => {
                deja_ailleurs.get_or_insert(format!("{nom} : {e}"));
            }
            Err(e) => return Err(format!("{nom} : {e}")),
        }
    }
    match deja_ailleurs {
        Some(raison) if envoi.ajoutes.is_empty() && envoi.deja_en_file.is_empty() => Err(raison),
        _ => Ok(envoi),
    }
}

/// Met en file les fichiers manquants d'un workflow (le clic, après lecture de sa licence, vaut accord).
#[tauri::command]
pub async fn telecharger_workflow(file: State<'_, Arc<Telechargeur>>, id: String) -> Result<usize, String> {
    hors_interface(&file, move |f| {
        let reglages = reglages_des_workflows(&f.contexte().dossier);
        let a_faire = installations::manquants(&f.contexte().modeles, &reglages, &id)?;
        Ok(mettre_en_file(f, a_faire)?.ajoutes.len())
    })
    .await
}

/// Met en file un LLM du catalogue, avec la consigne et la vision d'un spécialiste.
#[tauri::command]
pub async fn installer_llm(file: State<'_, Arc<Telechargeur>>, fichier: String) -> Result<usize, String> {
    hors_interface(&file, move |f| {
        let a_faire = installations::llm_manquant(&f.contexte().modeles, &fichier)?;
        Ok(mettre_en_file(f, a_faire)?.ajoutes.len())
    })
    .await
}

/// Annule un téléchargement.
#[tauri::command]
pub fn annuler_telechargement(file: State<'_, Arc<Telechargeur>>, id: String) -> Result<Tache, String> {
    file.annuler(&id)
}

// --- Ma collection et la corbeille des modèles --------------------------------------------------------------------

/// Ce qui est installé, rangé comme en v2.
#[tauri::command]
pub async fn collection_modeles(file: State<'_, Arc<Telechargeur>>) -> Result<Collection, String> {
    hors_interface(&file, |f| {
        let c = f.contexte();
        Ok(collection::collection(&c.dossier, &c.data, &c.modeles))
    })
    .await
}

/// Valide les steps d'un checkpoint de famille par sa clé (`<dossier>/<fichier>`).
#[tauri::command]
pub async fn valider_steps_modele(
    file: State<'_, Arc<Telechargeur>>,
    cle: String,
    steps: u64,
) -> Result<(), String> {
    hors_interface(&file, move |f| {
        let c = f.contexte();
        collection::valider_checkpoint(&c.dossier, &c.data, &c.modeles, &cle, steps)
    })
    .await
}

/// Règle les mots déclencheurs et la force d'une LoRA.
#[tauri::command]
pub async fn regler_lora(
    file: State<'_, Arc<Telechargeur>>,
    cle: String,
    declencheurs: String,
    force: f64,
) -> Result<ReglageLora, String> {
    hors_interface(&file, move |f| {
        let c = f.contexte();
        collection::regler_lora(&c.dossier, &c.data, &c.modeles, &cle, &declencheurs, force)
    })
    .await
}

/// Revient aux mots et à la force de la source d'une LoRA.
#[tauri::command]
pub async fn oublier_reglage_lora(
    file: State<'_, Arc<Telechargeur>>,
    cle: String,
) -> Result<ReglageLora, String> {
    hors_interface(&file, move |f| {
        let c = f.contexte();
        collection::oublier_reglage_lora(&c.dossier, &c.data, &c.modeles, &cle)
    })
    .await
}

/// Met un modèle de la collection à la corbeille, téléchargé par Aria ou déposé à la main (rien n'est effacé).
#[tauri::command]
pub async fn jeter_modele(file: State<'_, Arc<Telechargeur>>, cle: String) -> Result<(), String> {
    hors_interface(&file, move |f| {
        if f.occupe() {
            return Err("Des téléchargements sont en cours : attends qu'ils finissent".to_owned());
        }
        let c = f.contexte();
        collection::mettre_a_la_corbeille(&c.dossier, &c.data, &c.modeles, &cle)
    })
    .await
}

/// La corbeille des modèles.
#[tauri::command]
pub async fn corbeille_modeles(file: State<'_, Arc<Telechargeur>>) -> Result<Corbeille, String> {
    hors_interface(&file, |f| {
        let c = f.contexte();
        Ok(collection::corbeille(&c.data, &c.modeles))
    })
    .await
}

/// Remet un modèle de la corbeille à sa place.
#[tauri::command]
pub async fn restaurer_modele(file: State<'_, Arc<Telechargeur>>, cle: String) -> Result<(), String> {
    hors_interface(&file, move |f| {
        if f.occupe() {
            return Err("Des téléchargements sont en cours : attends qu'ils finissent".to_owned());
        }
        let c = f.contexte();
        collection::restaurer(&c.dossier, &c.data, &c.modeles, &cle)
    })
    .await
}

/// Ce que « Vider la corbeille » a effacé.
#[derive(Debug, Clone, Serialize)]
pub struct Vidage {
    pub effaces: usize,
    pub liberes: u64,
}

/// Efface pour de bon les modèles de la corbeille.
#[tauri::command]
pub async fn vider_corbeille_modeles(file: State<'_, Arc<Telechargeur>>) -> Result<Vidage, String> {
    hors_interface(&file, |f| {
        let c = f.contexte();
        let (effaces, liberes) = collection::vider_corbeille(&c.dossier, &c.data, &c.modeles)?;
        Ok(Vidage { effaces, liberes })
    })
    .await
}

// --- Onglets d'usage ------------------------------------------------------------------------------------------

/// Les onglets d'usage (Texte → image, Image → image, Vidéo).
#[tauri::command]
pub async fn usages_modeles(file: State<'_, Arc<Telechargeur>>) -> Result<Usages, String> {
    hors_interface(&file, |f| {
        let c = f.contexte();
        Ok(usages::usages(&c.dossier, &c.data, &c.modeles))
    })
    .await
}

/// Le workflow par défaut d'un usage.
#[tauri::command]
pub async fn definir_favori(
    file: State<'_, Arc<Telechargeur>>,
    cle: String,
    workflow: String,
) -> Result<(), String> {
    hors_interface(&file, move |f| {
        let c = f.contexte();
        usages::definir_favori(&c.dossier, &c.modeles, &cle, &workflow)
    })
    .await
}

/// Le LLM qui réécrit pour un workflow ; rien : le LLM par défaut.
#[tauri::command]
pub async fn definir_llm_workflow(
    file: State<'_, Arc<Telechargeur>>,
    workflow: String,
    llm: Option<String>,
) -> Result<(), String> {
    hors_interface(&file, move |f| {
        let c = f.contexte();
        usages::definir_llm(
            &c.dossier,
            &c.modeles,
            &workflow,
            llm.as_deref().filter(|l| !l.is_empty()),
        )
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_coeur::telechargement::Fiche;

    struct HorsLigne;

    impl Reseau for HorsLigne {
        fn ouvrir(&self, _: &str, _: &[(String, String)], _: u64) -> io::Result<(u16, Box<dyn Read>)> {
            Err(io::Error::other("hors ligne"))
        }
    }

    #[test]
    fn un_fichier_installe_sous_un_autre_nom_n_arrete_pas_les_suivants() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let modeles = temp.path().join("modeles");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(modeles.join("llm")).unwrap();
        std::fs::write(modeles.join("llm/ancien.gguf"), b"x").unwrap();
        std::fs::write(
            data.join("modeles.json"),
            r#"{"llm/ancien.gguf": {"sha256": "aa"}}"#,
        )
        .unwrap();
        let file = Telechargeur::demarrer(
            Contexte {
                dossier: Dossier::a(temp.path()),
                data,
                modeles,
                entetes: Box::new(|_| Vec::new()),
                espace_libre: Box::new(|_| Some(1 << 40)),
            },
            HorsLigne,
        );
        let fiche = |nom: &str, sha256: Option<&str>| Fiche {
            nom: nom.to_owned(),
            taille: 1,
            sha256: sha256.map(str::to_owned),
            url: format!("https://exemple.test/{nom}"),
            ..Fiche::default()
        };
        let deja = (fiche("neuf.gguf", Some("aa")), "llm".to_owned());
        let autre = (fiche("autre.gguf", None), "llm".to_owned());
        let envoi = mettre_en_file(&file, vec![deja.clone(), autre]).unwrap();
        assert_eq!(envoi.ajoutes.len(), 1);
        // Rien d'autre à mettre en file : la raison se dit.
        assert_eq!(
            mettre_en_file(&file, vec![deja]).err(),
            Some("neuf.gguf : Déjà installé sous un autre nom : llm/ancien.gguf".to_owned())
        );
    }
}
