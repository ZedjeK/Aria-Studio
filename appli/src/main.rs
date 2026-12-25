//! Aria Studio : l'exe Windows. Le socle (crate aria-coeur, fonction `fenetre`) prépare le dossier de données,
//! propose l'installation, ouvre la fenêtre Tauri, tient l'icône de notification, les mises à jour et la
//! désinstallation, et tout le contrat ; Studio lui donne son identité, ses lignes du menu de l'icône et ses propres
//! commandes, listées dans build.rs.

// Pas de console derrière la fenêtre, sauf en débogage.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assistant;
mod decouvrir;
mod disque;
mod gardes;
mod icone;
mod lancement;
mod lieux;
mod mcp;
mod moteurs;
mod notifications;
mod plateau;
mod pont_v2;
mod reglages_fins;
mod scenario;
mod securite;
mod telechargements;
mod vision;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use aria_coeur::demarrage::{est_silencieux, quitter_demande};
use aria_coeur::fenetre::erreur_fatale;
use aria_coeur::fenetre::{self, Appli};
use aria_coeur::installation::{self, Place};
use studio_coeur::plateau::Plateau;
use studio_coeur::{Dossier, identite, journal};
use tauri::{AppHandle, Manager};

/// Ce que les commandes partagent : le dossier de données, et ce que le socle y ajoute. C'est l'état du socle.
pub use aria_coeur::fenetre::{Etat, FENETRE};

fn main() {
    // Deux lancements qui n'ouvrent aucune fenêtre : la mise à jour demandée par la v2, et le relais MCP de Claude.
    if let Some(code) = lancement_sans_fenetre() {
        std::process::exit(code);
    }
    convertir_les_anciens_formats();
    fenetre::lancer(identite::SOCLE, appli());
}

/// Lancé par la mise à jour intégrée de la v2 (`--mise-a-jour <pid> <ancien lanceur>`) : installer, relancer et
/// s'arrêter, sans fenêtre ni instance unique. Lancé par Claude (`--mcp`) : le relais MCP seul, sans fenêtre, sans
/// journal de lancement ni instance unique. Rend le code de sortie de ces lancements, rien pour un lancement normal.
fn lancement_sans_fenetre() -> Option<i32> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mise_a_jour = studio_coeur::pont_v2::lire_demande(&arguments);
    let mcp = arguments.iter().any(|a| a == mcp::ARGUMENT);
    if mise_a_jour.is_none() && !mcp {
        return None;
    }
    // Ces lancements ne passent pas par `fenetre::lancer`, qui déclare l'identité : ils la déclarent eux-mêmes.
    let profil =
        match identite::declarer_au_socle().and_then(|()| Dossier::du_profil().map_err(|e| e.to_string())) {
            Ok(profil) => profil,
            Err(message) => {
                erreur_fatale::afficher(&message);
                return Some(1);
            }
        };
    if let Some(demande) = mise_a_jour {
        return Some(pont_v2::executer(demande, &profil));
    }
    if let Err(e) = profil.preparer() {
        erreur_fatale::afficher(&e.to_string());
        return Some(1);
    }
    journal::convertir_l_ancien_format(&profil);
    studio_coeur::reglages::convertir_l_ancien_format(&profil);
    mcp::relayer(&profil);
    Some(0)
}

/// Le journal et `reglages.json` de la v2 se convertissent avant tout ce que le socle écrit : il remplacerait le
/// journal de la v2 par le sien à sa première ligne, et perdrait les sections de Studio de `reglages.json` à sa
/// première écriture. Tant que l'installation n'est pas acceptée, seul le journal est converti (le socle y note
/// l'installation dès l'accord, et la v2 le relit) : `reglages.json` reste celui de la v2, qui n'y verrait plus ses
/// sections. Le socle déclare l'identité dans `fenetre::lancer`, une seule fois : ici, le dossier de données se calcule
/// sans la lui demander (`identite::DOSSIER_DONNEES`, le même nom que celui qu'elle en tire).
fn convertir_les_anciens_formats() {
    let Some(dossier) = dossier_du_profil() else {
        return;
    };
    // Rien n'existe encore : premier lancement, rien à convertir.
    if !dossier.racine().is_dir() {
        return;
    }
    convertir(&dossier, attend_l_installation());
}

/// La conversion elle-même.
fn convertir(dossier: &Dossier, avant_installation: bool) {
    journal::convertir_l_ancien_format(dossier);
    if !avant_installation {
        studio_coeur::reglages::convertir_l_ancien_format(dossier);
    }
}

