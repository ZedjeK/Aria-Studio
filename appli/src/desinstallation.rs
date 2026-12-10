//! « Désinstaller », dans les Paramètres : ce que l'appli retire d'elle-même (démarrage avec Windows, raccourci du
//! Bureau, `programme\`), étape par étape, puis la fermeture qui confie `programme\` — et les données, si
//! l'utilisateur l'a demandé — à la copie de l'exe du socle (`aria_coeur::fenetre::desinstallation`).
//!
//! Les données restent par défaut. Les modèles restent toujours, même quand les données s'effacent
//! (`studio_coeur::modeles_gardes`). Rien ne s'efface hors du dossier de l'appli : les autres applis Aria ne sont
//! jamais touchées. Chaque étape est tentée même si une autre échoue ; le bilan dit laquelle, et le journal la garde.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use aria_coeur::desinstallation::{self, Programme};
use aria_coeur::fenetre::Etat as EtatDeFin;
use aria_coeur::fenetre::desinstallation as fin;
use aria_coeur::fenetre::raccourci;
use serde::Serialize;
use studio_coeur::emplacements::{DOSSIER_MODELES, Emplacements};
use studio_coeur::journal::{self, Resultat};
use studio_coeur::{Dossier, identite, modeles_gardes};
use tauri::{AppHandle, Emitter, State};

use crate::Etat;
use crate::icone::MENU;

/// L'action des lignes du journal.
const ACTION: &str = "Désinstallation";

/// Les dossiers du dossier de données que « Supprimer aussi mes données » garde toujours (`garder_a_l_effacement` du
/// socle). La copie de fin y ajoute un dossier de modèles choisi à côté (`modeles_gardes::a_garder`).
pub const GARDES: &[(&str, &str)] = &[(DOSSIER_MODELES, LES_MODELES)];

const LES_MODELES: &str = "les modèles téléchargés";

const PORTABLE: &str = "aucune appli installée (mode portable)";
const A_LA_FERMETURE: &str = "sera supprimé une fois l'appli fermée";
const EFFACEES_A_LA_FERMETURE: &str = "seront effacées une fois l'appli fermée, sauf les modèles";

/// Une étape de la désinstallation, telle que l'interface la montre.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Etape {
    etape: &'static str,
    reussie: bool,
    bilan: String,
}

/// Ce que la désinstallation a fait.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BilanDesinstallation {
    etapes: Vec<Etape>,
    /// Le dossier de données.
    donnees: String,
    /// `programme\` ou les données seront supprimés une fois l'appli fermée : l'interface propose de la fermer.
    a_la_fermeture: bool,
    /// Le dossier de données sera effacé une fois l'appli fermée.
    donnees_effacees: bool,
}

/// Ce que le dialogue montre avant de désinstaller.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InfosDesinstallation {
    nom: &'static str,
    /// Le dossier de données.
    donnees: String,
    /// L'appli sert en arrière-plan : elle a pu s'inscrire au démarrage de Windows.
    en_fond: bool,
    /// Le dossier des modèles.
    modeles: String,
    /// Les modèles vivent dans le dossier de données : « Supprimer aussi mes données » les y laisse.
    modeles_dans_les_donnees: bool,
    /// Les moteurs (ComfyUI, llama-server) vivent dans le dossier de données : ils partent avec lui.
    moteurs_dans_les_donnees: bool,
    /// « Supprimer aussi mes données » est possible : le dossier est bien `<profil>\.Aria-Studio`.
    effacement_possible: bool,
    /// Pourquoi l'effacement mettrait les modèles en danger ; rien s'ils sont à l'abri.
    refus_effacement: Option<String>,
}

/// Le dossier de l'utilisateur, parent du dossier de données.
fn profil() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

/// Le dossier de données est-il bien `<profil>\.Aria-Studio` ? Sinon (mode portable d'un essai, dossier mal
/// placé), rien ne s'efface.
fn effacable(racine: &Path, profil: Option<&Path>) -> bool {
    racine.file_name().and_then(|n| n.to_str()) == Some(identite::DOSSIER_DONNEES)
        && profil.is_some_and(|p| desinstallation::racine_effacable(racine, p))
}

