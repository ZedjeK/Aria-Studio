//! `journal.json`, dans le dossier de données : le journal du socle (`aria-coeur`), les 500 dernières opérations, de la
//! plus ancienne à la plus récente. Jamais de secret dans un bilan.
//!
//! Le socle ne note que deux choses par opération : un genre et un bilan d'une ligne. Le reste du cœur continue de noter
//! par [`noter`] (action, objet, résultat, détail) ; [`bilan`] compose le bilan : le résultat en tête entre crochets
//! quand ce n'est pas « ok » (`[erreur]`, `[en partie]`, `[annulé]`), puis l'objet et le détail. L'interface le relit
//! par la même règle (`lireBilan`, `interface/src/lib/journal.ts`), et [`lire_bilan`] en est l'inverse.
//!
//! Avant la reprise du journal par le socle, ce fichier avait le format de la v2, la plus récente en premier :
//!
//! ```json
//! [{"date": "2026-11-14T10:12:03", "action": "Modèle mis à la corbeille", "objet": "image/x.safetensors",
//!   "resultat": "ok", "detail": "…"}]
//! ```
//!
//! Le socle ne lit pas ce format : il le prendrait pour un journal illisible et le remplacerait à sa première écriture.
//! [`convertir_l_ancien_format`] le convertit donc une seule fois, au lancement, avant tout appel au socle, après en
//! avoir copié l'original dans `sauvegardes\journal-avant-socle-AAAAMMJJ-HHMMSS.json`. Les clés que la conversion ne
//! connaît pas ne passent que dans cette copie.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::dates::{self, Date};
use serde_json::Value;

use crate::copie::copier_sans_ecraser;
use crate::{Dossier, donnees};

pub use aria_coeur::journal::{OPERATIONS_MAX, Operation, consigner, lire};

/// Le détail d'une opération est coupé à cette longueur, en caractères.
pub const DETAIL_MAX: usize = 500;

pub(crate) const PREFIXE_AVANT_SOCLE: &str = "journal-avant-socle-";
const PREFIXE_ILLISIBLE: &str = "journal-illisible-";

/// Comment une opération s'est terminée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resultat {
    #[default]
    Ok,
    Erreur,
    Partiel,
    Annule,
}

/// Les marqueurs qui ouvrent un bilan ; « ok » n'en a pas. Les mêmes que dans `interface/src/lib/journal.ts`.
const MARQUEURS: [(&str, Resultat); 3] = [
    ("[erreur]", Resultat::Erreur),
    ("[en partie]", Resultat::Partiel),
    ("[annulé]", Resultat::Annule),
];

impl Resultat {
    fn marqueur(self) -> Option<&'static str> {
        MARQUEURS
            .iter()
            .find(|(_, resultat)| *resultat == self)
            .map(|(marqueur, _)| *marqueur)
    }
}

/// Le bilan d'une opération, en une ligne : le résultat (sauf « ok »), puis l'objet et le détail. Le détail est coupé à
/// [`DETAIL_MAX`] caractères. Sans objet ni détail, un « ok » dit « fait ».
pub fn bilan(objet: &str, resultat: Resultat, detail: Option<&str>) -> String {
    let objet = objet.trim();
    let detail: String = detail
        .map(str::trim)
        .unwrap_or_default()
        .chars()
        .take(DETAIL_MAX)
        .collect();
    let corps = match (objet.is_empty(), detail.is_empty()) {
        (false, false) => format!("{objet} — {detail}"),
        (false, true) => objet.to_owned(),
        (true, false) => detail,
        (true, true) if resultat == Resultat::Ok => "fait".to_owned(),
        (true, true) => String::new(),
    };
    match resultat.marqueur() {
        Some(marqueur) if corps.is_empty() => marqueur.to_owned(),
        Some(marqueur) => format!("{marqueur} {corps}"),
        None => corps,
    }
}

/// Le résultat que dit un bilan, et le bilan sans son marqueur : l'inverse de [`bilan`]. Un bilan sans marqueur (ceux
/// que note le socle lui-même) est « ok ».
pub fn lire_bilan(bilan: &str) -> (Resultat, &str) {
    for (marqueur, resultat) in MARQUEURS {
        if let Some(reste) = bilan.strip_prefix(marqueur)
            && (reste.is_empty() || reste.starts_with(' '))
        {
            return (resultat, reste.trim_start());
        }
    }
    (Resultat::Ok, bilan)
}

