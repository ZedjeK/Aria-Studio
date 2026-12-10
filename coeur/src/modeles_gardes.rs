//! Ce que « Supprimer aussi mes données » garde : les modèles, souvent des dizaines de Go, où qu'ils soient rangés dans
//! le dossier de données.
//!
//! `modeles\` est toujours gardé. Un dossier choisi dans Réglages → Emplacements, s'il est dans le dossier de données,
//! l'est aussi : le socle garde un dossier par son nom, à la racine (`aria_coeur::desinstallation`). Quand ce n'est
//! pas possible (les modèles mêlés au reste des données), l'effacement est refusé : dans le doute, rien ne part.

use std::fs;
use std::io;
use std::path::{Component, Path};

use aria_coeur::desinstallation::verifier_gardes;

use crate::Dossier;
use crate::emplacements::{DOSSIER_DATA, DOSSIER_MODELES, DOSSIER_MOTEURS, modeles_choisis};

/// Les dossiers qui ne se gardent pas pour des modèles rangés dedans : ce sont ceux des données à effacer.
const DONNEES: &[&str] = &[DOSSIER_DATA, DOSSIER_MOTEURS, "sauvegardes", "secrets"];

/// Les dossiers à garder, par leur nom à la racine du dossier de données. `en_cours` : le dossier des modèles de ce
/// lancement, que les réglages ne donnent plus si l'utilisateur vient d'en choisir un autre (les fichiers, eux, n'ont
/// pas bougé).
///
/// # Errors
/// Pourquoi les modèles ne peuvent pas être gardés à coup sûr : il ne faut alors rien effacer.
pub fn a_garder(dossier: &Dossier, en_cours: Option<&Path>) -> Result<Vec<String>, String> {
    verifier_reglages(dossier)?;
    let mut noms = vec![DOSSIER_MODELES.to_owned()];
    if let Some(choisi) = modeles_choisis(dossier) {
        for nom in noms_a_garder(dossier.racine(), &choisi)? {
            ajouter(&mut noms, nom);
        }
    }
    if let Some(en_cours) = en_cours {
        // La copie de fin ne connaîtra que les réglages : un dossier qu'ils ne donnent plus partirait sans un mot.
        let connus = noms_a_garder(dossier.racine(), en_cours)?;
        if connus.iter().any(|nom| !noms.contains(nom)) {
            return Err(format!(
                "des modèles sont encore dans {}, que tu viens de remplacer : déplace-les d'abord",
                en_cours.display()
            ));
        }
    }
    Ok(noms)
}

/// Le dossier est-il dans le dossier de données ? La casse, les liens et les noms courts de Windows ne trompent pas.
pub fn dans_les_donnees(racine: &Path, modeles: &Path) -> bool {
    !restes(racine, modeles).is_empty()
}

/// Des réglages illisibles cachent peut-être un dossier de modèles choisi.
fn verifier_reglages(dossier: &Dossier) -> Result<(), String> {
    let illisible = |raison: String| Err(format!("reglages.json ne dit pas où sont tes modèles ({raison})"));
    let texte = match fs::read_to_string(dossier.reglages()) {
        Ok(texte) => texte,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return illisible(e.to_string()),
    };
    match serde_json::from_str::<serde_json::Value>(texte.trim_start_matches('\u{feff}')) {
        Ok(_) => Ok(()),
        Err(e) => illisible(e.to_string()),
    }
}

/// Les noms à garder pour que `modeles` survive ; aucun s'il est hors du dossier de données.
fn noms_a_garder(racine: &Path, modeles: &Path) -> Result<Vec<String>, String> {
    let mut noms = Vec::new();
    for reste in restes(racine, modeles) {
        let nom = reste
            .first()
            .filter(|nom| !DONNEES.iter().any(|d| d.eq_ignore_ascii_case(nom)))
            .filter(|nom| !nom.contains('\u{fffd}') && verifier_gardes(&[nom.as_str()]).is_ok());
        let Some(nom) = nom else {
            return Err(format!(
                "tes modèles ({}) sont mêlés au reste des données : range-les ailleurs d'abord",
                modeles.display()
            ));
        };
        ajouter(&mut noms, nom.clone());
    }
    Ok(noms)
}

fn ajouter(noms: &mut Vec<String>, nom: String) {
    if !noms.contains(&nom) {
        noms.push(nom);
    }
}

/// Le chemin de `modeles` sous `racine`, tel qu'il est écrit, puis tel que Windows le résout (liens, noms courts).
/// Vide s'il est ailleurs.
fn restes(racine: &Path, modeles: &Path) -> Vec<Vec<String>> {
    let ecrit = sous(racine, modeles);
    let resolu = match (fs::canonicalize(racine), fs::canonicalize(modeles)) {
        (Ok(racine), Ok(modeles)) => sous(&racine, &modeles),
        _ => None,
    };
    ecrit.into_iter().chain(resolu).collect()
}

