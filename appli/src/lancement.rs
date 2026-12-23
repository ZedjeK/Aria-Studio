//! Ce que Studio démarre et arrête autour de la fenêtre du socle. Le socle (`aria_coeur::fenetre::lancer`) prépare le
//! dossier de données, tient l'instance unique, propose l'installation, ouvre la fenêtre et l'icône ; Studio y ajoute
//! un greffon Tauri (`greffon`) qui, avant la fenêtre, lance ses moteurs, la file du Plateau, les téléchargements et
//! le canal du serveur MCP, puis, à la sortie, les arrête. Avant de lancer la version qui la remplace, l'appli arrête
//! déjà ses moteurs (`avant_de_quitter`).

use std::sync::Arc;
use std::time::Duration;

use studio_coeur::emplacements::Emplacements;
use studio_coeur::plateau::Plateau;
use studio_coeur::{Dossier, identite, journal};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, RunEvent, Wry};

use crate::{decouvrir, gardes, icone, mcp, moteurs, notifications, plateau, telechargements};

/// Le canal MCP de ce lancement, gardé pour le fermer à la sortie (rien si le canal n'a pas pu s'ouvrir).
struct SessionMcp(Option<studio_coeur::mcp::Session>);

/// Les clés Civitai et Hugging Face de la v2 (Gestionnaire d'identification Windows) recopiées dans `secrets\`, au
/// journal ce qui a été repris ou a échoué. L'entrée du Gestionnaire reste en place pour une v2 restaurée.
#[cfg(windows)]
fn reprendre_les_cles(dossier: &Dossier) {
    use studio_coeur::cles::{self, GestionnaireIdentification, Reprise};
    use studio_coeur::secrets::{Coffre, Dpapi};

    let coffre = Coffre::du_dossier(dossier, &Dpapi);
    for (source, reprise) in cles::reprendre_de_la_v2(&coffre, &GestionnaireIdentification) {
        match reprise {
            Reprise::Reprise => journal::noter(
                dossier,
                "Clé reprise du coffre Windows",
                source.nom(),
                journal::Resultat::Ok,
                Some("l'entrée du coffre Windows reste en place pour la version 2"),
            ),
            Reprise::Echec(message) => journal::noter(
                dossier,
                "Clé non reprise du coffre Windows",
                source.nom(),
                journal::Resultat::Erreur,
                Some(&message),
            ),
            Reprise::DejaLa | Reprise::Absente => {}
        }
    }
}

/// Hors de Windows, il n'y a ni Gestionnaire d'identification ni DPAPI : rien à reprendre.
#[cfg(not(windows))]
fn reprendre_les_cles(_dossier: &Dossier) {}

/// Le greffon de Studio : son démarrage avant la fenêtre, son arrêt à la sortie.
pub fn greffon() -> TauriPlugin<Wry> {
    Builder::new("studio")
        .setup(|app, _| demarrer(app).map_err(Into::into))
        .on_event(|app, evenement| {
            if let RunEvent::Exit = evenement {
                arreter(app);
            }
        })
        .build()
}

