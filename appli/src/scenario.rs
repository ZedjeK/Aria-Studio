//! Le Scénario : les listes guidées et l'assemblage du prompt (`studio_coeur::listes`), l'écriture du prompt et la
//! traduction des précisions par le LLM (`studio_coeur::scenario`). Le travail est dans le cœur ; ici, les commandes.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use studio_coeur::comfy_serveur::Fichier;
use studio_coeur::conversation::{self, DemandeConversation, Tour};
use studio_coeur::decoupage::{self, Decoupe, DemandeDecoupage};
use studio_coeur::directions::{self, DemandeDirections, Directions};
use studio_coeur::emplacements::Emplacements;
use studio_coeur::expliquer::{self, DemandeExplication, Explication, Situation};
use studio_coeur::listes::{self, Assemblage, DemandeAssemblage, Structure, Sujet};
use studio_coeur::llama::{self, Lancement};
use studio_coeur::moteurs::Statut;
use studio_coeur::orchestrateur::{Actif, Orchestrateur};
use studio_coeur::personnages::{self, Personnage};
use studio_coeur::plateau::{EcritureAnnulable, Generateur, Plateau};
use studio_coeur::scenario::{self, DemandeEcriture, Ecrit};
use tauri::State;

use crate::moteurs::Moteurs;

/// Les ✕ Annuler et les écritures pas encore revenues. Toutes lisent le même drapeau : une neuve ne le rabaisse
/// qu'après le retour de celles que ✕ a arrêtées, sans quoi elles reprendraient.
struct Suite {
    annulations: u64,
    /// Chaque écriture en cours, par le nombre de ✕ faits à son départ.
    en_vie: Vec<Weak<u64>>,
    /// Pourquoi aucune écriture ne part plus : une mise à jour remplace Aria.
    fermee: Option<String>,
}

static SUITE: Mutex<Suite> = Mutex::new(Suite {
    annulations: 0,
    en_vie: Vec::new(),
    fermee: None,
});

/// Une écriture part : ce qu'elle garde jusqu'à son retour.
fn partir(suite: &Mutex<Suite>) -> Arc<u64> {
    let mut s = suite.lock().unwrap_or_else(PoisonError::into_inner);
    s.en_vie.retain(|e| e.strong_count() > 0);
    let depart = Arc::new(s.annulations);
    s.en_vie.push(Arc::downgrade(&depart));
    depart
}

/// ✕ Annuler : lève le drapeau de toutes les écritures parties.
fn arreter(suite: &Mutex<Suite>, drapeau: &AtomicBool) {
    let mut s = suite.lock().unwrap_or_else(PoisonError::into_inner);
    s.annulations += 1;
    drapeau.store(true, Ordering::Relaxed);
}

