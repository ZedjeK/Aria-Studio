//! Les commandes que l'interface peut appeler. Chacune doit aussi figurer dans build.rs et dans
//! capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use serde::Serialize;
use studio_coeur::journal::Operation;
use studio_coeur::{Reglages, identite, journal};
use tauri::{AppHandle, State};

use crate::disque::{self, Espace};
use crate::{Etat, icone};

/// Ce que l'interface affiche de l'appli.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identite {
    nom: &'static str,
    version: &'static str,
    promesse: &'static str,
    en_fond: bool,
    installable: bool,
    dossier: String,
}

#[tauri::command]
pub fn identite(etat: State<'_, Etat>) -> Identite {
    Identite {
        nom: identite::NOM,
        version: identite::VERSION,
        promesse: identite::PROMESSE,
        en_fond: identite::EN_FOND,
        installable: identite::INSTALLABLE,
        dossier: etat.dossier.racine().display().to_string(),
    }
}

#[tauri::command]
pub fn lire_reglages(etat: State<'_, Etat>) -> Reglages {
    Reglages::charger(&etat.dossier)
}

/// Enregistre les réglages et renvoie ceux qui ont vraiment été écrits (bornes ramenées).
#[tauri::command]
pub fn enregistrer_reglages(etat: State<'_, Etat>, reglages: Reglages) -> Result<Reglages, String> {
    let reglages = reglages.assaini();
    // L'enregistrement note lui-même au journal les sections qui ont changé.
    reglages
        .enregistrer(&etat.dossier)
        .map_err(|e| format!("réglages non enregistrés : {e}"))?;
    Ok(reglages)
}

/// Exemple d'action à remplacer : la place sur le disque du dossier de données. Lecture seule. Pendant l'action,
/// l'icône de notification porte la pastille cyan (l'appli agit).
#[tauri::command]
pub fn mesurer_disque(app: AppHandle, etat: State<'_, Etat>) -> Result<Espace, String> {
    icone::changer(&app, |icone| icone.en_cours = Some("mesure du disque".to_owned()));
    let mesure = disque::espace(etat.dossier.racine());
    icone::changer(&app, |icone| icone.en_cours = None);
    let espace = mesure.map_err(|e| format!("mesure impossible : {e}"))?;
    journal::noter(
        &etat.dossier,
        "Mesure du disque",
        &format!("{} octets libres sur {}", espace.libre, espace.total),
        journal::Resultat::Ok,
        None,
    );
    Ok(espace)
}

/// Les dernières opérations du journal, la plus récente d'abord (le journal du socle les garde dans l'autre sens).
#[tauri::command]
pub fn lire_journal(etat: State<'_, Etat>) -> Vec<Operation> {
    let mut operations = journal::lire(&etat.dossier);
    operations.reverse();
    operations
}

/// Le diagnostic à coller dans un signalement de bug : version, build, Windows, WebView2, réglages communs et dernières
/// lignes du journal. Rien n'est envoyé : l'interface le met dans le presse-papiers, l'utilisateur le relit et le colle
/// lui-même. Aucun secret, et rien du contenu des réglages de Studio (`studio_coeur::diagnostic`).
#[tauri::command]
pub fn diagnostic(etat: State<'_, Etat>) -> String {
    let build = std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.parent()
                .map(|d| d.join(studio_coeur::installation::INFOS_BUILD))
        })
        .and_then(|chemin| std::fs::read_to_string(chemin).ok());
    let contexte = studio_coeur::diagnostic::Contexte {
        build,
        windows: studio_coeur::diagnostic::version_windows(),
        webview2: tauri::webview_version().ok(),
        profil: std::env::var("USERPROFILE").ok(),
    };
    studio_coeur::diagnostic::texte(&etat.dossier, &contexte)
}

/// Quitte l'appli, icône de notification comprise.
#[tauri::command]
pub fn quitter(app: AppHandle) {
    app.exit(0);
}
