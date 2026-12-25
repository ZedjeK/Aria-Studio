//! Le registre commun de la famille Aria (`usage.json` du dossier commun, décision 0009) : quelle appli utilise quel
//! modèle. Studio y déclare les modèles qu'il range dans le dossier commun, et il refuse d'en mettre un à la corbeille
//! si une autre appli s'en sert : un modèle ne disparaît pas sous les pieds d'une autre appli.
//!
//! Le registre ne sert que si les modèles de Studio sont bien dans le dossier commun. Un dossier des modèles ailleurs
//! (celui de la v2, un choix de l'utilisateur, le mode portable d'un essai) n'est ni lu ni écrit : aucune autre appli
//! ne s'y sert.
//!
//! Un modèle y est nommé par son chemin relatif dans `modeles\`, avec des `/` (`llm/Qwen3-8B-Q4_K_M.gguf`).

use std::path::{Component, Path};

use aria_coeur::commun::Commun;
use aria_coeur::moteurs;

use crate::emplacements::commun_de;
use crate::{Dossier, identite, journal};

/// Le nom sous lequel Studio se déclare : celui que l'utilisateur lit quand une autre appli en parle.
pub const APPLI: &str = identite::NOM;

/// Le dossier commun, si le dossier des modèles est bien le sien (`modeles\` du dossier commun, ou dedans).
fn commun_des_modeles(dossier: &Dossier, modeles_dir: &Path) -> Option<Commun> {
    let commun = commun_de(dossier)?;
    modeles_dir.starts_with(commun.modeles()).then_some(commun)
}

/// Le nom d'un modèle dans le registre : son chemin relatif, avec des `/`.
fn cle_du_registre(cle: &str) -> String {
    cle.replace('\\', "/")
}

/// Les fichiers de modèle (`.safetensors` et `.gguf`) du dossier, par leur chemin relatif. Ni la corbeille, ni les
/// liens, ni les fichiers en cours de téléchargement.
fn modeles_presents(modeles_dir: &Path) -> Vec<String> {
    fn parcourir(base: &Path, dossier: &Path, trouves: &mut Vec<String>) {
        for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
            let Ok(genre) = entree.file_type() else { continue };
            let chemin = entree.path();
            if genre.is_dir() {
                if entree.file_name() != crate::collection::CORBEILLE {
                    parcourir(base, &chemin, trouves);
                }
            } else if genre.is_file() && est_un_modele(&chemin) {
                let relatif: Vec<String> = chemin
                    .strip_prefix(base)
                    .into_iter()
                    .flat_map(Path::components)
                    .filter_map(|c| match c {
                        Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect();
                if !relatif.is_empty() {
                    trouves.push(relatif.join("/"));
                }
            }
        }
    }
    let mut trouves = Vec::new();
    parcourir(modeles_dir, modeles_dir, &mut trouves);
    trouves.sort();
    trouves
}

fn est_un_modele(chemin: &Path) -> bool {
    chemin
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("safetensors") || e.eq_ignore_ascii_case("gguf"))
}

/// Déclare au registre commun les modèles de Studio que le registre ne lui connaît pas encore, et rend leur nombre.
/// Rien n'est écrit si tout est déclaré, ou si les modèles ne sont pas dans le dossier commun.
///
/// # Errors
/// Une autre appli écrit dans le dossier commun en ce moment (le verrou), ou le registre ne s'écrit pas : les modèles
/// déjà déclarés le restent, le lancement suivant reprend le reste.
pub fn declarer_modeles(dossier: &Dossier, modeles_dir: &Path) -> Result<usize, String> {
    let Some(commun) = commun_des_modeles(dossier, modeles_dir) else {
        return Ok(0);
    };
    let connus = moteurs::registre(&commun).modeles;
    let manquants: Vec<String> = modeles_presents(modeles_dir)
        .into_iter()
        .filter(|cle| connus.get(cle).is_none_or(|applis| !applis.contains(APPLI)))
        .collect();
    for cle in &manquants {
        moteurs::declarer_modele(&commun, APPLI, cle)?;
    }
    Ok(manquants.len())
}

/// Au lancement : déclare les modèles, et le note au journal seulement s'il y a eu du nouveau ou un échec.
pub fn declarer_au_lancement(dossier: &Dossier, modeles_dir: &Path) {
    match declarer_modeles(dossier, modeles_dir) {
        Ok(0) => {}
        Ok(n) => journal::noter(
            dossier,
            "Registre commun",
            "",
            journal::Resultat::Ok,
            Some(&format!("{n} modèle(s) déclaré(s) comme utilisés par {APPLI}")),
        ),
        Err(e) => journal::noter(
            dossier,
            "Registre commun",
            "",
            journal::Resultat::Partiel,
            Some(&format!("modèles pas tous déclarés : {e}")),
        ),
    }
}

