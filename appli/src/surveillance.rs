//! Ce que Studio dit de ses pannes tant qu'il monte sa propre fenêtre : une panique et une fenêtre restée vide vont au
//! journal et sont dites par une boîte de Windows, les erreurs de l'interface vont au journal. C'est le travail du socle
//! (`aria_coeur::fenetre`), qui ne l'expose qu'à sa propre fenêtre : ce module en reprend les lignes du journal, et
//! disparaîtra quand Studio passera sur elle.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use aria_coeur::fenetre::Etat as EtatDeFin;
use aria_coeur::{Dossier, journal, plantage};
use tauri::{AppHandle, Manager, State};

use crate::{FENETRE, erreur_fatale};

/// Ce que l'interface a pour s'annoncer après l'ouverture de la fenêtre.
const DELAI_INTERFACE: Duration = Duration::from_secs(30);

/// Le plus d'erreurs de l'interface notées par lancement : une boucle d'erreurs ne remplit pas le journal.
const ERREURS_INTERFACE_MAX: u32 = 5;

/// Chaque panique est notée au journal ; dans l'exe (`panic = "abort"`), une boîte de Windows la dit avant l'arrêt,
/// au lieu d'une fermeture sans un mot.
pub fn noter_les_plantages(dossier: Dossier) {
    plantage::noter(dossier, |ligne| {
        if cfg!(panic = "abort") {
            erreur_fatale::plantage(ligne);
        }
    });
}

/// L'interface s'annonce par [`interface_montee`] : sinon, au bout de [`DELAI_INTERFACE`], la fenêtre est vide, c'est
/// noté et dit. L'appli continue de tourner.
pub fn surveiller(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DELAI_INTERFACE);
        let Some(etat) = app.try_state::<EtatDeFin>() else {
            return;
        };
        if let Some(message) = fenetre_vide(&etat.dossier, &etat.interface_montee) {
            erreur_fatale::afficher(&message);
        }
    });
}

/// La fenêtre est-elle restée vide ? Si oui, c'est noté, et le texte à dire est rendu.
fn fenetre_vide(dossier: &Dossier, montee: &AtomicBool) -> Option<String> {
    if montee.load(Ordering::SeqCst) {
        return None;
    }
    let ligne = format!(
        "l'interface ne s'est pas chargée en {} s : la fenêtre est restée vide",
        DELAI_INTERFACE.as_secs()
    );
    journal::consigner(dossier, plantage::GENRE, &ligne);
    Some(format!(
        "Sa fenêtre est restée vide : {ligne}. Le journal le note (journal.json, dans {}). Ferme l'appli et \
         relance-la ; si ça recommence, signale-le avec ce fichier.",
        dossier.racine().display()
    ))
}

/// L'interface de la fenêtre principale est montée.
#[tauri::command]
pub fn interface_montee(webview: tauri::Webview, etat: State<'_, EtatDeFin>) {
    if webview.label() == FENETRE {
        noter_montee(&etat.dossier, &etat.interface_montee);
    }
}

fn noter_montee(dossier: &Dossier, montee: &AtomicBool) {
    if !montee.swap(true, Ordering::SeqCst) {
        journal::consigner(dossier, "lancement", "interface montée");
    }
}

/// Une erreur JavaScript de l'interface, notée en une ligne courte ; au-delà de [`ERREURS_INTERFACE_MAX`] par
/// lancement, les suivantes sont ignorées.
#[tauri::command]
pub fn erreur_interface(etat: State<'_, EtatDeFin>, message: String) {
    noter_erreur(&etat.dossier, &etat.erreurs_interface, &message);
}

fn noter_erreur(dossier: &Dossier, notees: &AtomicU32, message: &str) {
    if notees.fetch_add(1, Ordering::SeqCst) < ERREURS_INTERFACE_MAX {
        journal::consigner(dossier, "interface", &ligne_erreur(message));
    }
}

/// Le message d'une erreur de l'interface, sur une ligne, borné comme celui d'un plantage.
fn ligne_erreur(message: &str) -> String {
    let ligne = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut courte: String = ligne.chars().take(plantage::MESSAGE_MAX).collect();
    if courte.len() < ligne.len() {
        courte.push('…');
    }
    format!("erreur : {courte}")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// Un dossier de test, à part, effacé à la fin.
    struct DossierDeTest(PathBuf);

    impl DossierDeTest {
        fn nouveau(nom: &str) -> Self {
            let chemin =
                std::env::temp_dir().join(format!("aria-studio-surveillance-{}-{nom}", std::process::id()));
            let _ = fs::remove_dir_all(&chemin);
            fs::create_dir_all(&chemin).expect("dossier de test");
            Self(chemin)
        }

        fn journal(&self) -> String {
            fs::read_to_string(Dossier::a(&self.0).journal()).unwrap_or_default()
        }
    }

    impl Drop for DossierDeTest {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn l_interface_montee_se_note_une_seule_fois_et_evite_l_alerte() {
        let essai = DossierDeTest::nouveau("montee");
        let dossier = Dossier::a(&essai.0);
        let montee = AtomicBool::new(false);
        noter_montee(&dossier, &montee);
        noter_montee(&dossier, &montee);
        assert_eq!(essai.journal().matches("interface montée").count(), 1);
        assert_eq!(fenetre_vide(&dossier, &montee), None);
    }

    #[test]
    fn une_fenetre_restee_vide_se_note_et_se_dit() {
        let essai = DossierDeTest::nouveau("vide");
        let dossier = Dossier::a(&essai.0);
        let message = fenetre_vide(&dossier, &AtomicBool::new(false)).expect("fenêtre vide");
        assert!(message.contains("journal.json"), "{message}");
        let journal = essai.journal();
        assert!(journal.contains("plantage"), "{journal}");
        assert!(journal.contains("la fenêtre est restée vide"), "{journal}");
    }

    #[test]
    fn les_erreurs_de_l_interface_sont_bornees_en_nombre_et_en_longueur() {
        let essai = DossierDeTest::nouveau("erreurs");
        let dossier = Dossier::a(&essai.0);
        let notees = AtomicU32::new(0);
        for _ in 0..8 {
            noter_erreur(&dossier, &notees, "boum\n  sur deux lignes");
        }
        assert_eq!(
            essai.journal().matches("erreur : boum sur deux lignes").count(),
            5
        );
        let longue = ligne_erreur(&"é".repeat(plantage::MESSAGE_MAX + 20));
        assert_eq!(
            longue.chars().count(),
            "erreur : ".chars().count() + plantage::MESSAGE_MAX + 1
        );
        assert!(longue.ends_with('…'));
    }
}