/// Rabaisse le drapeau pour l'écriture partie à `depart`, une fois revenues celles que ✕ avait arrêtées avant elle.
/// Arrêtée elle-même entre-temps, elle le trouve levé.
fn reprendre(suite: &Mutex<Suite>, depart: &u64, drapeau: &AtomicBool) {
    loop {
        {
            let s = suite.lock().unwrap_or_else(PoisonError::into_inner);
            if s.annulations != *depart {
                return;
            }
            if !s.en_vie.iter().filter_map(Weak::upgrade).any(|d| *d < *depart) {
                drapeau.store(false, Ordering::Relaxed);
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Ferme les écritures, si aucune n'est en cours. D'un seul geste sous le verrou : aucune ne se glisse entre la
/// question et la fermeture.
fn fermer(suite: &Mutex<Suite>, raison: &str) -> Result<(), String> {
    let mut s = suite.lock().unwrap_or_else(PoisonError::into_inner);
    if s.en_vie.iter().any(|e| e.strong_count() > 0) {
        return Err("une écriture du LLM est en cours".to_owned());
    }
    if let Some(deja) = &s.fermee {
        return Err(deja.clone());
    }
    s.fermee = Some(raison.to_owned());
    Ok(())
}

fn rouvrir(suite: &Mutex<Suite>) {
    suite.lock().unwrap_or_else(PoisonError::into_inner).fermee = None;
}

/// La raison du refus, tant que les écritures sont fermées.
fn permise(suite: &Mutex<Suite>) -> Result<(), String> {
    let s = suite.lock().unwrap_or_else(PoisonError::into_inner);
    s.fermee.clone().map_or(Ok(()), Err)
}

/// Les écritures fermées le temps d'une mise à jour ; elles rouvrent quand cette valeur tombe (mise à jour ratée).
pub(crate) struct Suspension(());

impl Drop for Suspension {
    fn drop(&mut self) {
        rouvrir(&SUITE);
    }
}

/// Ferme les écritures du LLM (Scénario, vérification d'image, MCP) avant que la mise à jour relance Aria.
///
/// # Errors
/// Une écriture est en cours, ou elles sont déjà fermées.
pub(crate) fn suspendre(raison: &str) -> Result<Suspension, String> {
    fermer(&SUITE, raison)?;
    Ok(Suspension(()))
}

/// Une écriture du Scénario, que ✕ Annuler arrête ; une nouvelle écriture repart sans annulation.
pub(crate) struct Ecriture {
    ecriture: EcritureAnnulable,
    depart: Arc<u64>,
}

impl Generateur for Ecriture {
    fn ecrire(&mut self, lancement: Lancement, demande: &llama::Demande) -> Result<llama::Reponse, String> {
        permise(&SUITE)?;
        reprendre(&SUITE, &self.depart, &self.ecriture.annule);
        self.ecriture.ecrire(lancement, demande)
    }

    fn televerser(&mut self, nom: &str, octets: &[u8]) -> Result<String, String> {
        self.ecriture.televerser(nom, octets)
    }

    fn generer(
        &mut self,
        api: &serde_json::Value,
        progression: &mut dyn FnMut(u64, u64),
        annule: &AtomicBool,
    ) -> Result<Vec<Fichier>, String> {
        self.ecriture.generer(api, progression, annule)
    }

    fn liberer(&mut self) -> Result<(), String> {
        self.ecriture.liberer()
    }
}

pub(crate) fn ecriture(moteurs: &Moteurs) -> Ecriture {
    ecriture_de(
        Arc::clone(&moteurs.orchestrateur),
        Arc::clone(&moteurs.ecriture_annulee),
    )
}

/// [`ecriture`] pour qui n'a pas les [`Moteurs`] sous la main (le serveur MCP).
pub(crate) fn ecriture_de(orchestrateur: Arc<Mutex<Orchestrateur>>, annule: Arc<AtomicBool>) -> Ecriture {
    Ecriture {
        ecriture: EcritureAnnulable {
            orchestrateur,
            annule,
        },
        depart: partir(&SUITE),
    }
}

/// ✕ Annuler : l'écriture en cours s'arrête (le LLM cesse d'écrire, la connexion est coupée).
#[tauri::command]
pub fn annuler_ecriture(moteurs: State<'_, Moteurs>) {
    annuler_les_ecritures(&moteurs);
}

/// Toutes les écritures parties s'arrêtent : ✕ Annuler, ou Aria qu'on quitte.
pub(crate) fn annuler_les_ecritures(moteurs: &Moteurs) {
    arreter(&SUITE, &moteurs.ecriture_annulee);
}

/// Les sujets du Scénario.
#[tauri::command]
pub fn sujets_scenario() -> Vec<Sujet> {
    listes::sujets()
}

/// Blocs, accordéons, valeurs et incompatibilités d'un sujet.
#[tauri::command]
pub fn structure_scenario(sujet: String) -> Result<Structure, String> {
    listes::structure(&sujet)
}

/// Le prompt assemblé à partir des choix, après contrôle des règles et du filtre AS-18.
#[tauri::command]
pub async fn assembler_prompt(
    lieux: State<'_, Emplacements>,
    demande: DemandeAssemblage,
) -> Result<Assemblage, String> {
    let dossier = lieux.dossier.clone();
    tauri::async_runtime::spawn_blocking(move || listes::assembler(&dossier, &demande))
        .await
        .map_err(|e| format!("Scénario indisponible : {e}"))?
}

/// « ✨ Écrire le prompt » : le LLM écrit le prompt d'un atelier pour le modèle cible (il prend la carte, comme au
/// Plateau).
#[tauri::command]
pub async fn ecrire_prompt_scenario(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    demande: DemandeEcriture,
) -> Result<Ecrit, String> {
    let contexte = plateau.contexte().clone();
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || {
        scenario::ecrire_prompt(&contexte, &mut orchestrateur, &demande)
    })
    .await
    .map_err(|e| format!("Scénario indisponible : {e}"))?
}

/// Traduit les précisions du Scénario en anglais.
#[tauri::command]
pub async fn traduire_precisions(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    texte: String,
    llm: Option<String>,
) -> Result<String, String> {
    let contexte = plateau.contexte().clone();
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || {
        scenario::traduire_precisions(&contexte, &mut orchestrateur, &texte, llm.as_deref())
    })
    .await
    .map_err(|e| format!("Scénario indisponible : {e}"))?
}

/// Atelier Séquence : le LLM écrit les prompts de tous les plans (✨ Tout écrire), ou d'un seul (✨ d'un plan), puis
/// les garde-fous du cœur les contrôlent.
#[tauri::command]
pub async fn decouper_sequence(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    demande: DemandeDecoupage,
) -> Result<Decoupe, String> {
    let contexte = plateau.contexte().clone();
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || decoupage::decouper(&contexte, &mut orchestrateur, &demande))
        .await
        .map_err(|e| format!("Scénario indisponible : {e}"))?
}

/// « Proposer des directions » : à partir d'une envie vague, le LLM propose trois directions distinctes, avant
/// d'écrire le prompt.
#[tauri::command]
pub async fn proposer_directions(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    demande: DemandeDirections,
) -> Result<Directions, String> {
    let contexte = plateau.contexte().clone();
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || {
        directions::proposer(&contexte, &mut orchestrateur, &demande)
    })
    .await
    .map_err(|e| format!("Scénario indisponible : {e}"))?
}