fn infos(emplacements: &Emplacements, profil: Option<&Path>) -> InfosDesinstallation {
    let racine = emplacements.dossier.racine();
    InfosDesinstallation {
        nom: identite::NOM,
        donnees: racine.display().to_string(),
        en_fond: identite::EN_FOND,
        modeles: emplacements.modeles.display().to_string(),
        modeles_dans_les_donnees: modeles_gardes::dans_les_donnees(racine, &emplacements.modeles),
        moteurs_dans_les_donnees: emplacements.moteurs.starts_with(racine),
        effacement_possible: effacable(racine, profil),
        refus_effacement: modeles_gardes::a_garder(&emplacements.dossier, Some(&emplacements.modeles)).err(),
    }
}

/// Ce que le dialogue de désinstallation doit dire : où sont les données, et ce que « Supprimer aussi mes données »
/// emporterait avec elles.
#[tauri::command]
pub fn infos_desinstallation(emplacements: State<'_, Emplacements>) -> InfosDesinstallation {
    infos(&emplacements, profil().as_deref())
}

/// Les étapes faites, notées au journal au fur et à mesure.
struct Suivi<'a> {
    dossier: &'a Dossier,
    etapes: Vec<Etape>,
}

impl Suivi<'_> {
    fn noter(&mut self, etape: &'static str, issue: Result<String, String>) {
        let (reussie, bilan) = match issue {
            Ok(bilan) => (true, bilan),
            Err(bilan) => (false, bilan),
        };
        let resultat = if reussie { Resultat::Ok } else { Resultat::Erreur };
        journal::noter(self.dossier, ACTION, etape, resultat, Some(&bilan));
        self.etapes.push(Etape {
            etape,
            reussie,
            bilan,
        });
    }
}

/// Que devient l'entrée de démarrage de Windows ?
#[derive(Debug, PartialEq, Eq)]
enum Demarrage {
    /// Rien n'est inscrit.
    Rien,
    /// L'entrée lance cette appli : elle est retirée.
    Retirer,
    /// L'entrée lance un autre exe (une v2 installée à côté, par exemple) : elle reste.
    Garder,
}

/// L'entrée de démarrage, d'après la commande inscrite sous `Run` : elle n'est retirée que si elle lance cette appli,
/// comme le raccourci du Bureau. `exes` : l'exe installé et l'exe en cours.
fn decider_demarrage(commande: Option<&str>, exes: &[&Path]) -> Demarrage {
    let Some(commande) = commande.map(str::trim).filter(|c| !c.is_empty()) else {
        return Demarrage::Rien;
    };
    if desinstallation::raccourci_a_nous(&studio_coeur::demarrage::exe_de_la_commande(commande), exes) {
        Demarrage::Retirer
    } else {
        Demarrage::Garder
    }
}

#[cfg(windows)]
fn retirer_demarrage(exes: &[&Path]) -> Result<String, String> {
    use studio_coeur::demarrage::windows;

    match decider_demarrage(windows::commande_inscrite().as_deref(), exes) {
        Demarrage::Rien => Ok("rien d'inscrit".to_owned()),
        Demarrage::Garder => Ok("il lance un autre exe : gardé".to_owned()),
        Demarrage::Retirer => windows::oublier()
            .map(|()| "retiré".to_owned())
            .map_err(|e| format!("pas retiré : {e}")),
    }
}

#[cfg(not(windows))]
fn retirer_demarrage(_exes: &[&Path]) -> Result<String, String> {
    Ok("Windows seulement : rien d'inscrit".to_owned())
}

/// Retire le raccourci s'il pointe vers l'appli ; un raccourci vers autre chose reste. `cible` lit où il pointe.
fn retirer_lien(
    lien: &Path,
    exes: &[&Path],
    cible: impl FnOnce(&Path) -> io::Result<PathBuf>,
) -> Result<String, String> {
    if !lien.is_file() {
        return Ok("aucun raccourci".to_owned());
    }
    let cible = cible(lien).map_err(|e| format!("cible illisible, gardé : {e}"))?;
    if !desinstallation::raccourci_a_nous(&cible, exes) {
        return Ok("il pointe vers un autre programme : gardé".to_owned());
    }
    std::fs::remove_file(lien).map_err(|e| format!("pas retiré : {e}"))?;
    Ok("retiré".to_owned())
}