/// Note une opération à la fin du journal. Ne renvoie pas d'erreur : un journal qui ne s'écrit pas ne doit pas faire
/// échouer l'opération elle-même.
///
/// Un journal encore au format de la v2 est converti d'abord ([`convertir_l_ancien_format`]) : le socle le
/// remplacerait sinon, et le lancement convertit seulement le dossier de données effectif, pas celui du profil où le
/// pont de mise à jour écrit.
pub fn noter(dossier: &Dossier, action: &str, objet: &str, resultat: Resultat, detail: Option<&str>) {
    convertir_l_ancien_format(dossier);
    consigner(dossier, action, &bilan(objet, resultat, detail));
}

/// Ce que la conversion de l'ancien journal a fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// Les opérations passées dans le format du socle.
    pub operations: usize,
    /// La copie de l'ancien fichier, dans `sauvegardes\` ; `None` si elle n'a pas pu se faire.
    pub copie: Option<PathBuf>,
}

/// Convertit le journal du format de la v2 à celui du socle, une seule fois : à appeler au lancement, **avant** tout
/// appel au socle, qui remplacerait sinon l'ancien journal. Sans ancien format (journal absent, déjà converti ou écrit
/// par le socle), ne fait rien et renvoie `None`. Un journal illisible est copié à côté dans `sauvegardes\`, et le
/// socle en commence un nouveau.
///
/// L'opération est notée au journal. Si la copie de l'original échoue, la conversion se fait quand même : sinon le
/// socle remplacerait l'ancien journal sans rien en garder ; la note le dit.
pub fn convertir_l_ancien_format(dossier: &Dossier) -> Option<Conversion> {
    convertir_a(dossier, dates::maintenant())
}

fn convertir_a(dossier: &Dossier, quand: Date) -> Option<Conversion> {
    let chemin = dossier.journal();
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            mettre_de_cote(dossier, &chemin, quand);
            return None;
        }
        // Absent, ou verrouillé : rien à convertir maintenant.
        Err(_) => return None,
    };
    let Ok(Value::Array(entrees)) = serde_json::from_str::<Value>(&texte) else {
        mettre_de_cote(dossier, &chemin, quand);
        return None;
    };
    let entrees: Vec<Value> = entrees.into_iter().filter(Value::is_object).collect();
    if !entrees.iter().any(est_ancienne) {
        return None;
    }
    let copie = copier_a_cote(dossier, &chemin, PREFIXE_AVANT_SOCLE, quand).ok();
    // L'ancien format a la plus récente en tête, le socle la plus récente à la fin.
    let mut ordre = entrees;
    if ordre.first().is_some_and(est_ancienne) {
        ordre.reverse();
    }
    let mut operations: Vec<Operation> = ordre.iter().filter_map(convertir_entree).collect();
    if operations.len() > OPERATIONS_MAX {
        operations.drain(..operations.len() - OPERATIONS_MAX);
    }
    let converti = serde_json::to_string_pretty(&operations).ok()?;
    donnees::ecrire_entier(&chemin, converti.as_bytes()).ok()?;
    let conversion = Conversion {
        operations: operations.len(),
        copie,
    };
    let note = match conversion.copie.as_deref().and_then(Path::file_name) {
        Some(nom) => format!(
            "converti au format du socle : {} opérations, copie de l'original dans sauvegardes\\{}",
            conversion.operations,
            nom.to_string_lossy()
        ),
        None => format!(
            "converti au format du socle : {} opérations, sans copie de l'original (la copie a échoué)",
            conversion.operations
        ),
    };
    consigner(dossier, "journal", &note);
    Some(conversion)
}

/// Une entrée au format de la v2 : une `action`, et pas de `bilan`.
fn est_ancienne(entree: &Value) -> bool {
    entree.get("action").is_some_and(Value::is_string) && entree.get("bilan").is_none()
}