fn statut_lisible(statut: Statut) -> &'static str {
    match statut {
        Statut::Absent => "absent",
        Statut::Manuel => "installé à la main",
        Statut::Different => "installé dans une autre version",
        Statut::AJour => "à jour",
        Statut::Externe => "ComfyUI de l'utilisateur",
    }
}

/// « Expliquer » une erreur : la cause connue d'Aria (aussitôt, sans LLM), sinon l'analyse du LLM, avec l'état des
/// moteurs, la commande en cause et la carte. Les secrets connus sont masqués avant l'envoi.
#[tauri::command]
pub async fn expliquer_erreur(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    demande: DemandeExplication,
) -> Result<Explication, String> {
    let contexte = plateau.contexte().clone();
    let commande = demande
        .commande
        .as_deref()
        .and_then(|id| plateau.commandes().into_iter().find(|c| c.id == id));
    // Le verrou est tenu pendant qu'un moteur travaille : « un moteur travaille » plutôt que d'attendre.
    let actif = match moteurs.orchestrateur.try_lock() {
        Ok(o) => o.actif().map(|a| {
            match a {
                Actif::ComfyUI => "ComfyUI",
                Actif::Llama => "llama-server",
            }
            .to_owned()
        }),
        Err(_) => Some("un moteur travaille".to_owned()),
    };
    let lire_etats = crate::moteurs::lecteur_etats(&moteurs);
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || {
        let situation = Situation {
            moteurs: lire_etats()
                .iter()
                .map(|m| {
                    format!(
                        "{} : {}{}",
                        m.nom,
                        statut_lisible(m.statut),
                        if m.occupe { " (son port est occupé)" } else { "" }
                    )
                })
                .collect(),
            actif,
            commande,
            secrets: crate::lieux::secrets_connus(&contexte.dossier),
        };
        expliquer::expliquer(&contexte, &mut orchestrateur, &demande, &situation)
    })
    .await
    .map_err(|e| format!("Explication indisponible : {e}"))?
}

