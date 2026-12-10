//! La fenêtre principale se voit-elle ? L'interface en a besoin pour mettre son fond animé en pause fenêtre réduite
//! ou rangée dans l'icône (contrat, « Sobriété » et « Fond animé ») : WebView2 laisse `document.hidden` à faux quand
//! la fenêtre est réduite, la page ne peut donc pas le savoir seule.
//!
//! Ce module envoie l'événement `visibilite` (vrai : ni cachée ni réduite) quand l'état change, et répond à la
//! commande `fenetre_affichee` pour l'état de départ (lancement à l'ouverture de session, fenêtre cachée). Il ne met
//! rien en pause lui-même : c'est l'interface qui arrête de dessiner (`interface\src\lib\visibilite.ts`).

use std::sync::atomic::{AtomicU8, Ordering};

use tauri::{AppHandle, Emitter, Manager};

use crate::FENETRE;

/// L'événement envoyé à la fenêtre principale, cité par `interface\src\lib\api.ts`.
pub const EVENEMENT: &str = "visibilite";

/// Ce que Windows dit de la fenêtre ; `None` quand il n'a pas répondu.
#[derive(Debug, Clone, Copy)]
struct Releve {
    visible: Option<bool>,
    reduite: Option<bool>,
}

/// Affichée : ni cachée ni réduite. Un relevé qui échoue compte comme affichée : mieux vaut un fond qui tourne pour
/// rien qu'un fond figé devant l'utilisateur.
fn affichee(releve: Releve) -> bool {
    releve.visible.unwrap_or(true) && !releve.reduite.unwrap_or(false)
}

const INCONNU: u8 = 0;
const AFFICHEE: u8 = 1;
const CACHEE: u8 = 2;

/// Le dernier état envoyé à l'interface : `WindowEvent::Resized` arrive en rafale pendant qu'on étire la fenêtre, et
/// seul un changement mérite un événement.
#[derive(Debug)]
pub struct Dernier(AtomicU8);

impl Default for Dernier {
    fn default() -> Self {
        Self(AtomicU8::new(INCONNU))
    }
}

impl Dernier {
    /// Retient l'état ; vrai s'il diffère du précédent (ou s'il n'y en avait pas).
    fn changer(&self, affichee: bool) -> bool {
        let nouveau = if affichee { AFFICHEE } else { CACHEE };
        self.0.swap(nouveau, Ordering::Relaxed) != nouveau
    }
}

/// Relève l'état de la fenêtre principale ; affichée si elle n'existe pas encore.
fn relever(app: &AppHandle) -> bool {
    app.get_webview_window(FENETRE).is_none_or(|fenetre| {
        affichee(Releve {
            visible: fenetre.is_visible().ok(),
            reduite: fenetre.is_minimized().ok(),
        })
    })
}

/// À appeler quand la fenêtre principale a pu changer d'état (redimensionnée, réduite, rangée, ramenée) : l'état est
/// relevé et envoyé à l'interface s'il a changé.
pub fn signaler(app: &AppHandle) {
    let affichee = relever(app);
    let change = app
        .try_state::<Dernier>()
        .is_none_or(|dernier| dernier.changer(affichee));
    if change {
        // Une interface pas encore montée ne reçoit rien : elle demandera `fenetre_affichee` en démarrant.
        let _ = app.emit_to(FENETRE, EVENEMENT, affichee);
    }
}

/// L'état de départ, demandé par l'interface à son montage : vrai si la fenêtre principale n'est ni cachée ni réduite.
#[tauri::command]
pub fn fenetre_affichee(app: AppHandle) -> bool {
    let affichee = relever(&app);
    if let Some(dernier) = app.try_state::<Dernier>() {
        dernier.changer(affichee);
    }
    affichee
}

#[cfg(test)]
mod tests {
    use super::*;

    fn releve(visible: Option<bool>, reduite: Option<bool>) -> Releve {
        Releve { visible, reduite }
    }

    #[test]
    fn une_fenetre_visible_et_pas_reduite_est_affichee() {
        assert!(affichee(releve(Some(true), Some(false))));
    }

    #[test]
    fn une_fenetre_reduite_n_est_pas_affichee() {
        assert!(!affichee(releve(Some(true), Some(true))));
    }

    #[test]
    fn une_fenetre_rangee_dans_l_icone_n_est_pas_affichee() {
        assert!(!affichee(releve(Some(false), Some(false))));
    }

    #[test]
    fn un_releve_qui_echoue_laisse_le_fond_tourner() {
        assert!(affichee(releve(None, None)));
        assert!(!affichee(releve(None, Some(true))));
        assert!(!affichee(releve(Some(false), None)));
    }

    #[test]
    fn le_premier_etat_est_toujours_envoye() {
        assert!(Dernier::default().changer(true));
        assert!(Dernier::default().changer(false));
    }

    #[test]
    fn un_etat_repete_n_est_envoye_qu_une_fois() {
        let dernier = Dernier::default();
        assert!(dernier.changer(true));
        assert!(!dernier.changer(true));
        assert!(!dernier.changer(true));
    }

    #[test]
    fn reduire_puis_ramener_envoie_les_deux_changements() {
        let dernier = Dernier::default();
        assert!(dernier.changer(true));
        assert!(dernier.changer(false));
        assert!(!dernier.changer(false));
        assert!(dernier.changer(true));
    }
}
