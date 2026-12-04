//! Nom de l'appli, de son exe et de son dossier de données : un seul endroit pour toute l'appli, rempli par
//! init.ps1.

/// Nom affiché.
pub const NOM: &str = "Aria Studio";

/// Nom de l'exe, sans extension.
pub const NOM_EXE: &str = "Aria-Studio";

/// Nom du dossier de données, dans le profil de l'utilisateur.
pub const DOSSIER_DONNEES: &str = ".Aria-Studio";

/// La promesse de l'appli, en une phrase.
pub const PROMESSE: &str =
    "Un studio d'images et de vidéos 100 % local : un LLM local écrit le prompt, ComfyUI le tourne.";

/// Version X.Y.Z, celle de `[workspace.package]` dans Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// L'appli sert en arrière-plan : icône de notification, la croix range la fenêtre dans l'icône, démarrage
/// automatique proposé (désactivé par défaut). Faux : ni icône ni démarrage automatique, la croix quitte.
/// Réglé par init.ps1 d'après la fiche projet.
pub const EN_FOND: bool = true;

/// L'exe propose de se ranger dans le dossier `programme\` du dossier de données (appli de bureau). Faux : exe
/// portable seulement. Réglé par init.ps1 d'après la fiche projet.
pub const INSTALLABLE: bool = true;

/// Cet exe est-il une version d'essai (`X.Y.Z-essai.N`) ? Seules les versions d'essai gardent le mode portable (`data\`
/// à côté de l'exe, `--portable`, « Lancer sans installer », « Ne plus me proposer ») : il isole l'essai d'une v2
/// installée. Une version publiée suit la décision 0008 du modèle : chaque appli s'installe, sans lancement portable.
pub fn est_essai() -> bool {
    est_essai_la(VERSION)
}

/// [`est_essai`] pour une version donnée : « X.Y.Z-essai.N » est un essai, « X.Y.Z » ne l'est pas, ni un texte qui
/// n'est pas une version.
pub fn est_essai_la(version: &str) -> bool {
    crate::mises_a_jour::lire_actuelle(version).is_some_and(|actuelle| actuelle.essai.is_some())
}

/// Ce que cette appli dit d'elle-même au socle du dépôt modèle (`aria-coeur`), qui en tire ses noms : « Aria Studio »,
/// `Aria-Studio` et `.Aria-Studio`, ceux des constantes ci-dessus. À déclarer par [`declarer_au_socle`].
pub const SOCLE: aria_coeur::identite::Identite = aria_coeur::identite::Identite {
    nom: "Studio",
    promesse: PROMESSE,
    version: VERSION,
    en_fond: EN_FOND,
};

/// Déclare l'identité de l'appli au socle. À appeler une fois, tout au début du lancement de chaque exe : le socle
/// retient la première identité qu'il voit, et prend « Essai » si on ne lui en a rien dit.
///
/// # Errors
/// Le socle a déjà retenu une autre identité : le dossier de données et l'entropie des secrets ne seraient pas ceux
/// de Studio.
pub fn declarer_au_socle() -> Result<(), String> {
    match aria_coeur::identite::definir(SOCLE) {
        Ok(()) => Ok(()),
        Err(_) if aria_coeur::identite::identite() == SOCLE => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seule_une_version_d_essai_en_est_une() {
        assert!(est_essai_la("3.0.0-essai.1"));
        assert!(est_essai_la("3.1.0-essai.12"));
        assert!(!est_essai_la("3.0.0"));
        assert!(!est_essai_la("3.0.0-essai.0"), "le numéro d'essai commence à 1");
        assert!(!est_essai_la("3.0.0-beta.1"));
        assert!(!est_essai_la("essai"));
        assert!(!est_essai_la(""));
    }

    #[test]
    fn l_identite_du_socle_donne_les_noms_de_l_appli() {
        // Le socle dérive ses noms de `SOCLE.nom` : ils doivent rester ceux que cette appli a toujours eus, sinon le
        // dossier de données et l'entropie du chiffrement des secrets (le nom de l'exe) changeraient.
        assert_eq!(format!("Aria {}", SOCLE.nom), NOM);
        assert_eq!(format!("Aria-{}", SOCLE.nom), NOM_EXE);
        assert_eq!(format!(".Aria-{}", SOCLE.nom), DOSSIER_DONNEES);
    }

    #[test]
    fn la_version_est_x_y_z_ou_un_essai() {
        // « X.Y.Z », ou « X.Y.Z-essai.N » pour une release de test (tools/version.ps1 accepte les mêmes).
        assert!(crate::mises_a_jour::lire_actuelle(VERSION).is_some(), "{VERSION}");
    }

    #[test]
    fn les_noms_se_correspondent() {
        assert_eq!(NOM.replace(' ', "-"), NOM_EXE);
        assert_eq!(DOSSIER_DONNEES, format!(".{NOM_EXE}"));
    }
}