/// Le démarrage de l'instance : reprise des clés de la v2, moteurs, Plateau, téléchargements, canal MCP et icône.
/// Le socle ne pose ce greffon qu'à un lancement qui ouvre l'appli : ni pendant la proposition d'installation, ni pour
/// `--quitter`.
fn demarrer(app: &AppHandle) -> Result<(), String> {
    let profil = Dossier::du_profil().map_err(|e| e.to_string())?;
    // Les dossiers de Studio sont ceux du profil (ou ceux que l'utilisateur a choisis).
    let emplacements = Emplacements::decider(&profil);
    let dossier = emplacements.dossier.clone();
    // Après une mise à jour lancée par la v2 : la version attendue tourne-t-elle ?
    studio_coeur::pont_v2::bilan_au_demarrage(&dossier, identite::VERSION);
    reprendre_les_cles(&dossier);
    // La reprise sur place de la v2 est faite (journal et réglages convertis au lancement) : le rangement des restes de
    // la v2 peut se proposer.
    studio_coeur::ancienne_v2::noter_la_reprise(&dossier);
    // Les modèles rangés dans le dossier commun sont déclarés à la famille (décision 0009), sans retarder la fenêtre :
    // un verrou pris par une autre appli ne coûte qu'une ligne au journal, le lancement suivant reprend.
    {
        let (dossier, modeles) = (dossier.clone(), emplacements.modeles.clone());
        std::thread::spawn(move || studio_coeur::usage_commun::declarer_au_lancement(&dossier, &modeles));
    }
    // La désinstallation relit ce dossier : un dossier choisi à l'instant ne doit pas partir avec les données.
    gardes::retenir_les_modeles(&emplacements.modeles);
    let moteurs = moteurs::Moteurs::new(&emplacements)?;
    moteurs::reprendre(&moteurs);
    let poignee = notifications::Poignee::default();
    let plateau = plateau::demarrer(&emplacements, &moteurs, Arc::clone(&poignee));
    let telechargeur = telechargements::demarrer(&emplacements);
    // Le canal local du serveur MCP pour Claude (127.0.0.1, jeton neuf à chaque lancement).
    let session_mcp = mcp::ouvrir(&dossier, &plateau, &moteurs);

    app.manage(emplacements);
    app.manage(moteurs);
    app.manage(plateau);
    app.manage(telechargeur);
    app.manage(Arc::new(studio_coeur::retrouver::Suivi::default()));
    app.manage(Arc::new(decouvrir::Sources(telechargements::Https::new())));
    app.manage(SessionMcp(session_mcp));
    app.manage(icone::Echec::default());
    // La file du Plateau peut prévenir dès que l'appli existe ; la poignée ne se pose qu'une fois.
    let _ = poignee.set(app.clone());
    icone::surveiller(app);
    Ok(())
}

/// Le temps laissé à un moteur pour lâcher la carte avant une relance : le socle en donne quatre à ce rappel.
const DELAI_MOTEURS: Duration = Duration::from_secs(3);

/// Ce qui travaille est annulé : la file du Plateau, l'écriture du LLM, la mise en place d'un moteur.
fn annuler_les_travaux(app: &AppHandle) {
    if let Some(plateau) = app.try_state::<Arc<Plateau>>() {
        plateau.annuler_tout();
    }
    if let Some(moteurs) = app.try_state::<moteurs::Moteurs>() {
        moteurs::annuler_les_travaux(&moteurs);
    }
}

/// Avant que l'appli s'arrête, ou lance la version qui la remplace (`Appli::avant_de_quitter`) : les moteurs d'Aria
/// s'arrêtent tant qu'elle est encore la seule ouverte.
pub fn avant_de_quitter(app: &AppHandle) {
    annuler_les_travaux(app);
    if let Some(moteurs) = app.try_state::<moteurs::Moteurs>()
        && !moteurs::arreter_sans_attendre(&moteurs, DELAI_MOTEURS)
        && let Some(etat) = app.try_state::<aria_coeur::fenetre::Etat>()
    {
        journal::noter(
            &etat.dossier,
            "Moteurs pas encore arrêtés",
            "",
            journal::Resultat::Partiel,
            Some("un moteur travaille toujours"),
        );
    }
}

/// À la sortie : les moteurs lancés par Aria s'arrêtent avec elle, et le canal MCP se ferme. Le socle écrit ensuite
/// sa ligne de fin et, si l'appli est désinstallée, confie `programme\` à la copie de fin.
fn arreter(app: &AppHandle) {
    // Sans cela, quitter pendant un rendu attendait la fin du rendu pour s'arrêter.
    annuler_les_travaux(app);
    if let Some(moteurs) = app.try_state::<moteurs::Moteurs>() {
        moteurs::arreter(&moteurs);
    }
    let Some(etat) = app.try_state::<aria_coeur::fenetre::Etat>() else {
        return;
    };
    if let Some(SessionMcp(Some(session))) = app.try_state::<SessionMcp>().as_deref() {
        studio_coeur::mcp::fermer_canal(&etat.dossier, session);
    }
    journal::noter(&etat.dossier, "Aria fermée", "", journal::Resultat::Ok, None);
}