/// Ce qui reste de `chemin` une fois `racine` retirée, sans tenir compte de la casse ; rien s'il n'est pas dessous.
fn sous(racine: &Path, chemin: &Path) -> Option<Vec<String>> {
    let texte = |c: Component<'_>| c.as_os_str().to_string_lossy().into_owned();
    let mut reste = chemin.components();
    for attendu in racine.components() {
        if texte(reste.next()?).to_lowercase() != texte(attendu).to_lowercase() {
            return None;
        }
    }
    Some(reste.map(texte).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aria_coeur::desinstallation::effacer_donnees_sauf_aide;
    use std::path::PathBuf;

    struct Essai {
        _temp: tempfile::TempDir,
        dossier: Dossier,
    }

    impl Essai {
        fn nouveau() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
            fs::create_dir_all(dossier.racine()).unwrap();
            Self { _temp: temp, dossier }
        }

        fn racine(&self) -> &Path {
            self.dossier.racine()
        }

        /// Un modèle de test dans ce dossier.
        fn poser(&self, dossier: &Path) -> PathBuf {
            fs::create_dir_all(dossier).unwrap();
            let modele = dossier.join("poids.safetensors");
            fs::write(&modele, "26 Go").unwrap();
            modele
        }

        /// Le dossier des modèles choisi dans les réglages.
        fn choisir(&self, modeles: &Path) {
            let json =
                serde_json::json!({ "format": 1, "appli": { "emplacements": { "modeles": modeles } } });
            fs::write(self.dossier.reglages(), json.to_string()).unwrap();
        }

        /// Ce que fait la copie de fin.
        fn effacer(&self) {
            let noms = a_garder(&self.dossier, None).unwrap();
            let noms: Vec<&str> = noms.iter().map(String::as_str).collect();
            assert!(effacer_donnees_sauf_aide(self.racine(), &noms).is_empty());
        }
    }

    #[test]
    fn l_effacement_garde_les_modeles_et_emporte_le_reste() {
        let e = Essai::nouveau();
        let modele = e.poser(&e.racine().join("modeles").join("image").join("Krea2"));
        e.poser(&e.racine().join("moteurs"));
        e.poser(&e.racine().join("data"));
        fs::write(e.dossier.reglages(), "{}").unwrap();
        e.effacer();
        assert!(modele.is_file());
        let restes: Vec<_> = fs::read_dir(e.racine())
            .unwrap()
            .flatten()
            .map(|f| f.file_name())
            .collect();
        assert_eq!(restes, ["modeles"]);
    }

    #[test]
    fn un_dossier_de_modeles_choisi_dans_les_donnees_est_garde_aussi() {
        let e = Essai::nouveau();
        let choisi = e.racine().join("Mes modèles");
        let ancien = e.poser(&e.racine().join("modeles"));
        let modele = e.poser(&choisi.join("video"));
        e.choisir(&choisi);
        e.effacer();
        assert!(modele.is_file());
        // Changer de dossier ne déplace rien : les modèles d'avant sont peut-être encore là.
        assert!(ancien.is_file());
        assert!(!e.dossier.reglages().exists());
    }

    #[test]
    fn la_casse_du_chemin_choisi_ne_trompe_pas() {
        let e = Essai::nouveau();
        let choisi = PathBuf::from(
            e.racine()
                .join("Poids")
                .display()
                .to_string()
                .replace(".Aria-Studio", ".ARIA-STUDIO"),
        );
        e.choisir(&choisi);
        assert_eq!(a_garder(&e.dossier, None).unwrap(), ["modeles", "Poids"]);
        assert!(dans_les_donnees(e.racine(), &choisi));
    }

    #[test]
    fn des_modeles_ranges_ailleurs_n_ajoutent_rien() {
        let e = Essai::nouveau();
        let ailleurs = e.racine().parent().unwrap().join("Modeles");
        e.poser(&ailleurs);
        e.choisir(&ailleurs);
        assert_eq!(a_garder(&e.dossier, Some(&ailleurs)).unwrap(), ["modeles"]);
        assert!(!dans_les_donnees(e.racine(), &ailleurs));
        // Un voisin dont le nom commence pareil n'est pas dans le dossier de données.
        let voisin = e
            .racine()
            .parent()
            .unwrap()
            .join(".Aria-Studio-2")
            .join("modeles");
        assert!(!dans_les_donnees(e.racine(), &voisin));
    }

    #[test]
    fn des_modeles_meles_aux_donnees_bloquent_l_effacement() {
        let e = Essai::nouveau();
        for refuse in ["", "data", "Data", "cache", "programme", "secrets", "moteurs"] {
            e.choisir(&e.racine().join(refuse));
            assert!(
                a_garder(&e.dossier, None).is_err(),
                "{refuse:?} aurait dû bloquer"
            );
        }
        e.choisir(&e.racine().join("x").join("..").join("data"));
        e.poser(&e.racine().join("x"));
        e.poser(&e.racine().join("data"));
        assert!(a_garder(&e.dossier, None).is_err());
    }

    #[test]
    fn des_reglages_illisibles_bloquent_l_effacement() {
        let e = Essai::nouveau();
        fs::write(e.dossier.reglages(), "{ \"appli\": ").unwrap();
        assert!(a_garder(&e.dossier, None).is_err());
        // Sans réglages, il n'y a pas de dossier choisi.
        fs::remove_file(e.dossier.reglages()).unwrap();
        assert_eq!(a_garder(&e.dossier, None).unwrap(), ["modeles"]);
    }

    #[test]
    fn un_dossier_de_modeles_tout_juste_remplace_bloque_l_effacement() {
        let e = Essai::nouveau();
        let avant = e.racine().join("Poids");
        e.poser(&avant);
        assert!(a_garder(&e.dossier, Some(&avant)).is_err());
        // Tant que les réglages le donnent encore, il est gardé.
        e.choisir(&avant);
        assert_eq!(a_garder(&e.dossier, Some(&avant)).unwrap(), ["modeles", "Poids"]);
    }
}