/// Ce lancement s'arrêtera-t-il sans ouvrir l'appli : installation proposée, ou zip à décompresser d'abord ? Tant que
/// l'utilisateur n'a pas accepté, Studio ne convertit pas ses réglages.
fn attend_l_installation() -> bool {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match (dossier_du_profil(), std::env::current_exe()) {
        (Some(dossier), Ok(exe)) => attend_ici(&exe, &dossier, &std::env::temp_dir(), &arguments),
        _ => false,
    }
}

/// Les conditions du socle (`installation::lancement`), relues sans son identité : ici, elle n'est pas encore
/// déclarée, et le socle ne saurait pas reconnaître l'exe dans `fichiers.txt`. Attend : un exe hors de `programme\`
/// livré avec `fichiers.txt` (zip décompressé, même à moitié), ou lancé depuis le dossier temporaire (aperçu du zip).
/// Un exe seul ailleurs (compilé à la main, essai en profil jetable) s'ouvre sur place.
fn attend_ici(exe: &Path, dossier: &Dossier, temporaire: &Path, arguments: &[String]) -> bool {
    let Some(dossier_exe) = exe.parent() else {
        return false;
    };
    if installation::place_de(exe, &dossier.programme()) == Place::Installee {
        return false;
    }
    // Au démarrage de Windows, le socle ouvre l'appli sans rien proposer.
    if identite::SOCLE.en_fond && est_silencieux(arguments) && !quitter_demande(arguments) {
        return false;
    }
    dossier_exe.join(installation::LISTE).is_file() || dossier_exe.starts_with(temporaire)
}

/// `<profil>\.Aria-Studio`, sans passer par l'identité retenue par le socle.
fn dossier_du_profil() -> Option<Dossier> {
    let profil = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|p| !p.is_empty())?;
    Some(Dossier::a(PathBuf::from(profil).join(identite::DOSSIER_DONNEES)))
}

/// Aria peut-elle se mettre à jour maintenant ? Un rendu, une écriture du LLM ou l'installation d'un moteur
/// seraient perdus. Un téléchargement de modèle garde ce qu'il a reçu (`.part`) et reprend quand on le relance.
fn occupee(app: &AppHandle) -> Option<String> {
    if let Some(travail) = app
        .try_state::<Arc<Plateau>>()
        .and_then(|plateau| plateau.occupation())
    {
        return Some(travail);
    }
    let moteurs = app.try_state::<moteurs::Moteurs>()?;
    if let Some(nom) = moteurs.installation_en_cours() {
        return Some(format!("installation de {nom} en cours"));
    }
    moteurs
        .au_travail()
        .then(|| "le LLM ou un moteur travaille".to_owned())
}

