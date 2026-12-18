//! Ce que la v2 laisse sur un PC après la mise à jour vers la v3, et ce que la v3 en fait.
//!
//! Le socle propose de ranger l'ancienne version (Paramètres, et une fois à l'ouverture de la fenêtre) pour ce que
//! l'appli lui déclare par `Appli::ancienne_version` : ici [`restes`]. Rien n'est supprimé : tout va dans
//! `sauvegardes\ancienne-version-<date>\`, avec l'accord de l'utilisateur, et rien ne se range tant que la v2 tourne.
//!
//! Le rangement exige que la reprise des données soit faite, ce que dit `sauvegardes\reprise.json`. Le socle l'écrit
//! par `Appli::reprendre`, qui copie tout le dossier de données de l'ancienne version : pour Studio, qui garde son
//! `.Aria-Studio`, ce serait aussi ses modèles et ses moteurs, des dizaines de Go. Studio ne copie que ce qu'il
//! convertit (le journal et `reglages.json`, copiés avant d'être convertis) : [`noter_la_reprise`] écrit le témoin
//! après coup, avec ce qui a vraiment été fait.
//!
//! Deux contournements du socle, à retirer quand il sait faire : le témoin écrit ici (Aria-Modele#365, avec #323) et
//! l'entrée de démarrage de la v2, retirée au lieu d'être reprise (Aria-Modele#364). Le témoin ne s'écrit que dans
//! [`noter_la_reprise`] : un changement de son format, côté socle, ne touche que cette fonction.

use std::fs;

use aria_coeur::ancienne_version::Restes;
use aria_coeur::reprise::{self, Bilan};

use crate::journal::{self, Resultat};
use crate::{Dossier, donnees, pont_v2, reglages};

/// Le nom de l'entrée de démarrage avec Windows de la v2. Celle de la v3 s'appelle « Aria-Studio » : le socle ne
/// reconnaît donc pas l'entrée de la v2 comme la sienne, la laisse en place, et la case « Démarrer avec Windows »
/// de la v3 reste décochée alors que Windows lance toujours l'exe. Contournement : Aria-Modele#364.
pub const DEMARRAGE_DE_LA_V2: &str = "Aria Studio";

/// Le fichier de choix de la v2 d'avant `reglages.json` : la v3 le laisse en place sans le lire.
const FICHIER_DE_LA_V2: &str = "aria.yaml";

/// Ce que le socle dit avant de ranger : ce qu'il ne peut pas savoir.
pub const AVERTISSEMENT: &str = "La version 2 ne se lancera plus d'elle-même : pour y revenir, remets ses fichiers depuis ce dossier \
     de rangement (la procédure est dans le guide de migration du dépôt). Son démarrage avec Windows est retiré : \
     recoche « Démarrer avec Windows » si tu le veux avec la version 3.";

/// Ce que la v2 laisse : sa copie entière gardée par la mise à jour (`programme.precedent\`), son fichier de choix, et
/// son entrée de démarrage avec Windows.
#[must_use]
pub fn restes() -> Restes {
    Restes {
        dans_le_dossier: vec![
            format!("{}{}", donnees::DOSSIER_PROGRAMME, pont_v2::SUFFIXE_PRECEDENT),
            FICHIER_DE_LA_V2.to_owned(),
        ],
        ailleurs: Vec::new(),
        demarrage: vec![DEMARRAGE_DE_LA_V2.to_owned()],
    }
}

/// Note la reprise des données, une seule fois : le témoin que le socle attend pour proposer le rangement.
/// Contournement : Aria-Modele#365 (une écriture du témoin sans copie du dossier de données).
///
/// Les copies d'avant la conversion du journal et de `reglages.json` (faites au lancement, avant le socle) disent ce
/// qui a été repris ; sans elles, il n'y avait rien à reprendre. L'échec d'écriture du témoin se note au journal : le
/// rangement ne se proposera pas, et le prochain lancement retentera.
pub fn noter_la_reprise(dossier: &Dossier) {
    if reprise::bilan(dossier).is_some() {
        return;
    }
    let mut bilan = Bilan {
        ancien: dossier.racine().display().to_string(),
        ..Bilan::default()
    };
    for (prefixe, fichier) in [
        (journal::PREFIXE_AVANT_SOCLE, "journal.json"),
        (reglages::PREFIXE_AVANT_SOCLE, "reglages.json"),
    ] {
        if let Some(copie) = derniere_copie(dossier, prefixe) {
            bilan.repris.push(format!(
                "{fichier} converti au format du socle, original gardé dans sauvegardes\\{copie}"
            ));
        }
    }
    let ecrit = serde_json::to_string_pretty(&bilan)
        .map_err(|e| e.to_string())
        .and_then(|texte| {
            fs::create_dir_all(dossier.sauvegardes()).map_err(|e| e.to_string())?;
            donnees::ecrire_entier(&dossier.sauvegardes().join(reprise::TEMOIN), texte.as_bytes())
                .map_err(|e| e.to_string())
        });
    match ecrit {
        Ok(()) => journal::noter(dossier, "Reprise", "", Resultat::Ok, Some(&resume(&bilan))),
        Err(e) => journal::noter(
            dossier,
            "Reprise",
            "",
            Resultat::Erreur,
            Some(&format!("le témoin de la reprise n'a pas pu être écrit : {e}")),
        ),
    }
}