fn retirer_raccourci(app: &AppHandle, exes: &[&Path]) -> Result<String, String> {
    match raccourci::chemin(app) {
        Some(lien) => retirer_lien(&lien, exes, raccourci::cible),
        None => Ok("Bureau introuvable, rien à retirer".to_owned()),
    }
}

/// La v2 que l'installation a gardée entière à côté de `programme\` (`programme.precedent\`), si elle y est : elle
/// n'est pas supprimée avec le programme, puisqu'elle sert à revenir en arrière ; elle part avec les données si on
/// les efface (elle est dans leur dossier).
fn v2_gardee(programme: &Path) -> Option<String> {
    let gardee = studio_coeur::installation::dossier_v2_gardee(programme);
    gardee.is_dir().then(|| {
        format!(
            "ta version 2 est gardée dans {} : supprime ce dossier à la main si tu n'en veux plus",
            gardee.display()
        )
    })
}

/// Désinstalle : démarrage avec Windows, raccourci du Bureau, puis `programme\` (tout de suite, ou une fois l'appli
/// fermée). Les données restent, sauf avec `effacer_donnees` (case cochée par l'utilisateur) : elles sont alors
/// effacées une fois l'appli fermée.
// Sur un fil à part : la copie ne fige pas la fenêtre.
#[tauri::command(async)]
pub fn desinstaller(
    app: AppHandle,
    etat: State<'_, Etat>,
    de_fin: State<'_, EtatDeFin>,
    emplacements: State<'_, Emplacements>,
    effacer_donnees: bool,
) -> Result<BilanDesinstallation, String> {
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = etat.dossier.programme();
    let installe = programme.join(studio_coeur::installation::nom_exe());
    let exes = [installe.as_path(), exe.as_path()];
    let mut suivi = Suivi {
        dossier: &etat.dossier,
        etapes: Vec::new(),
    };

    suivi.noter("Démarrage avec Windows", retirer_demarrage(&exes));
    // Le menu de l'icône relit sa case « Démarrer avec Windows ».
    let _ = app.emit_to(MENU, "etat-icone", ());
    suivi.noter("Raccourci du Bureau", retirer_raccourci(&app, &exes));

    let sort = desinstallation::sort_de_programme(&exe, &programme);
    let issue = match sort {
        Programme::Absent => Ok(PORTABLE.to_owned()),
        Programme::Maintenant => desinstallation::vider_programme(&programme).resume(&programme),
        Programme::ALaFermeture => Ok(A_LA_FERMETURE.to_owned()),
    };
    suivi.noter("Programme", issue);
    // La v2 gardée entière quand la v3 a pris sa place : un filet de retour, jamais supprimé sans que tu le saches.
    if let Some(note) = v2_gardee(&programme) {
        suivi.noter("Version 2 gardée", Ok(note));
    }
    // Quelle que soit la façon dont l'appli se fermera (« Fermer l'appli », Quitter, la croix), `programme\` est
    // confié à la copie de fin à la sortie (`fin::a_la_sortie`).
    if sort == Programme::ALaFermeture {
        de_fin.desinstallee.store(true, Ordering::SeqCst);
    }

    let mut donnees_effacees = false;
    if effacer_donnees {
        let racine = etat.dossier.racine();
        let issue = if effacable(racine, profil().as_deref()) {
            modeles_gardes::a_garder(&etat.dossier, Some(&emplacements.modeles))
                .map(|_| EFFACEES_A_LA_FERMETURE.to_owned())
                .map_err(|raison| format!("gardées : {raison}"))
        } else {
            Err(format!(
                "gardées : {} n'est pas un dossier de données d'appli Aria",
                racine.display()
            ))
        };
        if issue.is_ok() {
            de_fin.effacer_donnees.store(true, Ordering::SeqCst);
            donnees_effacees = true;
        }
        suivi.noter("Données", issue);
    }

    Ok(BilanDesinstallation {
        etapes: suivi.etapes,
        donnees: etat.dossier.racine().display().to_string(),
        a_la_fermeture: sort == Programme::ALaFermeture || donnees_effacees,
        donnees_effacees,
    })
}

