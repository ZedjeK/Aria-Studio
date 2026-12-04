//! Le diagnostic à coller dans un signalement de bug : celui du socle (`aria_coeur::diagnostic` : version, build,
//! Windows, WebView2, réglages, dernières lignes du journal), sauf un point. Le socle reprend tous les réglages, ceux
//! de l'appli compris ; ceux de Studio contiennent la liste de mots du filtre de sécurité de l'utilisateur, ses
//! phrases témoins, ses favoris et les chemins de ses dossiers : un signalement public ne doit pas les porter. Ici
//! les réglages communs (fond, mises à jour, notifications, raccourcis) sont repris tels quels, et ceux de Studio
//! sont réduits au nom de leurs sections.
//!
//! Rien n'est envoyé : le texte part dans le presse-papiers, l'utilisateur le relit et le colle lui-même. Aucun
//! secret : `secrets\` n'est jamais lu. Le chemin du profil devient `%USERPROFILE%`.

use crate::{Dossier, identite, journal};

pub use aria_coeur::diagnostic::{Contexte, LIGNES_JOURNAL, masquer_profil, version_windows};

/// Le texte du diagnostic.
pub fn texte(dossier: &Dossier, contexte: &Contexte) -> String {
    let valeur = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("inconnue")
            .to_owned()
    };
    let mut lignes = vec![
        format!("Diagnostic de {}", identite::NOM),
        format!("Version : {}", identite::VERSION),
        format!("Windows : {}", valeur(&contexte.windows)),
        format!("WebView2 : {}", valeur(&contexte.webview2)),
        format!("Dossier de données : {}", dossier.racine().display()),
        String::new(),
        "Build :".to_owned(),
    ];
    match contexte.build.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
        Some(build) => lignes.extend(build.lines().map(|l| format!("  {l}"))),
        None => {
            lignes.push("  inconnu : pas de BUILDINFO.txt à côté de l'exe (exe compilé à la main)".to_owned())
        }
    }

    lignes.push(String::new());
    lignes.push("Réglages :".to_owned());
    let mut reglages = aria_coeur::Reglages::charger(dossier);
    let mut sections: Vec<String> = reglages.appli.keys().cloned().collect();
    sections.sort();
    reglages.appli.clear();
    let communs = serde_json::to_string_pretty(&reglages).unwrap_or_else(|e| format!("illisibles : {e}"));
    lignes.extend(communs.lines().map(|l| format!("  {l}")));
    lignes.push(if sections.is_empty() {
        "  Réglages de Studio : aucune section".to_owned()
    } else {
        format!(
            "  Réglages de Studio (sections seulement, leur contenu n'est pas repris) : {}",
            sections.join(", ")
        )
    });

    lignes.push(String::new());
    lignes.push(format!(
        "Journal ({LIGNES_JOURNAL} dernières opérations au plus, la plus récente en bas) :"
    ));
    let operations = journal::lire(dossier);
    let debut = operations.len().saturating_sub(LIGNES_JOURNAL);
    for operation in operations.iter().skip(debut) {
        lignes.push(format!(
            "  {}  {}  {}",
            operation.date, operation.genre, operation.bilan
        ));
    }

    // Le profil d'après le dossier de données (son parent), qui est la source de tous les chemins du texte, puis
    // celui que donne Windows s'il diffère.
    let profil_du_dossier = dossier.racine().parent().map(|p| p.display().to_string());
    let texte = masquer_profil(&lignes.join("\n"), profil_du_dossier.as_deref());
    masquer_profil(&texte, contexte.profil.as_deref())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    /// Un dossier de données `<profil>\.Aria-Studio` avec des réglages au format du socle, dont des sections de
    /// Studio qui portent du contenu privé, et deux lignes de journal.
    fn dossier_de_test() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(".Aria-Studio");
        fs::create_dir_all(&racine).unwrap();
        let dossier = Dossier::a(&racine);
        fs::write(
            racine.join("reglages.json"),
            serde_json::json!({
                "format": 1,
                "chercherMisesAJour": false,
                "appli": {
                    "securite": { "termes": ["mot-prive-du-filtre"], "temoins": ["phrase temoin privee"] },
                    "emplacements": { "modeles": racine.join("mes-modeles").display().to_string() },
                    "favoris": { "modele-secret": true }
                }
            })
            .to_string(),
        )
        .unwrap();
        journal::consigner(&dossier, "Installation", "installé");
        journal::consigner(&dossier, "Mise à jour", "[erreur] réseau coupé");
        (temp, dossier)
    }

    fn contexte(profil: &Path) -> Contexte {
        Contexte {
            build: Some("Version : 3.0.0\nCommit : abc1234".to_owned()),
            windows: Some("Windows 11 Pro 24H2 (build 26100.2894)".to_owned()),
            webview2: Some("131.0.2903.51".to_owned()),
            profil: Some(profil.display().to_string()),
        }
    }

    #[test]
    fn le_diagnostic_dit_ou_en_est_l_appli() {
        let (temp, dossier) = dossier_de_test();
        let texte = texte(&dossier, &contexte(temp.path()));
        assert!(texte.starts_with("Diagnostic de Aria Studio"), "{texte}");
        assert!(texte.contains("Windows 11 Pro 24H2"), "{texte}");
        assert!(texte.contains("WebView2 : 131.0.2903.51"), "{texte}");
        assert!(texte.contains("  Commit : abc1234"), "{texte}");
        assert!(texte.contains("\"chercherMisesAJour\": false"), "{texte}");
        // Le journal, la plus récente en bas.
        let ancienne = texte.find("installé").expect("première ligne du journal");
        let recente = texte.find("réseau coupé").expect("seconde ligne du journal");
        assert!(ancienne < recente, "{texte}");
    }

    #[test]
    fn les_reglages_prives_de_studio_ne_sont_pas_dans_le_diagnostic() {
        let (temp, dossier) = dossier_de_test();
        let texte = texte(&dossier, &contexte(temp.path()));
        for prive in [
            "mot-prive-du-filtre",
            "phrase temoin privee",
            "modele-secret",
            "mes-modeles",
        ] {
            assert!(
                !texte.contains(prive),
                "{prive} est dans le diagnostic :\n{texte}"
            );
        }
        // Seuls les noms des sections y sont, pour savoir ce que le fichier contient.
        assert!(texte.contains("emplacements, favoris, securite"), "{texte}");
    }

    #[test]
    fn le_chemin_du_profil_est_masque() {
        let (temp, dossier) = dossier_de_test();
        let profil = temp.path().display().to_string();
        let texte = texte(&dossier, &contexte(temp.path()));
        assert!(texte.contains(r"Dossier de données : %USERPROFILE%"), "{texte}");
        assert!(!texte.contains(&profil), "{texte}");
    }

    #[test]
    fn sans_build_ni_reglages_ni_journal_le_diagnostic_se_lit_quand_meme() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
        let texte = texte(&dossier, &Contexte::default());
        assert!(texte.contains("Windows : inconnue"), "{texte}");
        assert!(texte.contains("pas de BUILDINFO.txt"), "{texte}");
        assert!(texte.contains("Réglages de Studio : aucune section"), "{texte}");
    }
}