fn resume(bilan: &Bilan) -> String {
    if bilan.repris.is_empty() {
        "sur place : rien à reprendre, aucune ancienne version n'a laissé de réglages ni de journal à convertir"
            .to_owned()
    } else {
        format!(
            "sur place : {} élément(s) repris, aucun non repris",
            bilan.repris.len()
        )
    }
}

/// La plus récente des copies de `sauvegardes\` dont le nom commence par `prefixe`.
fn derniere_copie(dossier: &Dossier, prefixe: &str) -> Option<String> {
    let mut noms: Vec<String> = fs::read_dir(dossier.sauvegardes())
        .ok()?
        .flatten()
        .filter_map(|entree| entree.file_name().into_string().ok())
        .filter(|nom| nom.starts_with(prefixe) && nom.ends_with(".json"))
        .collect();
    noms.sort();
    noms.pop()
}

#[cfg(test)]
mod tests {
    use aria_coeur::ancienne_version::{Genre, apercu};

    use super::*;

    fn dossier_pret(temp: &tempfile::TempDir) -> Dossier {
        let dossier = Dossier::a(temp.path().join(".Aria-Studio"));
        dossier.preparer().unwrap();
        dossier
    }

    #[test]
    fn les_restes_declares_sont_surs_a_ranger() {
        let _ = crate::identite::declarer_au_socle();
        let temp = tempfile::tempdir().unwrap();
        let dossier = dossier_pret(&temp);
        restes().verifier(&dossier).unwrap();
    }

    #[test]
    fn les_noms_sont_ceux_que_la_v2_et_le_pont_ecrivent() {
        let restes = restes();
        assert_eq!(restes.dans_le_dossier, ["programme.precedent", "aria.yaml"]);
        assert_eq!(restes.demarrage, ["Aria Studio"]);
        assert!(restes.ailleurs.is_empty());
    }

    #[test]
    fn la_reprise_se_note_une_seule_fois_avec_les_copies_faites() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = dossier_pret(&temp);
        let sauvegardes = dossier.sauvegardes();
        fs::write(sauvegardes.join("journal-avant-socle-20261218-093732.json"), "[]").unwrap();
        fs::write(
            sauvegardes.join("reglages-avant-socle-20261218-093732.json"),
            "{}",
        )
        .unwrap();

        noter_la_reprise(&dossier);
        let bilan = reprise::bilan(&dossier).expect("le témoin est écrit");
        assert_eq!(bilan.repris.len(), 2, "{bilan:?}");
        assert!(bilan.repris[0].contains("journal.json"), "{bilan:?}");
        assert!(
            bilan.repris[1].contains("reglages-avant-socle-20261218-093732.json"),
            "{bilan:?}"
        );
        assert!(bilan.non_repris.is_empty());
        assert!(bilan.copie.is_empty(), "aucun dossier entier n'est copié");

        // Une copie de plus plus tard ne change rien : la reprise a eu lieu.
        fs::write(sauvegardes.join("journal-avant-socle-20270101-000000.json"), "[]").unwrap();
        noter_la_reprise(&dossier);
        assert_eq!(reprise::bilan(&dossier).unwrap(), bilan);
    }

    #[test]
    fn sans_ancienne_version_le_bilan_est_vide() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = dossier_pret(&temp);
        noter_la_reprise(&dossier);
        let bilan = reprise::bilan(&dossier).expect("le témoin est écrit");
        assert!(
            bilan.repris.is_empty() && bilan.non_repris.is_empty(),
            "{bilan:?}"
        );
    }

    #[test]
    fn le_rangement_n_est_possible_qu_une_fois_la_reprise_notee() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = dossier_pret(&temp);
        let precedent = dossier.racine().join("programme.precedent").join("python");
        fs::create_dir_all(&precedent).unwrap();
        fs::write(precedent.join("python.exe"), "exe").unwrap();
        fs::write(dossier.racine().join("aria.yaml"), "favoris: {}").unwrap();

        // Les restes de fichiers se voient dès maintenant ; l'entrée de démarrage dépend du registre de ce PC.
        let avant = apercu(&dossier, &restes());
        let fichiers = |a: &aria_coeur::ancienne_version::Apercu| {
            a.restes.iter().filter(|r| r.genre != Genre::Demarrage).count()
        };
        assert_eq!(fichiers(&avant), 2, "{avant:?}");
        assert!(!avant.reprise_faite, "rien ne se range avant la reprise");

        noter_la_reprise(&dossier);
        let apres = apercu(&dossier, &restes());
        assert!(apres.reprise_faite);
        assert_eq!(fichiers(&apres), 2);
        let dossiers: Vec<_> = apres
            .restes
            .iter()
            .filter(|r| r.genre == Genre::Dossier)
            .collect();
        assert_eq!(dossiers.len(), 1);
        assert!(
            dossiers[0].taille >= 3,
            "la taille du dossier est celle de son contenu"
        );
    }

    #[test]
    fn l_avertissement_dit_comment_revenir_et_ce_qui_part_du_demarrage() {
        assert!(AVERTISSEMENT.contains("remets ses fichiers"));
        assert!(AVERTISSEMENT.contains("Démarrer avec Windows"));
    }
}