/// Les personnages enregistrés.
#[tauri::command]
pub fn lire_personnages(lieux: State<'_, Emplacements>) -> Result<Vec<Personnage>, String> {
    personnages::liste(&lieux.data)
}

/// Enregistre un personnage (ses choix du bloc « personnage » et son âge précis).
#[tauri::command]
pub fn enregistrer_personnage(
    lieux: State<'_, Emplacements>,
    nom: String,
    choix: BTreeMap<String, String>,
    age: Option<u32>,
) -> Result<Personnage, String> {
    personnages::enregistrer(&lieux.dossier, &lieux.data, &nom, &choix, age)
}

/// Supprime un personnage.
#[tauri::command]
pub fn supprimer_personnage(lieux: State<'_, Emplacements>, nom: String) -> Result<(), String> {
    personnages::supprimer(&lieux.data, &nom)
}

/// « 💬 M'aider à préciser » : un tour de conversation (questions, fiche « Ce que j'ai compris », prompt).
#[tauri::command]
pub async fn conversation_scenario(
    plateau: State<'_, Arc<Plateau>>,
    moteurs: State<'_, Moteurs>,
    demande: DemandeConversation,
) -> Result<Tour, String> {
    let contexte = plateau.contexte().clone();
    let mut orchestrateur = ecriture(&moteurs);
    tauri::async_runtime::spawn_blocking(move || conversation::tour(&contexte, &mut orchestrateur, &demande))
        .await
        .map_err(|e| format!("Scénario indisponible : {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suite() -> Arc<Mutex<Suite>> {
        Arc::new(Mutex::new(Suite {
            annulations: 0,
            en_vie: Vec::new(),
            fermee: None,
        }))
    }

    #[test]
    fn une_mise_a_jour_ferme_les_ecritures_sans_en_couper_une() {
        let suite = suite();
        let en_cours = partir(&suite);
        assert!(
            fermer(&suite, "Aria se met à jour").is_err(),
            "une écriture est en cours"
        );
        assert!(permise(&suite).is_ok(), "et rien n'est fermé");
        drop(en_cours);
        fermer(&suite, "Aria se met à jour").unwrap();
        let _neuve = partir(&suite);
        assert_eq!(permise(&suite).unwrap_err(), "Aria se met à jour");
        rouvrir(&suite);
        assert!(permise(&suite).is_ok(), "mise à jour ratée : Aria reprend");
    }

    #[test]
    fn une_ecriture_neuve_ne_relance_pas_celle_qui_vient_d_etre_annulee() {
        let suite = suite();
        let drapeau = Arc::new(AtomicBool::new(false));
        let ancienne = partir(&suite);
        arreter(&suite, &drapeau);
        let neuve = partir(&suite);
        let (s, d) = (Arc::clone(&suite), Arc::clone(&drapeau));
        let fil = std::thread::spawn(move || reprendre(&s, &neuve, &d));
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            drapeau.load(Ordering::Relaxed),
            "l'annulée n'est pas encore revenue"
        );
        drop(ancienne);
        fil.join().unwrap();
        assert!(!drapeau.load(Ordering::Relaxed), "la neuve écrit");
    }

    #[test]
    fn annuler_arrete_aussi_l_ecriture_qui_attend() {
        let suite = suite();
        let drapeau = AtomicBool::new(false);
        let neuve = partir(&suite);
        arreter(&suite, &drapeau);
        reprendre(&suite, &neuve, &drapeau);
        assert!(drapeau.load(Ordering::Relaxed));
    }
}