/// Le modèle est parti à la corbeille : Studio ne s'en sert plus, et les autres applis ne doivent plus le croire.
pub fn oublier(dossier: &Dossier, modeles_dir: &Path, cle: &str) {
    noter_le_registre(dossier, modeles_dir, cle, moteurs::oublier_modele);
}

/// Le modèle revient de la corbeille : Studio le déclare de nouveau, sans attendre le lancement suivant.
pub fn redeclarer(dossier: &Dossier, modeles_dir: &Path, cle: &str) {
    if est_un_modele(Path::new(cle)) {
        noter_le_registre(dossier, modeles_dir, cle, moteurs::declarer_modele);
    }
}

/// Un échec du registre commun se note au journal : la corbeille, elle, a déjà fait son travail.
fn noter_le_registre(
    dossier: &Dossier,
    modeles_dir: &Path,
    cle: &str,
    geste: fn(&Commun, &str, &str) -> Result<(), String>,
) {
    let Some(commun) = commun_des_modeles(dossier, modeles_dir) else {
        return;
    };
    if let Err(e) = geste(&commun, APPLI, &cle_du_registre(cle)) {
        journal::noter(
            dossier,
            "Registre commun",
            // Pas le nom : ce peut être un fichier déposé à la main, nommé par l'utilisateur.
            "",
            journal::Resultat::Partiel,
            Some(&e),
        );
    }
}

