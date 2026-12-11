//! L'icône de notification de Studio. L'icône, son infobulle et son menu sont ceux du socle
//! (`aria_coeur::fenetre::icone`) ; Studio lui dit ce qu'Aria fait, et ce que valent ses deux lignes « Agir sans
//! ouvrir ».
//!
//! Un fil relève toutes les quelques secondes ce qui se passe (la file du Plateau, les téléchargements, les moteurs,
//! la VRAM) et le résume en trois phrases courtes : ce qui est actif, ce que l'appli fait, ce qui est à regarder
//! (`studio_coeur::presence`). La pastille bleue des mises à jour est celle du socle.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use aria_coeur::fenetre::icone::{self, EntreeMenu, changer};
use studio_coeur::moteurs::EtatMoteur;
use studio_coeur::plateau::Plateau;
use studio_coeur::presence::{self, EtatIcone, Lecture};
use studio_coeur::telechargement::Telechargeur;
use tauri::{AppHandle, Manager};

use crate::moteurs::Moteurs;

/// La ligne « Annuler la génération en cours » du menu (identifiant reçu par [`sur_menu`]).
const ANNULER: &str = "annuler-generation";

/// La ligne « Libérer la carte graphique » du menu.
const LIBERER: &str = "liberer-carte";

/// Les lignes de Studio dans le menu de l'icône : deux gestes sans ouvrir la fenêtre, puis les pages qu'on rouvre le
/// plus souvent (leurs identifiants sont ceux des pages de l'interface).
pub const MENU_ICONE: &[EntreeMenu] = &[
    EntreeMenu::agir(ANNULER, "Annuler la génération en cours"),
    EntreeMenu::agir(LIBERER, "Libérer la carte graphique"),
    EntreeMenu::aller_a("plateau", "Plateau"),
    EntreeMenu::aller_a("montage", "Montage"),
    EntreeMenu::aller_a("modeles", "Modèles"),
    EntreeMenu::aller_a("reglages", "Réglages"),
];

/// Le temps entre deux relevés de la file du Plateau, des téléchargements et des installations.
const PAS_DU_RELEVE: Duration = Duration::from_secs(3);

/// Les moteurs (processus lancés, ports) et la VRAM se relisent plus rarement quand personne ne regarde le menu :
/// un relevé tous les `TOURS_MOTEURS` tours.
const TOURS_MOTEURS: u32 = 5;

/// Le dernier échec d'un geste du menu (libérer la carte, annuler) : orange jusqu'à la prochaine réussite.
#[derive(Default)]
pub struct Echec(Mutex<Option<String>>);

impl Echec {
    fn lire(&self) -> Option<String> {
        self.0.lock().ok().and_then(|echec| echec.clone())
    }

    fn regler(&self, echec: Option<String>) {
        if let Ok(mut place) = self.0.lock() {
            *place = echec;
        }
    }
}

/// Ce que le relevé garde d'un tour à l'autre : les moteurs et la VRAM se relisent moins souvent que la file.
#[derive(Default)]
struct Releve {
    moteurs: Vec<EtatMoteur>,
    vram: Option<studio_coeur::carte::Vram>,
}

/// Relève ce qu'Aria fait et met l'icône à jour. `moteurs_aussi` : relire aussi les moteurs et la VRAM (un programme
/// à lancer et des ports à sonder, à ne pas faire à chaque tour).
fn relire(app: &AppHandle, releve: &mut Releve, moteurs_aussi: bool) {
    if moteurs_aussi {
        if let Some(moteurs) = app.try_state::<Moteurs>() {
            releve.moteurs = crate::moteurs::lecteur_etats(&moteurs)();
        }
        releve.vram = studio_coeur::carte::vram_directe();
    }
    let commandes = app
        .try_state::<Arc<Plateau>>()
        .map(|plateau| plateau.commandes())
        .unwrap_or_default();
    let telechargements: Vec<String> = app
        .try_state::<Arc<Telechargeur>>()
        .map(|file| file.taches().into_iter().map(|tache| tache.etat).collect())
        .unwrap_or_default();
    let installation = app
        .try_state::<Moteurs>()
        .and_then(|moteurs| moteurs.installation_en_cours());
    let lecture = Lecture::depuis(
        &releve.moteurs,
        releve.vram,
        &commandes,
        &telechargements,
        installation.as_deref(),
    );
    let echec = app.try_state::<Echec>().and_then(|echec| echec.lire());
    let mut etat = EtatIcone::default();
    etat.lire(&lecture, echec.as_deref());
    // La ligne d'annulation du menu n'agit que tant qu'une commande du Plateau peut l'être.
    icone::activer_entree(app, ANNULER, presence::commande_a_annuler(&commandes).is_some());
    // La pastille des mises à jour (`information`) est celle du socle : elle n'est pas touchée.
    changer(app, |icone| {
        icone.actif = etat.actif;
        icone.en_cours = etat.en_cours;
        icone.attention = etat.attention;
    });
}

/// Un relevé complet, hors du fil appelant (un geste du menu qui vient de se terminer).
fn relire_sans_attendre(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || relire(&app, &mut Releve::default(), true));
}

/// Le fil du relevé : il tourne tant que l'appli tourne.
pub fn surveiller(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut releve = Releve::default();
        let mut tour: u32 = 0;
        loop {
            relire(&app, &mut releve, tour.is_multiple_of(TOURS_MOTEURS));
            tour = tour.wrapping_add(1);
            std::thread::sleep(PAS_DU_RELEVE);
        }
    });
}

/// Ce que fait une ligne « Agir sans ouvrir » du menu (`Appli::sur_menu`).
pub fn sur_menu(app: &AppHandle, id: &str) {
    match id {
        ANNULER => annuler_la_generation(app),
        LIBERER => liberer_la_carte(app),
        _ => {}
    }
}

/// Annule la commande du Plateau qui tourne (la même annulation que le ✕ de la file).
fn annuler_la_generation(app: &AppHandle) {
    let Some(plateau) = app.try_state::<Arc<Plateau>>() else {
        return;
    };
    let Some(id) = presence::commande_a_annuler(&plateau.commandes()) else {
        return;
    };
    let echec = plateau.annuler(&id).err();
    if let Some(place) = app.try_state::<Echec>() {
        place.regler(echec);
    }
    relire_sans_attendre(app);
}

/// Rend la carte graphique (la même action que « Libérer la carte » de la page Moteurs). Elle attend la fin d'un
/// rendu en cours : hors du fil de l'interface.
fn liberer_la_carte(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let echec = app
            .try_state::<Moteurs>()
            .and_then(|moteurs| moteurs.liberer().err())
            .map(|e| format!("libération de la carte impossible : {e}"));
        if let Some(place) = app.try_state::<Echec>() {
            place.regler(echec);
        }
        relire(&app, &mut Releve::default(), true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_lignes_du_menu_sont_valides_pour_le_socle() {
        assert_eq!(icone::verifier_entrees(MENU_ICONE), Ok(()));
    }

    #[test]
    fn un_echec_se_garde_puis_s_efface() {
        let echec = Echec::default();
        assert_eq!(echec.lire(), None);
        echec.regler(Some("libération impossible".to_owned()));
        assert_eq!(echec.lire().as_deref(), Some("libération impossible"));
        echec.regler(None);
        assert_eq!(echec.lire(), None);
    }
}