/// Une entrée de l'ancien journal ou du nouveau, au format du socle ; rien si elle n'a la forme d'aucun des deux.
fn convertir_entree(entree: &Value) -> Option<Operation> {
    if !est_ancienne(entree) {
        return serde_json::from_value(entree.clone()).ok();
    }
    let texte = |cle: &str| entree.get(cle).and_then(Value::as_str);
    let resultat = match texte("resultat") {
        Some("erreur") => Resultat::Erreur,
        Some("partiel") => Resultat::Partiel,
        Some("annule") => Resultat::Annule,
        _ => Resultat::Ok,
    };
    Some(Operation {
        date: texte("date").unwrap_or_default().to_owned(),
        genre: texte("action").unwrap_or_default().to_owned(),
        bilan: bilan(texte("objet").unwrap_or_default(), resultat, texte("detail")),
        // Le socle garde désormais les champs qu'il ne connaît pas (2.16.2) : une entrée de la v2 convertie n'en a pas.
        autres: serde_json::Map::new(),
    })
}

/// Copie un journal illisible dans `sauvegardes\`, et dit pourquoi au journal : le socle en commence un nouveau.
fn mettre_de_cote(dossier: &Dossier, chemin: &Path, quand: Date) {
    let note = match copier_a_cote(dossier, chemin, PREFIXE_ILLISIBLE, quand) {
        Ok(copie) => format!(
            "journal illisible, copié dans sauvegardes\\{}",
            copie.file_name().unwrap_or_default().to_string_lossy()
        ),
        Err(_) => "journal illisible, copie impossible".to_owned(),
    };
    consigner(dossier, "journal", &note);
}

