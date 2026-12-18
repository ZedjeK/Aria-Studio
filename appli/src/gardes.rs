//! Ce que « Supprimer aussi mes données » garde. La désinstallation est celle du socle
//! (`aria_coeur::fenetre::desinstallation`) ; Studio lui dit seulement quels dossiers du dossier de données ne
//! partent jamais avec le reste : les modèles, souvent des dizaines de Go, où qu'ils soient rangés
//! (`studio_coeur::modeles_gardes`). Dans le doute, rien ne s'efface.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use studio_coeur::emplacements::DOSSIER_MODELES;
use studio_coeur::{Dossier, modeles_gardes};

/// Ce que le dialogue de désinstallation dit des modèles du dossier commun.
const LES_MODELES: &str = "les modèles téléchargés";

/// Ce que le dialogue dit d'un dossier de modèles choisi dans Réglages, rangé dans le dossier de données.
const MODELES_CHOISIS: &str = "les modèles du dossier que tu as choisi";

/// Les dossiers du dossier de données que « Supprimer aussi mes données » garde toujours
/// (`Appli::garder_a_l_effacement` du socle). `selon` y ajoute un dossier de modèles choisi à côté.
pub const GARDES: &[(&str, &str)] = &[(DOSSIER_MODELES, LES_MODELES)];

/// Le dossier des modèles de ce lancement : les réglages ne le donnent plus si l'utilisateur vient d'en choisir un
/// autre, alors que les fichiers n'ont pas bougé. La copie de fin, elle, ne le connaît pas et ne lit que les réglages.
static MODELES_EN_COURS: OnceLock<PathBuf> = OnceLock::new();

/// Retient le dossier des modèles de ce lancement, une fois pour toutes.
pub fn retenir_les_modeles(dossier: &Path) {
    let _ = MODELES_EN_COURS.set(dossier.to_path_buf());
}

/// Les dossiers à garder d'après ce que Studio contient (`Appli::garder_selon` du socle) : leur nom à la racine du
/// dossier de données, et ce que le dialogue en dit. Relue à l'ouverture du dialogue, à la désinstallation et au
/// moment d'effacer.
///
/// # Errors
/// Pourquoi les modèles ne peuvent pas être gardés à coup sûr : il ne faut alors rien effacer.
pub fn selon(dossier: &Dossier) -> Result<Vec<(String, String)>, String> {
    let noms = modeles_gardes::a_garder(dossier, MODELES_EN_COURS.get().map(PathBuf::as_path))?;
    Ok(noms
        .into_iter()
        .map(|nom| {
            let raison = if nom == DOSSIER_MODELES {
                LES_MODELES
            } else {
                MODELES_CHOISIS
            };
            (nom, raison.to_owned())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_modeles_du_dossier_commun_sont_toujours_gardes() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
        let gardes = selon(&dossier).unwrap();
        assert_eq!(gardes, vec![(DOSSIER_MODELES.to_owned(), LES_MODELES.to_owned())]);
    }

    #[test]
    fn des_reglages_illisibles_refusent_l_effacement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
        dossier.preparer().unwrap();
        std::fs::write(dossier.reglages(), "{ pas du json").unwrap();
        let raison = selon(&dossier).unwrap_err();
        assert!(raison.contains("reglages.json"), "{raison}");
    }
}