/// Les autres applis que Studio qui se servent de ce modèle (`cle` : son chemin relatif dans `modeles\`). Vide si les
/// modèles de Studio ne sont pas dans le dossier commun.
///
/// # Errors
/// Le registre commun ne se lit pas : on ne sait pas qui s'en sert, ce qui ne veut pas dire personne.
pub fn autres_applis(dossier: &Dossier, modeles_dir: &Path, cle: &str) -> Result<Vec<String>, String> {
    let Some(commun) = commun_des_modeles(dossier, modeles_dir) else {
        return Ok(Vec::new());
    };
    let mut applis = moteurs::utilisateurs_du_modele(&commun, &cle_du_registre(cle))?;
    applis.retain(|a| a != APPLI);
    Ok(applis)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// Un profil de test : `.Aria-Studio` (le dossier de données) et `.Aria` (le dossier commun) côte à côte.
    struct Profil {
        _temp: tempfile::TempDir,
        dossier: Dossier,
        commun: Commun,
    }

    fn profil() -> Profil {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
        fs::create_dir_all(dossier.racine()).unwrap();
        let commun = Commun::a(temp.path().join(".Aria"));
        Profil {
            _temp: temp,
            dossier,
            commun,
        }
    }

    fn poser(dossier: &Path, relatif: &str) -> PathBuf {
        let chemin = dossier.join(relatif);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(&chemin, b"x").unwrap();
        chemin
    }

    #[test]
    fn les_modeles_du_dossier_commun_sont_declares_une_fois() {
        let p = profil();
        let modeles = p.commun.modeles();
        poser(&modeles, "image/Krea2/modeles/krea2.safetensors");
        poser(&modeles, "llm/Qwen3.gguf");
        // Ni un autre type de fichier, ni un téléchargement en cours, ni la corbeille.
        poser(&modeles, "llm/notes.txt");
        poser(&modeles, "llm/Gros.gguf.part");
        poser(&modeles, ".corbeille/llm/Vieux.gguf");

        assert_eq!(declarer_modeles(&p.dossier, &modeles), Ok(2));
        let registre = moteurs::registre(&p.commun).modeles;
        assert_eq!(registre.len(), 2);
        assert!(registre["image/Krea2/modeles/krea2.safetensors"].contains(APPLI));
        assert!(registre["llm/Qwen3.gguf"].contains(APPLI));
        // Le lancement suivant n'a rien à refaire.
        assert_eq!(declarer_modeles(&p.dossier, &modeles), Ok(0));
        // Un modèle ajouté depuis est déclaré, seul.
        poser(&modeles, "llm/Autre.gguf");
        assert_eq!(declarer_modeles(&p.dossier, &modeles), Ok(1));
    }

    #[test]
    fn hors_du_dossier_commun_le_registre_n_est_ni_lu_ni_ecrit() {
        let p = profil();
        let ancien = p.dossier.racine().join("modeles");
        poser(&ancien, "llm/Qwen3.gguf");
        assert_eq!(declarer_modeles(&p.dossier, &ancien), Ok(0));
        assert!(!p.commun.racine().exists());
        assert_eq!(
            autres_applis(&p.dossier, &ancien, "llm/Qwen3.gguf"),
            Ok(Vec::new())
        );
    }

    #[test]
    fn un_registre_commun_illisible_ne_veut_pas_dire_personne() {
        let p = profil();
        let modeles = p.commun.modeles();
        let pose = poser(&modeles, "llm/Qwen3.gguf");
        fs::write(p.commun.registre(), "{ abime").unwrap();
        let data = p.dossier.racine().join("data");
        let erreur = crate::collection::mettre_a_la_corbeille(&p.dossier, &data, &modeles, "llm/Qwen3.gguf")
            .expect_err("jeté sans savoir qui s'en sert");
        assert!(
            erreur.contains("on ne sait pas quelles applis s'en servent"),
            "{erreur}"
        );
        assert!(pose.is_file());
    }

    #[test]
    fn un_modele_qu_une_autre_appli_utilise_est_signale() {
        let p = profil();
        let modeles = p.commun.modeles();
        poser(&modeles, "llm/Qwen3.gguf");
        moteurs::declarer_modele(&p.commun, "Aria Etabli", "llm/Qwen3.gguf").unwrap();
        assert_eq!(declarer_modeles(&p.dossier, &modeles), Ok(1));
        // Seules les autres applis comptent, pas Studio lui-même.
        assert_eq!(
            autres_applis(&p.dossier, &modeles, "llm/Qwen3.gguf"),
            Ok(vec!["Aria Etabli".to_owned()])
        );
        // Le chemin à la Windows se lit pareil.
        assert_eq!(
            autres_applis(&p.dossier, &modeles, "llm\\Qwen3.gguf"),
            Ok(vec!["Aria Etabli".to_owned()])
        );
        assert_eq!(
            autres_applis(&p.dossier, &modeles, "llm/Inconnu.gguf"),
            Ok(Vec::new())
        );
    }

    #[test]
    fn un_modele_utilise_seulement_par_studio_n_est_pas_signale() {
        let p = profil();
        let modeles = p.commun.modeles();
        poser(&modeles, "llm/Qwen3.gguf");
        declarer_modeles(&p.dossier, &modeles).unwrap();
        assert_eq!(
            autres_applis(&p.dossier, &modeles, "llm/Qwen3.gguf"),
            Ok(Vec::new())
        );
    }

    #[test]
    fn un_modele_jete_n_est_plus_dit_utilise_et_le_redevient_restaure() {
        let p = profil();
        let modeles = p.commun.modeles();
        let data = p.dossier.racine().join("data");
        fs::create_dir_all(&data).unwrap();
        poser(&modeles, "llm/Seul.gguf");
        declarer_modeles(&p.dossier, &modeles).unwrap();
        let utilisateurs = || moteurs::utilisateurs_du_modele(&p.commun, "llm/Seul.gguf").unwrap();
        assert_eq!(utilisateurs(), vec![APPLI.to_owned()]);

        crate::collection::mettre_a_la_corbeille(&p.dossier, &data, &modeles, "llm/Seul.gguf").unwrap();
        assert!(utilisateurs().is_empty(), "{:?}", utilisateurs());

        crate::collection::restaurer(&p.dossier, &data, &modeles, "llm/Seul.gguf").unwrap();
        assert_eq!(utilisateurs(), vec![APPLI.to_owned()]);
    }

    #[test]
    fn un_modele_partage_ne_part_pas_a_la_corbeille() {
        let p = profil();
        let modeles = p.commun.modeles();
        let data = p.dossier.racine().join("data");
        fs::create_dir_all(&data).unwrap();
        poser(&modeles, "llm/Partage.gguf");
        poser(&modeles, "llm/Seul.gguf");
        moteurs::declarer_modele(&p.commun, "Aria Etabli", "llm/Partage.gguf").unwrap();
        declarer_modeles(&p.dossier, &modeles).unwrap();

        let refus = crate::collection::mettre_a_la_corbeille(&p.dossier, &data, &modeles, "llm/Partage.gguf")
            .unwrap_err();
        assert!(refus.contains("sert aussi à : Aria Etabli"), "{refus}");
        assert!(modeles.join("llm/Partage.gguf").is_file());
        // Un modèle que Studio est seul à utiliser part à la corbeille comme avant.
        crate::collection::mettre_a_la_corbeille(&p.dossier, &data, &modeles, "llm/Seul.gguf").unwrap();
        assert!(!modeles.join("llm/Seul.gguf").exists());
    }

    #[test]
    fn un_verrou_pris_par_une_autre_appli_ne_casse_rien() {
        let p = profil();
        let modeles = p.commun.modeles();
        poser(&modeles, "llm/Qwen3.gguf");
        let _verrou = p.commun.verrouiller("Aria Etabli").unwrap();
        let erreur = declarer_modeles(&p.dossier, &modeles).unwrap_err();
        assert!(erreur.contains("Aria Etabli"), "{erreur}");
        // Rien n'est déclaré, le journal le dit sans panique.
        declarer_au_lancement(&p.dossier, &modeles);
        assert!(
            journal::lire(&p.dossier)
                .iter()
                .any(|o| o.bilan.contains("pas tous déclarés"))
        );
    }
}