/// Ferme l'appli après la désinstallation : si elle tourne depuis `programme\`, une copie de l'exe, rangée dans le
/// cache, attend sa fermeture puis vide `programme\` (et les données, si elles sont à effacer).
#[tauri::command]
pub fn fermer_apres_desinstallation(app: AppHandle, de_fin: State<'_, EtatDeFin>) -> Result<(), String> {
    let effacer = de_fin.effacer_donnees.load(Ordering::SeqCst);
    fin::fermer_apres_desinstallation(app, de_fin).map_err(|e| {
        // Le socle conseille alors de supprimer le dossier de données à la main : les modèles y sont peut-être.
        if effacer {
            format!("{e} Mets d'abord tes modèles de côté, s'ils sont dedans.")
        } else {
            e
        }
    })
}

/// À la sortie de l'appli : désinstallée sans être passée par « Fermer l'appli », `programme\` est confié maintenant
/// à la copie de fin. Un échec est noté au journal : il n'y a plus de fenêtre pour le dire.
pub fn a_la_sortie(de_fin: &EtatDeFin) {
    fin::a_la_sortie(de_fin);
}

/// La copie de l'exe, lancée avec `--finir-desinstallation <numéro>` : attend la fin de l'appli, vide `programme\`,
/// efface les données si on le lui a demandé, et le note au journal. Rend vrai si c'était bien ce lancement-là (il
/// n'y a alors rien d'autre à faire : ni fenêtre, ni instance unique).
pub fn finir_si_demande(arguments: &[String], dossier: &Dossier) -> bool {
    let Some(processus) = desinstallation::processus_a_attendre(arguments) else {
        return false;
    };
    if !desinstallation::effacer_demande(arguments) {
        fin::finir(dossier, processus, false, GARDES);
        return true;
    }
    // Relu maintenant : les réglages ont pu changer entre la demande et la fermeture.
    match modeles_gardes::a_garder(dossier, None) {
        Ok(noms) => {
            let gardes: Vec<(&str, &str)> = noms.iter().map(|nom| (nom.as_str(), LES_MODELES)).collect();
            fin::finir(dossier, processus, true, &gardes);
        }
        Err(raison) => {
            journal::noter(
                dossier,
                ACTION,
                "Données",
                Resultat::Erreur,
                Some(&format!("gardées : {raison}")),
            );
            fin::finir(dossier, processus, false, GARDES);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// Un dossier de test, à part, effacé à la fin.
    struct DossierDeTest {
        chemin: PathBuf,
    }

    impl DossierDeTest {
        fn nouveau(nom: &str) -> Self {
            let chemin = std::env::temp_dir().join(format!(
                "aria-studio-desinstallation-{}-{nom}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&chemin);
            fs::create_dir_all(&chemin).expect("dossier de test");
            Self { chemin }
        }
    }

    impl Drop for DossierDeTest {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.chemin);
        }
    }

    const INSTALLE: &str = r"C:\Users\moi\.Aria-Studio\programme\Aria-Studio.exe";
    const ZIP: &str = r"C:\Telechargements\Aria-Studio\Aria-Studio.exe";

    fn exes() -> [&'static Path; 2] {
        [Path::new(INSTALLE), Path::new(ZIP)]
    }

    #[test]
    fn le_demarrage_n_est_retire_que_s_il_lance_cette_appli() {
        let ligne = |exe: &str| studio_coeur::demarrage::commande_pour(Path::new(exe));
        assert_eq!(decider_demarrage(None, &exes()), Demarrage::Rien);
        assert_eq!(decider_demarrage(Some("  "), &exes()), Demarrage::Rien);
        assert_eq!(
            decider_demarrage(Some(&ligne(INSTALLE)), &exes()),
            Demarrage::Retirer
        );
        assert_eq!(decider_demarrage(Some(&ligne(ZIP)), &exes()), Demarrage::Retirer);
        // La casse d'un chemin Windows ne compte pas.
        assert_eq!(
            decider_demarrage(Some(&ligne(&INSTALLE.to_uppercase())), &exes()),
            Demarrage::Retirer
        );
        // Une v2 installée ailleurs : son entrée reste.
        let v2 = r"C:\Users\moi\AppData\Local\Aria Studio\Aria Studio.exe";
        assert_eq!(decider_demarrage(Some(&ligne(v2)), &exes()), Demarrage::Garder);
    }

    #[test]
    fn un_raccourci_vers_cette_appli_est_retire() {
        let dossier = DossierDeTest::nouveau("raccourci-a-nous");
        let lien = dossier.chemin.join("Aria Studio.lnk");
        fs::write(&lien, b"lien").expect("lien de test");
        let bilan = retirer_lien(&lien, &exes(), |_| Ok(PathBuf::from(INSTALLE)));
        assert_eq!(bilan, Ok("retiré".to_owned()));
        assert!(!lien.exists());
    }

    #[test]
    fn un_raccourci_vers_autre_chose_reste() {
        let dossier = DossierDeTest::nouveau("raccourci-autre");
        let lien = dossier.chemin.join("Aria Studio.lnk");
        fs::write(&lien, b"lien").expect("lien de test");
        let bilan = retirer_lien(&lien, &exes(), |_| Ok(PathBuf::from(r"C:\Autre\Autre.exe")));
        assert_eq!(bilan, Ok("il pointe vers un autre programme : gardé".to_owned()));
        assert!(lien.exists());
    }

    #[test]
    fn un_raccourci_illisible_reste_et_l_etape_echoue() {
        let dossier = DossierDeTest::nouveau("raccourci-illisible");
        let lien = dossier.chemin.join("Aria Studio.lnk");
        fs::write(&lien, b"lien").expect("lien de test");
        let bilan = retirer_lien(&lien, &exes(), |_| Err(io::Error::other("cassé")));
        assert!(bilan.is_err_and(|e| e.contains("gardé")));
        assert!(lien.exists());
    }

    #[test]
    fn sans_raccourci_il_n_y_a_rien_a_retirer() {
        let dossier = DossierDeTest::nouveau("sans-raccourci");
        let lien = dossier.chemin.join("Aria Studio.lnk");
        let bilan = retirer_lien(&lien, &exes(), |_| panic!("pas de lecture sans fichier"));
        assert_eq!(bilan, Ok("aucun raccourci".to_owned()));
    }

    #[test]
    fn seul_le_dossier_de_l_appli_dans_le_profil_s_efface() {
        let profil = Path::new(r"C:\Users\moi");
        let bon = profil.join(identite::DOSSIER_DONNEES);
        assert!(effacable(&bon, Some(profil)));
        // Pas de profil connu : rien ne s'efface.
        assert!(!effacable(&bon, None));
        // Le dossier commun, une autre appli, le profil lui-même, un dossier d'ailleurs.
        assert!(!effacable(&profil.join(".Aria"), Some(profil)));
        assert!(!effacable(&profil.join(".Aria-Autre"), Some(profil)));
        assert!(!effacable(profil, Some(profil)));
        assert!(!effacable(
            &Path::new(r"D:\Cle").join(identite::DOSSIER_DONNEES),
            Some(profil)
        ));
        // Le mode portable d'un essai : `data\` à côté de l'exe.
        assert!(!effacable(Path::new(r"C:\Essai\data"), Some(profil)));
    }

    #[test]
    fn le_dialogue_dit_ou_sont_les_modeles_et_les_moteurs() {
        let profil = Path::new(r"C:\Users\moi");
        let racine = profil.join(identite::DOSSIER_DONNEES);
        let dossier = Dossier::a(&racine);
        let mut emplacements = Emplacements {
            data: racine.join("data"),
            modeles: racine.join("modeles"),
            moteurs: racine.join("moteurs"),
            portable: false,
            dossier,
        };
        let dedans = infos(&emplacements, Some(profil));
        assert!(dedans.modeles_dans_les_donnees);
        assert!(dedans.moteurs_dans_les_donnees);
        assert!(dedans.effacement_possible);
        assert_eq!(dedans.nom, identite::NOM);
        assert_eq!(dedans.refus_effacement, None);

        // Mêlés aux données, ils ne seraient pas à l'abri : le dialogue le dit.
        emplacements.modeles = racine.join("data").join("modeles");
        assert!(infos(&emplacements, Some(profil)).refus_effacement.is_some());

        // Des modèles rangés ailleurs par l'utilisateur ne sont pas dans les données.
        emplacements.modeles = PathBuf::from(r"D:\Modeles");
        let dehors = infos(&emplacements, Some(profil));
        assert!(!dehors.modeles_dans_les_donnees);
        assert!(dehors.moteurs_dans_les_donnees);
        assert_eq!(dehors.modeles, r"D:\Modeles");
    }

    #[test]
    fn les_modeles_sont_gardes_et_le_socle_accepte_ce_nom() {
        let noms: Vec<&str> = GARDES.iter().map(|(nom, _)| *nom).collect();
        assert_eq!(noms, ["modeles"]);
        assert!(desinstallation::verifier_gardes(&noms).is_ok());
    }

    #[test]
    fn la_v2_gardee_est_signalee_jamais_supprimee() {
        let dossier = DossierDeTest::nouveau("v2-gardee");
        let programme = dossier.chemin.join("programme");
        assert_eq!(v2_gardee(&programme), None);
        let gardee = dossier.chemin.join("programme.precedent");
        fs::create_dir_all(&gardee).expect("v2 de test");
        fs::write(gardee.join("Aria Studio.exe"), b"v2").expect("exe de test");
        let note = v2_gardee(&programme).expect("la v2 gardée est signalée");
        assert!(note.contains("programme.precedent"), "{note}");
        assert!(gardee.join("Aria Studio.exe").is_file());
    }

    #[test]
    fn le_bilan_part_vers_l_interface_en_camel_case() {
        let bilan = BilanDesinstallation {
            etapes: vec![Etape {
                etape: "Raccourci du Bureau",
                reussie: true,
                bilan: "retiré".to_owned(),
            }],
            donnees: r"C:\Users\moi\.Aria-Studio".to_owned(),
            a_la_fermeture: true,
            donnees_effacees: false,
        };
        let json = serde_json::to_value(&bilan).expect("sérialisation");
        assert_eq!(json["aLaFermeture"], true);
        assert_eq!(json["donneesEffacees"], false);
        assert_eq!(json["etapes"][0]["etape"], "Raccourci du Bureau");
        assert_eq!(json["etapes"][0]["reussie"], true);
    }

    #[test]
    fn la_copie_de_fin_n_est_reconnue_que_par_son_argument() {
        let dossier = DossierDeTest::nouveau("finir");
        let racine = Dossier::a(&dossier.chemin);
        let arguments = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(!finir_si_demande(&arguments(&[]), &racine));
        assert!(!finir_si_demande(&arguments(&["--silencieux"]), &racine));
        // Sans numéro de processus, ce n'est pas la copie de fin.
        assert!(!finir_si_demande(
            &arguments(&["--finir-desinstallation"]),
            &racine
        ));
    }

    #[test]
    fn lancee_hors_du_cache_la_copie_de_fin_ne_supprime_rien() {
        let dossier = DossierDeTest::nouveau("hors-du-cache");
        let racine = Dossier::a(&dossier.chemin);
        let programme = racine.programme();
        fs::create_dir_all(&programme).expect("programme de test");
        fs::write(programme.join("Aria-Studio.exe"), b"exe").expect("exe de test");
        fs::write(dossier.chemin.join("reglages.json"), b"{}").expect("réglages de test");
        // L'exe des tests ne tourne pas depuis `cache\desinstallation\` : même avec l'ordre d'effacer les données,
        // la copie de fin reconnaît que ce n'est pas elle, le dit au journal et ne touche à rien.
        let arguments = ["--finir-desinstallation", "1", "--effacer-donnees"].map(str::to_owned);
        assert!(finir_si_demande(&arguments, &racine));
        assert!(programme.join("Aria-Studio.exe").is_file());
        assert!(dossier.chemin.join("reglages.json").is_file());
    }
}