/// Copie `chemin` dans `sauvegardes\`, sous `<prefixe>AAAAMMJJ-HHMMSS.json` (suivi de `-2`, `-3`… si ce nom existe).
/// Ne remplace jamais une copie déjà là.
fn copier_a_cote(dossier: &Dossier, chemin: &Path, prefixe: &str, quand: Date) -> io::Result<PathBuf> {
    let sauvegardes = dossier.sauvegardes();
    fs::create_dir_all(&sauvegardes)?;
    let horodatage = dates::horodatage(quand);
    let mut n = 1u32;
    loop {
        let suffixe = if n == 1 { String::new() } else { format!("-{n}") };
        let cible = sauvegardes.join(format!("{prefixe}{horodatage}{suffixe}.json"));
        match copier_sans_ecraser(chemin, &cible) {
            Ok(()) => return Ok(cible),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    /// Un journal tel que l'écrit la v2.4, la plus récente en premier.
    const JOURNAL_V2: &str = r#"[
 {"date": "2026-11-14T10:12:03", "action": "Modèle mis à la corbeille", "objet": "image/x.safetensors",
  "resultat": "ok"},
 {"date": "2026-11-14T09:00:00", "action": "Téléchargement", "objet": "flux.gguf", "resultat": "erreur",
  "detail": "connexion coupée", "inconnue": 7},
 "pas une entrée",
 {"date": "2026-11-13T08:00:00", "action": "Migration des réglages", "objet": "aria.yaml", "resultat": "ok"}
]"#;

    fn date() -> Date {
        datetime!(2026-11-22 15:04:05)
    }

    fn dossier() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        (temp, dossier)
    }

    fn copies(dossier: &Dossier, prefixe: &str) -> Vec<PathBuf> {
        let Ok(liste) = fs::read_dir(dossier.sauvegardes()) else {
            return Vec::new();
        };
        let mut trouvees: Vec<PathBuf> = liste
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(prefixe))
            })
            .collect();
        trouvees.sort();
        trouvees
    }

    #[test]
    fn le_bilan_dit_le_resultat_en_tete() {
        assert_eq!(bilan("flux.gguf", Resultat::Ok, None), "flux.gguf");
        assert_eq!(bilan("flux.gguf", Resultat::Ok, Some("  ")), "flux.gguf");
        assert_eq!(
            bilan("flux.gguf", Resultat::Erreur, Some("coupé")),
            "[erreur] flux.gguf — coupé"
        );
        assert_eq!(bilan("a", Resultat::Partiel, None), "[en partie] a");
        assert_eq!(bilan("", Resultat::Annule, Some("par toi")), "[annulé] par toi");
        assert_eq!(bilan("", Resultat::Ok, None), "fait");
        assert_eq!(bilan("", Resultat::Erreur, None), "[erreur]");
    }

    #[test]
    fn lire_bilan_est_l_inverse_de_bilan() {
        assert_eq!(
            lire_bilan("[erreur] flux.gguf — coupé"),
            (Resultat::Erreur, "flux.gguf — coupé")
        );
        assert_eq!(lire_bilan("[en partie] a"), (Resultat::Partiel, "a"));
        assert_eq!(lire_bilan("[annulé]"), (Resultat::Annule, ""));
        // Un bilan du socle, ou qui ressemble à un marqueur sans en être un, est « ok ».
        assert_eq!(
            lire_bilan("service non démarré"),
            (Resultat::Ok, "service non démarré")
        );
        assert_eq!(lire_bilan("[erreurs] x"), (Resultat::Ok, "[erreurs] x"));
        for resultat in [
            Resultat::Ok,
            Resultat::Erreur,
            Resultat::Partiel,
            Resultat::Annule,
        ] {
            assert_eq!(lire_bilan(&bilan("objet", resultat, Some("détail"))).0, resultat);
        }
    }

    #[test]
    fn noter_ajoute_a_la_fin_avec_le_genre_et_le_bilan() {
        let (_temp, dossier) = dossier();
        noter(&dossier, "Aria lancée", "premier", Resultat::Ok, None);
        noter(
            &dossier,
            "Téléchargement",
            "flux.gguf",
            Resultat::Erreur,
            Some("coupé"),
        );
        let ops = lire(&dossier);
        assert_eq!(ops.len(), 2);
        assert_eq!(
            (ops[0].genre.as_str(), ops[0].bilan.as_str()),
            ("Aria lancée", "premier")
        );
        assert_eq!(
            (ops[1].genre.as_str(), ops[1].bilan.as_str()),
            ("Téléchargement", "[erreur] flux.gguf — coupé")
        );
    }

    #[test]
    fn noter_convertit_d_abord_un_ancien_journal_au_lieu_de_l_ecraser() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        noter(&dossier, "Aria lancée", "premier", Resultat::Ok, None);
        let ops = lire(&dossier);
        let genres: Vec<&str> = ops.iter().map(|o| o.genre.as_str()).collect();
        // Les trois anciennes entrées, la note de conversion, puis l'opération notée.
        assert_eq!(
            genres,
            [
                "Migration des réglages",
                "Téléchargement",
                "Modèle mis à la corbeille",
                "journal",
                "Aria lancée"
            ]
        );
        assert_eq!(copies(&dossier, PREFIXE_AVANT_SOCLE).len(), 1);
    }

    #[test]
    fn un_journal_deja_converti_n_est_pas_reconverti_par_noter() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        noter(&dossier, "Premier", "", Resultat::Ok, None);
        noter(&dossier, "Second", "", Resultat::Ok, None);
        assert_eq!(copies(&dossier, PREFIXE_AVANT_SOCLE).len(), 1, "une seule copie");
        assert_eq!(
            lire(&dossier).iter().filter(|o| o.genre == "journal").count(),
            1,
            "une seule note"
        );
    }

    #[test]
    fn un_detail_trop_long_est_coupe() {
        let long = "é".repeat(DETAIL_MAX + 20);
        let texte = bilan("", Resultat::Ok, Some(&long));
        assert_eq!(texte.chars().count(), DETAIL_MAX);
    }

    #[test]
    fn l_ancien_journal_est_converti_sans_perte() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        assert_eq!(conversion.operations, 3, "l'entrée « pas une entrée » est passée");

        // La plus ancienne d'abord, puis la note de la conversion.
        let ops = lire(&dossier);
        let vu: Vec<(&str, &str, &str)> = ops
            .iter()
            .map(|o| (o.date.as_str(), o.genre.as_str(), o.bilan.as_str()))
            .collect();
        assert_eq!(
            vu[0],
            ("2026-11-13T08:00:00", "Migration des réglages", "aria.yaml")
        );
        assert_eq!(
            vu[1],
            (
                "2026-11-14T09:00:00",
                "Téléchargement",
                "[erreur] flux.gguf — connexion coupée"
            )
        );
        assert_eq!(
            vu[2],
            (
                "2026-11-14T10:12:03",
                "Modèle mis à la corbeille",
                "image/x.safetensors"
            )
        );
        assert_eq!(ops.len(), 4);
        assert_eq!(ops[3].genre, "journal");
        assert!(
            ops[3].bilan.contains("journal-avant-socle-20261122-150405.json"),
            "{}",
            ops[3].bilan
        );
    }

    #[test]
    fn l_original_est_copie_tel_quel_avant_la_conversion() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        let copie = conversion.copie.unwrap();
        assert_eq!(
            copie,
            dossier
                .sauvegardes()
                .join("journal-avant-socle-20261122-150405.json")
        );
        assert_eq!(
            fs::read_to_string(copie).unwrap(),
            JOURNAL_V2,
            "clé « inconnue » comprise"
        );
    }

    #[test]
    fn la_conversion_ne_se_fait_qu_une_fois() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        assert!(convertir_a(&dossier, date()).is_some());
        let apres = fs::read_to_string(dossier.journal()).unwrap();
        assert!(convertir_a(&dossier, date()).is_none());
        assert_eq!(fs::read_to_string(dossier.journal()).unwrap(), apres);
        assert_eq!(copies(&dossier, PREFIXE_AVANT_SOCLE).len(), 1);
    }

    #[test]
    fn une_copie_deja_la_n_est_jamais_remplacee() {
        let (_temp, dossier) = dossier();
        fs::create_dir_all(dossier.sauvegardes()).unwrap();
        let existante = dossier
            .sauvegardes()
            .join("journal-avant-socle-20261122-150405.json");
        fs::write(&existante, "à garder").unwrap();
        fs::write(dossier.journal(), JOURNAL_V2).unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        assert_eq!(fs::read_to_string(existante).unwrap(), "à garder");
        assert_eq!(
            conversion.copie.unwrap(),
            dossier
                .sauvegardes()
                .join("journal-avant-socle-20261122-150405-2.json")
        );
    }

    #[test]
    fn un_journal_au_format_du_socle_n_est_pas_touche() {
        let (_temp, dossier) = dossier();
        noter(&dossier, "Aria lancée", "", Resultat::Ok, None);
        let avant = fs::read_to_string(dossier.journal()).unwrap();
        assert!(convertir_a(&dossier, date()).is_none());
        assert_eq!(fs::read_to_string(dossier.journal()).unwrap(), avant);
        assert!(copies(&dossier, PREFIXE_AVANT_SOCLE).is_empty());
    }

    #[test]
    fn pas_de_journal_pas_de_conversion() {
        let (_temp, dossier) = dossier();
        assert!(convertir_a(&dossier, date()).is_none());
        assert!(!dossier.journal().exists());
    }

    #[test]
    fn un_journal_vide_ou_sans_ancienne_entree_est_laisse() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), "[]").unwrap();
        assert!(convertir_a(&dossier, date()).is_none());
        assert_eq!(fs::read_to_string(dossier.journal()).unwrap(), "[]");
    }

    #[test]
    fn un_journal_illisible_est_copie_puis_le_socle_recommence() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.journal(), "{ abîmé").unwrap();
        assert!(convertir_a(&dossier, date()).is_none());
        let copie = dossier
            .sauvegardes()
            .join("journal-illisible-20261122-150405.json");
        assert_eq!(fs::read_to_string(copie).unwrap(), "{ abîmé");
        let ops = lire(&dossier);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].genre, "journal");
        assert!(ops[0].bilan.contains("journal-illisible-20261122-150405.json"));
    }

    #[test]
    fn plus_de_500_operations_anciennes_gardent_les_plus_recentes() {
        let (_temp, dossier) = dossier();
        // L'ancien format : la plus récente en tête (objet 0), la plus ancienne en queue (objet 504).
        let entrees: Vec<Value> = (0..OPERATIONS_MAX + 5)
            .map(|n| serde_json::json!({"date": "d", "action": "Essai", "objet": n.to_string(), "resultat": "ok"}))
            .collect();
        fs::write(dossier.journal(), serde_json::to_string(&entrees).unwrap()).unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        assert_eq!(conversion.operations, OPERATIONS_MAX);
        let ops = lire(&dossier);
        assert_eq!(ops.len(), OPERATIONS_MAX);
        // La conversion garde les 500 plus récentes (objets 499 à 0), la note fait 501, et le socle borne à 500 : il
        // lâche la plus ancienne (499). Restent les objets 498 à 0, puis la note.
        assert_eq!(ops[0].bilan, "498");
        assert_eq!(ops[OPERATIONS_MAX - 2].bilan, "0");
        assert_eq!(ops[OPERATIONS_MAX - 1].genre, "journal");
    }

    #[test]
    fn un_dossier_impossible_ne_fait_pas_echouer() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("pas-un-dossier");
        fs::write(&fichier, "x").unwrap();
        let dossier = Dossier::a(fichier.join("dessous"));
        noter(&dossier, "Essai", "rien", Resultat::Ok, None);
        assert!(convertir_a(&dossier, date()).is_none());
    }
}
