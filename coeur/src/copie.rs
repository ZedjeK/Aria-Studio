//! Copier un fichier sans jamais en écraser un autre.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

/// Copie seulement si la cible n'existe pas encore, sans course possible entre le test et la création : une cible qui
/// existe donne [`io::ErrorKind::AlreadyExists`] et reste telle quelle. La source est ouverte la première : une source
/// absente ne laisse pas de cible vide derrière elle.
pub(crate) fn copier_sans_ecraser(source: &Path, cible: &Path) -> io::Result<()> {
    let mut entree = fs::File::open(source)?;
    let mut sortie = OpenOptions::new().write(true).create_new(true).open(cible)?;
    io::copy(&mut entree, &mut sortie)?;
    sortie.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn la_copie_est_identique_et_n_ecrase_jamais() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.txt");
        let cible = temp.path().join("cible.txt");
        fs::write(&source, "contenu").unwrap();
        copier_sans_ecraser(&source, &cible).unwrap();
        assert_eq!(fs::read_to_string(&cible).unwrap(), "contenu");

        // Une cible déjà là reste intacte, et l'erreur le dit.
        fs::write(&source, "autre").unwrap();
        let erreur = copier_sans_ecraser(&source, &cible).unwrap_err();
        assert_eq!(erreur.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&cible).unwrap(), "contenu");
    }

    #[test]
    fn une_source_absente_ne_laisse_pas_de_cible_trompeuse() {
        let temp = tempfile::tempdir().unwrap();
        let erreur =
            copier_sans_ecraser(&temp.path().join("absente"), &temp.path().join("cible")).unwrap_err();
        assert_eq!(erreur.kind(), ErrorKind::NotFound);
        assert!(
            !temp.path().join("cible").exists(),
            "aucune cible vide n'est créée"
        );
    }
}