/// Ce que Studio apporte au socle.
fn appli() -> Appli {
    Appli::new(
        tauri::generate_context!(),
        tauri::generate_handler![
            moteurs::lire_moteurs,
            moteurs::lire_vram,
            moteurs::installer_moteur,
            moteurs::annuler_installation_moteur,
            moteurs::revenir_moteur,
            moteurs::liberer_carte,
            moteurs::choisir_comfyui,
            plateau::options_plateau,
            plateau::commander_image,
            telechargements::etat_modeles,
            telechargements::lire_telechargements,
            telechargements::telecharger_workflow,
            telechargements::installer_llm,
            telechargements::annuler_telechargement,
            telechargements::collection_modeles,
            telechargements::valider_steps_modele,
            telechargements::regler_lora,
            telechargements::oublier_reglage_lora,
            telechargements::jeter_modele,
            telechargements::corbeille_modeles,
            telechargements::restaurer_modele,
            telechargements::vider_corbeille_modeles,
            telechargements::usages_modeles,
            telechargements::definir_favori,
            telechargements::definir_llm_workflow,
            decouvrir::familles_decouvrir,
            decouvrir::chercher_modeles,
            decouvrir::fichiers_depot,
            decouvrir::preparer_lien,
            decouvrir::telecharger_lien,
            decouvrir::vignette_modele,
            decouvrir::retrouver_sources,
            decouvrir::etat_sources,
            decouvrir::relire_lora,
            scenario::sujets_scenario,
            scenario::structure_scenario,
            scenario::assembler_prompt,
            scenario::ecrire_prompt_scenario,
            scenario::traduire_precisions,
            scenario::decouper_sequence,
            scenario::proposer_directions,
            scenario::expliquer_erreur,
            vision::etat_vision,
            vision::verifier_images,
            vision::choisir_meilleures,
            vision::relancer_avec_prompt,
            scenario::annuler_ecriture,
            scenario::lire_personnages,
            scenario::enregistrer_personnage,
            scenario::supprimer_personnage,
            scenario::conversation_scenario,
            lieux::etat_emplacements,
            lieux::ouvrir_dossier,
            lieux::parcourir_dossier,
            lieux::choisir_dossier_modeles,
            lieux::etat_cles,
            lieux::enregistrer_cle,
            lieux::supprimer_cle,
            lieux::tester_cle,
            reglages_fins::etat_reglages,
            reglages_fins::modifier_reglages_llm,
            reglages_fins::modifier_reglages_workflow,
            reglages_fins::modifier_reglages_variante,
            reglages_fins::adapter_a_ma_machine,
            reglages_fins::recommander_workflow,
            securite::etat_securite,
            securite::essayer_securite,
            securite::ajouter_terme_securite,
            securite::retirer_terme_securite,
            securite::ajouter_temoin_securite,
            securite::retirer_temoin_securite,
            plateau::options_retouche,
            plateau::commander_retouche,
            plateau::commander_agrandissement,
            plateau::importer_image,
            plateau::lire_commandes,
            plateau::annuler_commande,
            plateau::valider_checkpoint,
            plateau::lire_rushes,
            plateau::etat_rushes,
            plateau::agir_rushes,
            plateau::vider_corbeille,
            plateau::creer_dossier,
            plateau::renommer_dossier,
            plateau::supprimer_dossier,
            plateau::image_creation,
            plateau::options_montage,
            plateau::estimer_tournage,
            plateau::commander_clip,
            plateau::video_creation,
            plateau::lire_voix,
            plateau::essayer_voix,
            plateau::garder_voix,
            plateau::supprimer_voix,
            plateau::importer_voix,
            plateau::son_voix,
            mcp::commande_mcp,
            assistant::etat_assistant,
            assistant::plan_assistant,
            assistant::accepter_licences_assistant,
            assistant::telecharger_assistant,
            assistant::terminer_assistant,
            assistant::essai_assistant,
            plateau::lire_sequences,
            plateau::creer_sequence,
            plateau::modifier_sequence,
            plateau::supprimer_sequence,
            plateau::restaurer_sequence,
            plateau::vider_corbeille_sequences,
            plateau::tourner_sequence,
            plateau::lire_castings,
            plateau::lire_casting,
            plateau::image_casting,
            plateau::source_casting,
            plateau::noter_casting,
            plateau::reveler_casting,
            plateau::favori_casting,
            plateau::source_depuis_casting,
            plateau::importer_source_casting,
            plateau::source_casting_depuis_rush,
            plateau::lancer_casting
        ],
    )
    // Moteurs, Plateau, téléchargements et canal MCP, avant la fenêtre ; leur arrêt à la sortie.
    .preparer(|constructeur| constructeur.plugin(lancement::greffon()))
    .avant_de_quitter(lancement::avant_de_quitter)
    .menu_icone(icone::MENU_ICONE)
    .sur_menu(icone::sur_menu)
    // Ce que « Supprimer aussi mes données » efface en plus des fichiers du socle : le dialogue le nomme.
    .contenu_des_donnees(&[
        "rushes",
        "bobines",
        "séquences",
        "voix",
        "personnages",
        "castings",
        "moteurs",
    ])
    // Les modèles ne partent jamais avec « Supprimer aussi mes données », où qu'ils soient rangés.
    .garder_a_l_effacement(gardes::GARDES)
    .garder_selon(gardes::selon)
    // Les réglages propres de Studio (clé `appli`) ne vont pas dans un diagnostic qu'on colle dans un signalement.
    .diagnostic_sans_reglages_propres()
    // Jamais de mise à jour pendant un rendu.
    .empecher_mise_a_jour(occupee)
    // Aucune commande ne se glisse entre la dernière question et la relance : elle serait perdue.
    .pendant_mise_a_jour(|app| {
        const RAISON: &str = "Aria se met à jour : refais ta demande après son redémarrage";
        let ecritures = scenario::suspendre(RAISON)?;
        let file = app
            .try_state::<Arc<Plateau>>()
            .map(|plateau| plateau.suspendre(RAISON))
            .transpose()?;
        Ok((ecritures, file))
    })
    // Ce que la v2 laisse après la mise à jour : proposé au rangement une fois la reprise notée (`lancement.rs`).
    .ancienne_version(studio_coeur::ancienne_v2::restes())
    .avertir_ancienne_version(studio_coeur::ancienne_v2::AVERTISSEMENT)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;

    use super::*;

    const REGLAGES_V2: &str =
        r#"{"emplacements": {"modeles": "D:\\IA"}, "securite": {"sensibles": ["mot"]}}"#;
    const JOURNAL_V2: &str =
        r#"[{"date": "2026-11-01T10:00:00", "action": "Image créée", "objet": "a", "resultat": "ok"}]"#;

    fn profil_v2() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(identite::DOSSIER_DONNEES));
        fs::create_dir_all(dossier.racine()).unwrap();
        fs::write(dossier.reglages(), REGLAGES_V2).unwrap();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        (temp, dossier)
    }

    #[test]
    fn avant_l_installation_les_reglages_de_la_v2_ne_bougent_pas() {
        let (_temp, dossier) = profil_v2();
        convertir(&dossier, true);
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), REGLAGES_V2);
        // Le socle note l'installation au journal dès l'accord : il est converti avant, pour ne rien perdre.
        assert!(
            fs::read_to_string(dossier.journal())
                .unwrap()
                .contains("\"bilan\"")
        );
    }

    #[test]
    fn une_fois_installee_les_reglages_sont_convertis() {
        let (_temp, dossier) = profil_v2();
        convertir(&dossier, false);
        assert!(
            fs::read_to_string(dossier.reglages())
                .unwrap()
                .contains("\"format\"")
        );
    }

    #[test]
    fn seul_un_lancement_qui_attend_l_installation_ne_touche_a_rien() {
        let (temp, dossier) = profil_v2();
        let ailleurs = temp.path().join("ailleurs");
        let zip = temp.path().join("zip");
        let seul = temp.path().join("seul");
        for d in [&zip, &seul, &dossier.programme()] {
            fs::create_dir_all(d).unwrap();
            fs::write(d.join("Aria-Studio.exe"), b"exe").unwrap();
        }
        fs::write(zip.join("fichiers.txt"), "Aria-Studio.exe\n").unwrap();
        let attend = |d: &Path, arguments: &[&str]| {
            let arguments: Vec<String> = arguments.iter().map(|a| (*a).to_owned()).collect();
            attend_ici(&d.join("Aria-Studio.exe"), &dossier, &ailleurs, &arguments)
        };
        assert!(attend(&zip, &[]), "zip décompressé : l'installation est proposée");
        assert!(
            attend(&zip, &["--quitter"]),
            "une demande de fermeture ne change rien"
        );
        assert!(
            !attend(&zip, &["--silencieux"]),
            "au démarrage de Windows, l'appli s'ouvre sans proposer"
        );
        assert!(!attend(&dossier.programme(), &[]), "installée");
        assert!(
            !attend(&seul, &[]),
            "exe seul, sans fichiers.txt : l'essai en profil jetable"
        );
        let apercu = ailleurs.join("Temp1_Aria-Studio.zip");
        fs::create_dir_all(&apercu).unwrap();
        fs::write(apercu.join("Aria-Studio.exe"), b"exe").unwrap();
        assert!(attend(&apercu, &[]), "lancé depuis l'aperçu du zip");
    }

    /// Les noms entre guillemets d'une liste, entre `debut` et la première `fin` qui suit.
    fn entre_guillemets(source: &str, debut: &str, fin: &str) -> BTreeSet<String> {
        let apres = &source[source.find(debut).expect("début de liste") + debut.len()..];
        let liste = &apres[..apres.find(fin).expect("fin de liste")];
        liste.split('"').skip(1).step_by(2).map(str::to_owned).collect()
    }

    /// Les commandes du `generate_handler!` de `appli()`, lues dans ce fichier.
    fn commandes_du_gestionnaire() -> BTreeSet<String> {
        let source = include_str!("main.rs");
        let fonction = &source[source.find("fn appli()").expect("fn appli")..];
        let marque = "generate_handler![";
        let debut = fonction.find(marque).expect("generate_handler") + marque.len();
        let fin = fonction[debut..].find(']').expect("fin du gestionnaire");
        fonction[debut..debut + fin]
            .split(',')
            .filter_map(|c| c.trim().rsplit("::").next())
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Une commande existe à trois endroits (gestionnaire, build.rs, capacité de la fenêtre) : sinon l'interface ne
    /// peut pas l'appeler, sans qu'aucune compilation ne le dise.
    #[test]
    fn chaque_commande_est_au_gestionnaire_a_build_rs_et_dans_la_capacite() {
        let gestionnaire = commandes_du_gestionnaire();
        let build = entre_guillemets(include_str!("../build.rs"), "COMMANDES_APPLI: &[&str] = &[", "];");
        let capacite: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/principale.json")).expect("capacité lisible");
        let permissions: BTreeSet<String> = capacite["permissions"]
            .as_array()
            .expect("permissions")
            .iter()
            .filter_map(|p| p.as_str()?.strip_prefix("allow-").map(|c| c.replace('-', "_")))
            .collect();
        assert!(!gestionnaire.is_empty());
        assert_eq!(gestionnaire, build, "gestionnaire et build.rs");
        assert_eq!(gestionnaire, permissions, "gestionnaire et capacité");
        // Le préfixe `socle_` est réservé aux commandes du socle, qui répond avant l'appli.
        assert!(gestionnaire.iter().all(|c| !c.starts_with("socle_")));
    }
}
