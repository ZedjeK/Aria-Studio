//! Les réglages de l'appli, dans `reglages.json`. Jamais de secret ici : ils vont dans `secrets\`.
//!
//! Le fichier et son format sont ceux du socle (`aria-coeur`, décision 0007) : un numéro de format, les réglages
//! communs à toutes les applis (`fond`, `chercherMisesAJour`, `assistantVu`, `notifications`, `raccourcis`), et sous la
//! clé `appli` ceux de Studio, une section par sujet (`emplacements`, `llm`, `loras`, `workflows`, `installation`…).
//!
//! [`Reglages`] reste la vue que le cœur et l'interface s'échangent, avec ses noms de champs :
//!
//! - `fond`, `chercherMisesAJour` et `notifications.active` sont ceux du socle ;
//! - `installation.proposee` et `notifications.son` sont des réglages de Studio, sous `appli` ;
//! - [`section`] et [`modifier_section`] lisent et écrivent les autres sections, sous `appli`.
//!
//! Avant ce format, le fichier avait celui de la version 2, une section par sujet au premier niveau : le socle ne le
//! lit pas, et il en perdrait les sections à sa première écriture. [`convertir_l_ancien_format`] le convertit donc une
//! seule fois, après avoir copié l'original dans `sauvegardes\reglages-avant-socle-AAAAMMJJ-HHMMSS.json`. **Lire ne
//! convertit jamais, et n'écrit jamais** : [`section`] et [`Reglages::charger`] lisent aussi bien l'ancien format que le
//! nouveau, parce que l'essai de la v3 lit sans y toucher les réglages d'une v2 installée. Écrire (par
//! [`Reglages::enregistrer`] ou [`modifier_section`]) convertit d'abord.
//!
//! Avant chaque écriture qui change quelque chose, le fichier est copié dans
//! `sauvegardes\reglages-AAAAMMJJ-HHMMSS-micro.json`, et seules les [`SAUVEGARDES_GARDEES`] dernières copies restent
//! (le socle, lui, ne supprime rien). Le journal dit quels réglages ont changé (celui du socle).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, TimeDelta};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::journal::{self, Resultat};
use crate::sauvegardes::copier_sans_ecraser;
use crate::{Dossier, Erreur, donnees};

pub use aria_coeur::{ReglagesFond, Vitesse};

/// Les réglages du socle, dont cette vue est faite.
type ReglagesSocle = aria_coeur::Reglages;

/// Un objet JSON : le fichier lui-même, une section.
type Objet = Map<String, Value>;

/// Combien de sauvegardes de `reglages.json` restent dans `sauvegardes\` (comme en v2).
pub const SAUVEGARDES_GARDEES: usize = 20;

const SECTION_INSTALLATION: &str = "installation";
const CLE_PROPOSEE: &str = "proposee";
const SECTION_NOTIFICATIONS: &str = "notifications";
const CLE_SON: &str = "son";
const PREFIXE_SAUVEGARDE: &str = "reglages-";
const PREFIXE_AVANT_SOCLE: &str = "reglages-avant-socle-";

/// Les clés que le socle lit au premier niveau du fichier ; toute autre est une section d'une ancienne version.
const CLES_DU_SOCLE: [&str; 7] = [
    "format",
    "fond",
    "chercherMisesAJour",
    "assistantVu",
    "notifications",
    "raccourcis",
    "appli",
];

/// Les notifications Windows de fin de rendu : `notifications.active` (celle du socle) et `notifications.son`
/// (sous `appli`), comme en v2, qui les a cochées toutes les deux par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesNotifications {
    /// Prévenir quand une image, une retouche, un clip, une séquence ou un casting se termine.
    pub active: bool,
    /// Avec le son de Windows ; décoché, la notification est silencieuse.
    pub son: bool,
}

impl Default for ReglagesNotifications {
    fn default() -> Self {
        Self {
            active: true,
            son: true,
        }
    }
}

/// Les réglages que cette version sait gérer. Ce type est aussi celui qu'échangent le cœur et l'interface : ses
/// noms de champs sont ceux de l'interface, pas ceux du fichier (voir le haut du module).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    /// Fond animé ; absent du fichier, c'est celui par défaut.
    pub fond: ReglagesFond,

    /// Proposer de s'installer quand l'exe est lancé hors de `programme\` (zip décompressé). Décoché par « Ne plus
    /// me proposer » ; se recoche dans les réglages. Dans le fichier : `appli.installation.proposee`.
    #[serde(rename = "proposerInstallation")]
    pub proposer_installation: bool,

    /// Chercher une nouvelle version au lancement : une requête vers l'API GitHub. Décoché : plus aucune connexion
    /// pour ça. Dans le fichier : `chercherMisesAJour`.
    #[serde(rename = "chercherMisesAJour")]
    pub chercher_mises_a_jour: bool,

    /// Notifications Windows de fin de rendu ; absentes du fichier, ce sont celles par défaut.
    pub notifications: ReglagesNotifications,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            fond: ReglagesFond::default(),
            proposer_installation: true,
            chercher_mises_a_jour: true,
            notifications: ReglagesNotifications::default(),
        }
    }
}

impl Reglages {
    /// Valeurs ramenées dans leurs bornes.
    #[must_use]
    pub fn assaini(self) -> Self {
        Self {
            fond: self.fond.assaini(),
            ..self
        }
    }

    /// Réglages lus dans le texte d'un `reglages.json`, de l'ancien format ou du nouveau ; ceux par défaut s'il est
    /// illisible.
    pub fn depuis_json(texte: &str) -> Self {
        match serde_json::from_str::<Value>(texte) {
            Ok(Value::Object(objet)) => Self::depuis_objet(&objet),
            _ => Self::default(),
        }
    }

    /// Réglages lus dans le fichier : un champ absent ou d'un mauvais type prend sa valeur par défaut. Lit l'ancien
    /// format comme le nouveau, sans rien écrire.
    fn depuis_objet(objet: &Objet) -> Self {
        let valeur = if est_au_format_du_socle(objet) {
            Value::Object(objet.clone())
        } else {
            Value::Object(vers_le_format_du_socle(objet).0)
        };
        Self::depuis_socle(&ReglagesSocle::depuis_valeur(&valeur).reglages)
    }

    fn depuis_socle(socle: &ReglagesSocle) -> Self {
        let defaut = Self::default();
        Self {
            fond: socle.fond,
            proposer_installation: booleen(&socle.appli, SECTION_INSTALLATION, CLE_PROPOSEE)
                .unwrap_or(defaut.proposer_installation),
            chercher_mises_a_jour: socle.chercher_mises_a_jour,
            notifications: ReglagesNotifications {
                active: socle.notifications,
                son: booleen(&socle.appli, SECTION_NOTIFICATIONS, CLE_SON)
                    .unwrap_or(defaut.notifications.son),
            },
        }
        .assaini()
    }

    /// Verse ces réglages, assainis, dans ceux du socle, sans toucher au reste de `appli`.
    fn verser_dans(&self, socle: &mut ReglagesSocle) {
        let propre = self.clone().assaini();
        socle.fond = propre.fond;
        socle.chercher_mises_a_jour = propre.chercher_mises_a_jour;
        socle.notifications = propre.notifications.active;
        poser(
            &mut socle.appli,
            SECTION_INSTALLATION,
            CLE_PROPOSEE,
            propre.proposer_installation,
        );
        poser(
            &mut socle.appli,
            SECTION_NOTIFICATIONS,
            CLE_SON,
            propre.notifications.son,
        );
    }

    /// Réglages enregistrés ; ceux par défaut si le fichier est absent ou illisible. Ne modifie rien.
    pub fn charger(dossier: &Dossier) -> Self {
        lire_objet(&dossier.reglages()).map_or_else(Self::default, |objet| Self::depuis_objet(&objet))
    }

    /// Enregistre les réglages, assainis, en gardant tout le reste du fichier. Rien n'est écrit si rien ne change ;
    /// sinon l'ancien fichier est sauvegardé d'abord, et le nouveau n'est jamais laissé à moitié écrit.
    ///
    /// # Errors
    /// [`Erreur::Fichier`] si la lecture, la sauvegarde ou l'écriture échoue ; l'ancien fichier reste alors intact.
    pub fn enregistrer(&self, dossier: &Dossier) -> Result<(), Erreur> {
        ecrire(dossier, |socle| self.verser_dans(socle))
    }
}

/// Modifie les réglages du socle, avec les garanties de [`Reglages::enregistrer`] : un fichier de l'ancien format est
/// converti d'abord, rien n'est écrit si rien ne change, sinon une sauvegarde est faite, puis le socle écrit sans
/// jamais laisser un fichier à moitié écrit, et note ce qui a changé au journal.
fn ecrire(dossier: &Dossier, modification: impl FnOnce(&mut ReglagesSocle)) -> Result<(), Erreur> {
    let chemin = dossier.reglages();
    convertir_l_ancien_format(dossier);
    let lecture = ReglagesSocle::lire(dossier);
    let mut socle = lecture.reglages;
    let avant = socle.vers_json();
    modification(&mut socle);
    let apres = socle.vers_json();
    // Un fichier qui ne se relit pas tel quel (illisible, champ abîmé) est réécrit même si les valeurs lues ne
    // changent pas : le socle le copie d'abord.
    if chemin.is_file() && lecture.intacte && matches!((&avant, &apres), (Ok(a), Ok(b)) if a == b) {
        return Ok(());
    }
    if chemin.is_file() {
        sauvegarder(dossier, &chemin, Local::now())?;
    }
    socle.enregistrer(dossier)
}

/// Modifie une section de `reglages.json` que [`Reglages`] ne gère pas (`workflows`…), rangée sous `appli`, avec les
/// mêmes garanties que [`Reglages::enregistrer`]. Une section qui n'est pas un objet repart vide ; une section vidée
/// est retirée.
///
/// # Errors
/// [`Erreur::Fichier`] si la lecture, la sauvegarde ou l'écriture échoue ; l'ancien fichier reste alors intact.
pub fn modifier_section(
    dossier: &Dossier,
    nom: &str,
    modification: impl FnOnce(&mut Objet),
) -> Result<(), Erreur> {
    ecrire(dossier, |socle| {
        let mut section = match socle.appli.remove(nom) {
            Some(Value::Object(section)) => section,
            _ => Objet::new(),
        };
        modification(&mut section);
        if !section.is_empty() {
            socle.appli.insert(nom.to_owned(), Value::Object(section));
        }
    })
}

/// Une section de `reglages.json`, telle qu'elle est dans le fichier : pour les réglages que [`Reglages`] ne gère
/// pas (emplacements, favoris…). Lit l'ancien format comme le nouveau, sans rien écrire. Rien si le fichier est
/// absent ou illisible, ou si la section n'est pas un objet.
pub fn section(dossier: &Dossier, nom: &str) -> Option<Objet> {
    let objet = lire_objet(&dossier.reglages())?;
    let ou_est_elle = if est_au_format_du_socle(&objet) {
        match objet.get("appli") {
            Some(Value::Object(appli)) => appli.clone(),
            _ => return None,
        }
    } else {
        objet
    };
    match ou_est_elle.get(nom) {
        Some(Value::Object(section)) => Some(section.clone()),
        _ => None,
    }
}

/// Le fichier est-il au format du socle ? Il porte alors son numéro de format.
fn est_au_format_du_socle(objet: &Objet) -> bool {
    objet.get("format").is_some_and(Value::is_u64)
}

/// Les réglages de l'ancien format, rangés comme les attend le socle, sans rien écrire. Renvoie aussi le nombre de
/// sections passées sous `appli`.
///
/// - `fond` reste au premier niveau ; `mises_a_jour.active` devient `chercherMisesAJour`, et `notifications.active`
///   devient `notifications` (un booléen) ;
/// - `assistant.termine` pose aussi `assistantVu` ;
/// - toutes les autres sections, et les autres clés de celles ci-dessus, passent sous `appli` telles quelles.
fn vers_le_format_du_socle(ancien: &Objet) -> (Objet, usize) {
    let mut racine = Objet::new();
    racine.insert("format".to_owned(), Value::from(aria_coeur::reglages::FORMAT));
    let mut appli = Objet::new();
    for (cle, valeur) in ancien {
        match (cle.as_str(), valeur) {
            ("fond", valeur) => {
                racine.insert(cle.clone(), valeur.clone());
            }
            ("mises_a_jour", Value::Object(section)) => {
                if let Some(actif) = section.get("active").and_then(Value::as_bool) {
                    racine.insert("chercherMisesAJour".to_owned(), Value::Bool(actif));
                }
                garder_le_reste(&mut appli, cle, section, "active");
            }
            ("notifications", Value::Object(section)) => {
                if let Some(active) = section.get("active").and_then(Value::as_bool) {
                    racine.insert("notifications".to_owned(), Value::Bool(active));
                }
                garder_le_reste(&mut appli, cle, section, "active");
            }
            ("assistant", Value::Object(section)) => {
                // Studio écrit `termine` en date (« 2026-11-16T10:00:00 ») : l'assistant est fini dès qu'elle est là.
                let vu = match section.get("termine") {
                    Some(Value::Bool(termine)) => Some(*termine),
                    Some(Value::String(date)) => Some(!date.trim().is_empty()),
                    _ => None,
                };
                if let Some(vu) = vu {
                    racine.insert("assistantVu".to_owned(), Value::Bool(vu));
                }
                appli.insert(cle.clone(), valeur.clone());
            }
            _ => {
                appli.insert(cle.clone(), valeur.clone());
            }
        }
    }
    let deplacees = appli.len();
    racine.insert("appli".to_owned(), Value::Object(appli));
    (racine, deplacees)
}

/// Passe sous `appli` une section de l'ancien format sans la clé que le socle a reprise, si elle a d'autres clés.
fn garder_le_reste(appli: &mut Objet, nom: &str, section: &Objet, reprise: &str) {
    let mut reste = section.clone();
    reste.remove(reprise);
    if !reste.is_empty() {
        appli.insert(nom.to_owned(), Value::Object(reste));
    }
}

/// Ce que la conversion de l'ancien `reglages.json` a fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// Les sections passées sous `appli`.
    pub sections: usize,
    /// La copie de l'ancien fichier, dans `sauvegardes\` ; `None` si elle n'a pas pu se faire.
    pub copie: Option<PathBuf>,
}

/// Convertit `reglages.json` de l'ancien format à celui du socle, une seule fois : à appeler au lancement sur le
/// dossier de données **de l'appli**, jamais sur celui d'une v2 que l'essai ne fait que lire. Sans rien à convertir
/// (fichier absent, illisible, déjà au format du socle, ou sans autre section que celles que le socle connaît), ne
/// fait rien et renvoie `None` : un fichier illisible est copié puis remplacé par le socle à sa première écriture.
///
/// L'opération est notée au journal. Si la copie de l'original échoue, la conversion se fait quand même : toutes les
/// sections sont gardées sous `appli`, et la note le dit.
pub fn convertir_l_ancien_format(dossier: &Dossier) -> Option<Conversion> {
    convertir_a(dossier, Local::now())
}

fn convertir_a(dossier: &Dossier, quand: DateTime<Local>) -> Option<Conversion> {
    let chemin = dossier.reglages();
    let ancien = lire_objet(&chemin)?;
    if est_au_format_du_socle(&ancien) || !a_une_ancienne_section(&ancien) {
        return None;
    }
    let copie = copier_avant_conversion(dossier, &chemin, quand).ok();
    let (converti, sections) = vers_le_format_du_socle(&ancien);
    let texte = serde_json::to_string_pretty(&Value::Object(converti)).ok()?;
    donnees::ecrire_entier(&chemin, texte.as_bytes()).ok()?;
    let note = match copie.as_deref().and_then(Path::file_name) {
        Some(nom) => format!(
            "converti au format du socle : {sections} sections sous « appli », copie de l'original dans sauvegardes\\{}",
            nom.to_string_lossy()
        ),
        None => format!(
            "converti au format du socle : {sections} sections sous « appli », sans copie de l'original (la copie a échoué)"
        ),
    };
    journal::noter(dossier, "Réglages", "", Resultat::Ok, Some(&note));
    Some(Conversion { sections, copie })
}

/// Y a-t-il à convertir ? Une clé que le socle ne connaît pas, ou une section `notifications` qui n'est pas un booléen.
fn a_une_ancienne_section(objet: &Objet) -> bool {
    objet.iter().any(|(cle, valeur)| {
        !CLES_DU_SOCLE.contains(&cle.as_str()) || (cle == "notifications" && !valeur.is_boolean())
    })
}

/// Copie l'original dans `sauvegardes\reglages-avant-socle-AAAAMMJJ-HHMMSS.json` (suivi de `-2`, `-3`… si ce nom existe).
/// Ne remplace jamais une copie déjà là. Ce nom n'est pas celui des sauvegardes courantes : [`elaguer`] n'y touche pas.
fn copier_avant_conversion(
    dossier: &Dossier,
    chemin: &Path,
    quand: DateTime<Local>,
) -> std::io::Result<PathBuf> {
    let destination = dossier.sauvegardes();
    fs::create_dir_all(&destination)?;
    let horodatage = quand.format("%Y%m%d-%H%M%S");
    let mut n = 1u32;
    loop {
        let suffixe = if n == 1 { String::new() } else { format!("-{n}") };
        let cible = destination.join(format!("{PREFIXE_AVANT_SOCLE}{horodatage}{suffixe}.json"));
        match copier_sans_ecraser(chemin, &cible) {
            Ok(()) => return Ok(cible),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Le contenu de `reglages.json` s'il se lit comme un objet JSON ; rien s'il est absent, illisible, ou n'est pas un
/// objet. Un BOM en tête (un éditeur de Windows le pose) est ignoré.
fn lire_objet(chemin: &Path) -> Option<Objet> {
    let texte = fs::read_to_string(chemin).ok()?;
    match serde_json::from_str::<Value>(texte.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(objet)) => Some(objet),
        _ => None,
    }
}

/// Un booléen rangé dans une section ; rien s'il manque ou n'est pas un booléen.
fn booleen(appli: &Objet, section: &str, cle: &str) -> Option<bool> {
    appli.get(section)?.get(cle)?.as_bool()
}

/// Pose un booléen dans une section de `appli`, en gardant ses autres clés. Une section qui n'est pas un objet est
/// remplacée.
fn poser(appli: &mut Objet, section: &str, cle: &str, valeur: bool) {
    let entree = appli
        .entry(section)
        .or_insert_with(|| Value::Object(Objet::new()));
    if !entree.is_object() {
        *entree = Value::Object(Objet::new());
    }
    if let Value::Object(objet) = entree {
        objet.insert(cle.to_owned(), Value::Bool(valeur));
    }
}

/// Copie `reglages.json` dans `sauvegardes\reglages-AAAAMMJJ-HHMMSS-micro.json`, puis ne garde que les
/// [`SAUVEGARDES_GARDEES`] dernières copies.
fn sauvegarder(dossier: &Dossier, chemin: &Path, quand: DateTime<Local>) -> Result<PathBuf, Erreur> {
    let destination = dossier.sauvegardes();
    fs::create_dir_all(&destination).map_err(|e| crate::erreur_fichier("création de", &destination, e))?;
    let mut quand = quand;
    loop {
        let cible = destination.join(format!(
            "{PREFIXE_SAUVEGARDE}{}.json",
            quand.format("%Y%m%d-%H%M%S-%6f")
        ));
        match copier_sans_ecraser(chemin, &cible) {
            Ok(()) => {
                elaguer(&destination);
                return Ok(cible);
            }
            // Deux sauvegardes dans la même microseconde : la suivante prend la microseconde d'après.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => quand += TimeDelta::microseconds(1),
            Err(e) => return Err(crate::erreur_fichier("sauvegarde vers", cible, e)),
        }
    }
}

/// Efface les sauvegardes de `reglages.json` au-delà des [`SAUVEGARDES_GARDEES`] plus récentes. Seules les copies
/// au nom `reglages-AAAAMMJJ-HHMMSS-micro.json` sont comptées : rien d'autre dans `sauvegardes\` n'est touché.
fn elaguer(destination: &Path) {
    let Ok(entrees) = fs::read_dir(destination) else {
        return;
    };
    let mut noms: Vec<String> = entrees
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|nom| est_sauvegarde(nom))
        .collect();
    // Le nom porte la date à la microseconde : l'ordre alphabétique est l'ordre chronologique.
    noms.sort_unstable();
    for nom in noms.iter().rev().skip(SAUVEGARDES_GARDEES) {
        // Une copie qui ne s'efface pas reste : le ménage reprend à la prochaine sauvegarde.
        let _ = fs::remove_file(destination.join(nom));
    }
}

/// `reglages-AAAAMMJJ-HHMMSS-micro.json`, le nom que donnent la v2 et cette version à une sauvegarde.
fn est_sauvegarde(nom: &str) -> bool {
    let Some(milieu) = nom
        .strip_prefix(PREFIXE_SAUVEGARDE)
        .and_then(|n| n.strip_suffix(".json"))
    else {
        return false;
    };
    let morceaux: Vec<&str> = milieu.split('-').collect();
    match morceaux.as_slice() {
        [jour, heure, micro] => chiffres(jour, 8) && chiffres(heure, 6) && chiffres(micro, 6),
        _ => false,
    }
}

fn chiffres(texte: &str, longueur: usize) -> bool {
    texte.len() == longueur && texte.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un reglages.json tel que l'écrit la v2.4 : les sections que cette version gère, et les autres.
    const FICHIER_V2: &str = r#"{
    "migration": {"date": "2026-11-13T10:00:00", "depuis": ["aria.yaml"]},
    "emplacements": {"modeles": "D:\\IA\\modèles"},
    "favoris": {"generation": {"texte_vers_image": "krea2_turbo"}},
    "assistant": {"termine": true, "licences": ["flux"]},
    "installation": {"proposee": false, "autre": 1},
    "fond": {"actif": true, "vitesse": "rapide", "minimum": 3, "maximum": 9},
    "notifications": {"active": true, "son": false},
    "mises_a_jour": {"active": false},
    "loras": {"style.safetensors": {"declencheurs": "néon", "force": 0.8}},
    "llm": {"qwen.gguf": {"temperature": 0.7, "contexte": 8192}},
    "workflows": {"krea2_turbo": {"etapes": 8}},
    "securite": {"sensibles": ["mot"], "temoins": [{"texte": "essai", "attendu": "bloque"}]}
}"#;

    fn date() -> DateTime<Local> {
        use chrono::TimeZone;
        Local.with_ymd_and_hms(2026, 11, 22, 15, 4, 5).unwrap()
    }

    fn dossier_avec(texte: &str) -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::write(dossier.reglages(), texte).unwrap();
        (temp, dossier)
    }

    fn fichier(dossier: &Dossier) -> Value {
        serde_json::from_str(&fs::read_to_string(dossier.reglages()).unwrap()).unwrap()
    }

    fn sauvegardes(dossier: &Dossier) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(dossier.sauvegardes())
            .map(|entrees| {
                entrees
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        noms.sort();
        noms
    }

    #[test]
    fn un_fichier_absent_donne_les_reglages_par_defaut() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(Reglages::charger(&Dossier::a(temp.path())), Reglages::default());
    }

    #[test]
    fn un_fichier_illisible_donne_les_reglages_par_defaut() {
        assert_eq!(Reglages::depuis_json("{ pas du json"), Reglages::default());
        assert_eq!(Reglages::depuis_json("[]"), Reglages::default());
        let (_temp, dossier) = dossier_avec("{ pas du json");
        assert_eq!(Reglages::charger(&dossier), Reglages::default());
    }

    #[test]
    fn enregistrer_puis_charger_rend_les_memes_reglages() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let reglages = Reglages {
            fond: ReglagesFond {
                actif: false,
                vitesse: Vitesse::Rapide,
                minimum: 3,
                maximum: 9,
            },
            proposer_installation: false,
            chercher_mises_a_jour: false,
            notifications: ReglagesNotifications {
                active: false,
                son: false,
            },
        };
        reglages.enregistrer(&dossier).unwrap();
        assert_eq!(Reglages::charger(&dossier), reglages);
    }

    #[test]
    fn le_fichier_ecrit_est_au_format_du_socle() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        Reglages::default().enregistrer(&dossier).unwrap();
        let v = fichier(&dossier);
        assert_eq!(v["format"], Value::from(aria_coeur::reglages::FORMAT));
        assert_eq!(v["chercherMisesAJour"], Value::Bool(true));
        assert_eq!(v["notifications"], Value::Bool(true));
        assert_eq!(v["fond"]["vitesse"], Value::from("normale"));
        assert_eq!(v["appli"][SECTION_INSTALLATION][CLE_PROPOSEE], Value::Bool(true));
        assert_eq!(v["appli"][SECTION_NOTIFICATIONS][CLE_SON], Value::Bool(true));
        assert!(
            v.get("installation").is_none(),
            "plus de section au premier niveau"
        );
        assert!(v.get("mises_a_jour").is_none());
        // Et le socle le relit tel quel, sans rien y perdre.
        assert!(ReglagesSocle::lire(&dossier).intacte);
    }

    #[test]
    fn les_reglages_de_la_v2_sont_lus_sans_rien_ecrire() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let r = Reglages::charger(&dossier);
        assert!(!r.proposer_installation);
        assert!(!r.chercher_mises_a_jour);
        // La v2 a écrit `"notifications": {"active": true, "son": false}`.
        assert_eq!(
            r.notifications,
            ReglagesNotifications {
                active: true,
                son: false,
            }
        );
        assert_eq!(
            r.fond,
            ReglagesFond {
                actif: true,
                vitesse: Vitesse::Rapide,
                minimum: 3,
                maximum: 9,
            }
        );
        // Lire n'écrit jamais : une v2 installée lue par l'essai reste telle quelle.
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), FICHIER_V2);
        assert!(sauvegardes(&dossier).is_empty());
        assert!(journal::lire(&dossier).is_empty());
    }

    #[test]
    fn section_lit_l_ancien_format_comme_le_nouveau_sans_rien_ecrire() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        assert_eq!(
            section(&dossier, "emplacements").unwrap()["modeles"],
            Value::from("D:\\IA\\modèles")
        );
        assert!(section(&dossier, "absente").is_none());
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), FICHIER_V2);

        convertir_a(&dossier, date()).unwrap();
        assert_eq!(
            section(&dossier, "emplacements").unwrap()["modeles"],
            Value::from("D:\\IA\\modèles")
        );
        assert!(section(&dossier, "absente").is_none());
    }

    #[test]
    fn la_conversion_range_les_sections_sous_appli_sans_rien_perdre() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let avant: Value = serde_json::from_str(FICHIER_V2).unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        let apres = fichier(&dossier);

        // Au premier niveau : le socle seulement.
        let mut cles: Vec<&String> = apres.as_object().unwrap().keys().collect();
        cles.sort();
        assert_eq!(
            cles,
            [
                "appli",
                "assistantVu",
                "chercherMisesAJour",
                "fond",
                "format",
                "notifications"
            ]
        );
        assert_eq!(apres["fond"], avant["fond"]);
        assert_eq!(
            apres["chercherMisesAJour"],
            Value::Bool(false),
            "mises_a_jour.active"
        );
        assert_eq!(apres["notifications"], Value::Bool(true), "notifications.active");
        assert_eq!(apres["assistantVu"], Value::Bool(true), "assistant.termine");

        // Sous `appli` : tout le reste, tel quel ; et ce que le socle a repris n'y est plus qu'avec ses autres clés.
        for section in [
            "migration",
            "emplacements",
            "favoris",
            "assistant",
            "installation",
            "loras",
            "llm",
            "workflows",
            "securite",
        ] {
            assert_eq!(apres["appli"][section], avant[section], "section {section}");
        }
        assert_eq!(apres["appli"]["notifications"], serde_json::json!({"son": false}));
        assert!(
            apres["appli"].get("mises_a_jour").is_none(),
            "rien d'autre que `active`"
        );
        assert_eq!(conversion.sections, 10);
    }

    #[test]
    fn un_assistant_termine_a_une_date_pose_assistant_vu() {
        // Studio écrit `assistant.termine` en date ; la date seule dit que l'assistant est fini.
        let (_temp, dossier) =
            dossier_avec(r#"{"assistant": {"termine": "2026-11-16T10:00:00", "packs": ["images"]}}"#);
        convertir_a(&dossier, date()).unwrap();
        let v = fichier(&dossier);
        assert_eq!(v["assistantVu"], Value::Bool(true));
        assert_eq!(
            v["appli"]["assistant"]["termine"],
            Value::from("2026-11-16T10:00:00"),
            "gardé tel quel"
        );
        // Sans date, ou vide : pas de `assistantVu`, ou faux.
        let (_t, d2) = dossier_avec(r#"{"assistant": {"packs": []}}"#);
        convertir_a(&d2, date()).unwrap();
        assert!(fichier(&d2).get("assistantVu").is_none());
        let (_t, d3) = dossier_avec(r#"{"assistant": {"termine": "  "}}"#);
        convertir_a(&d3, date()).unwrap();
        assert_eq!(fichier(&d3)["assistantVu"], Value::Bool(false));
    }

    #[test]
    fn le_fichier_converti_se_relit_intact_et_donne_les_memes_reglages() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let avant = Reglages::charger(&dossier);
        convertir_a(&dossier, date()).unwrap();
        assert!(
            ReglagesSocle::lire(&dossier).intacte,
            "le socle ne perd rien en le relisant"
        );
        assert_eq!(Reglages::charger(&dossier), avant);
    }

    #[test]
    fn la_conversion_copie_l_original_et_le_note_au_journal() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let conversion = convertir_a(&dossier, date()).unwrap();
        let copie = dossier
            .sauvegardes()
            .join("reglages-avant-socle-20261122-150405.json");
        assert_eq!(conversion.copie.as_deref(), Some(copie.as_path()));
        assert_eq!(fs::read_to_string(copie).unwrap(), FICHIER_V2);
        let ops = journal::lire(&dossier);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].genre, "Réglages");
        assert!(
            ops[0].bilan.contains("reglages-avant-socle-20261122-150405.json"),
            "{}",
            ops[0].bilan
        );
    }

    #[test]
    fn la_conversion_ne_se_fait_qu_une_fois() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        assert!(convertir_a(&dossier, date()).is_some());
        let apres = fs::read_to_string(dossier.reglages()).unwrap();
        assert!(convertir_a(&dossier, date()).is_none());
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), apres);
        assert_eq!(sauvegardes(&dossier).len(), 1);
    }

    #[test]
    fn une_copie_deja_la_n_est_jamais_remplacee() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        fs::create_dir_all(dossier.sauvegardes()).unwrap();
        let existante = dossier
            .sauvegardes()
            .join("reglages-avant-socle-20261122-150405.json");
        fs::write(&existante, "à garder").unwrap();
        let conversion = convertir_a(&dossier, date()).unwrap();
        assert_eq!(fs::read_to_string(existante).unwrap(), "à garder");
        assert_eq!(
            conversion.copie.unwrap(),
            dossier
                .sauvegardes()
                .join("reglages-avant-socle-20261122-150405-2.json")
        );
    }

    #[test]
    fn rien_a_convertir_dans_un_fichier_du_socle_absent_illisible_ou_sans_ancienne_section() {
        let temp = tempfile::tempdir().unwrap();
        assert!(convertir_a(&Dossier::a(temp.path()), date()).is_none(), "absent");
        for texte in ["{ pas du json", "[]", "{}", r#"{"fond": {"actif": false}}"#] {
            let (_t, dossier) = dossier_avec(texte);
            assert!(convertir_a(&dossier, date()).is_none(), "{texte}");
            assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), texte);
        }
        let (_t, dossier) = dossier_avec(r#"{"format": 1, "appli": {"llm": {}}}"#);
        assert!(convertir_a(&dossier, date()).is_none(), "déjà au format du socle");
    }

    #[test]
    fn une_section_notifications_en_objet_se_convertit() {
        // Sans autre section : l'objet `notifications` de la v2 seul suffit à convertir.
        let (_temp, dossier) = dossier_avec(r#"{"notifications": {"active": false, "son": true}}"#);
        assert!(convertir_a(&dossier, date()).is_some());
        let v = fichier(&dossier);
        assert_eq!(v["notifications"], Value::Bool(false));
        assert_eq!(v["appli"]["notifications"], serde_json::json!({"son": true}));
    }

    #[test]
    fn enregistrer_convertit_d_abord_puis_garde_toutes_les_sections() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let avant: Value = serde_json::from_str(FICHIER_V2).unwrap();
        let reglages = Reglages {
            proposer_installation: true,
            chercher_mises_a_jour: true,
            ..Reglages::charger(&dossier)
        };
        reglages.enregistrer(&dossier).unwrap();
        let apres = fichier(&dossier);
        for section in [
            "migration",
            "emplacements",
            "favoris",
            "assistant",
            "loras",
            "llm",
            "workflows",
            "securite",
        ] {
            assert_eq!(apres["appli"][section], avant[section], "section {section}");
        }
        assert_eq!(apres["appli"]["installation"]["proposee"], Value::Bool(true));
        assert_eq!(apres["appli"]["installation"]["autre"], Value::from(1));
        assert_eq!(apres["chercherMisesAJour"], Value::Bool(true));
        assert_eq!(apres["fond"], avant["fond"]);
        assert_eq!(Reglages::charger(&dossier), reglages);
    }

    #[test]
    fn une_sauvegarde_est_faite_avant_d_ecrire() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        let reglages = Reglages {
            chercher_mises_a_jour: true,
            ..Reglages::charger(&dossier)
        };
        reglages.enregistrer(&dossier).unwrap();
        let noms = sauvegardes(&dossier);
        // L'original de la v2 (conversion), puis le fichier converti (sauvegarde courante).
        assert_eq!(noms.len(), 2, "{noms:?}");
        assert!(
            noms.iter().any(|n| n.starts_with(PREFIXE_AVANT_SOCLE)),
            "{noms:?}"
        );
        let courante = noms.iter().find(|n| est_sauvegarde(n)).unwrap();
        let copie: Value =
            serde_json::from_str(&fs::read_to_string(dossier.sauvegardes().join(courante)).unwrap()).unwrap();
        assert!(est_au_format_du_socle(copie.as_object().unwrap()));
        assert_eq!(
            copie["chercherMisesAJour"],
            Value::Bool(false),
            "l'état d'avant le changement"
        );
    }

    #[test]
    fn rien_n_est_ecrit_si_rien_ne_change() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let reglages = Reglages {
            chercher_mises_a_jour: false,
            ..Reglages::default()
        };
        reglages.enregistrer(&dossier).unwrap();
        let ecrit = fs::read_to_string(dossier.reglages()).unwrap();
        let avant = sauvegardes(&dossier).len();
        let ops = journal::lire(&dossier).len();
        reglages.enregistrer(&dossier).unwrap();
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), ecrit);
        assert_eq!(sauvegardes(&dossier).len(), avant, "pas de sauvegarde de plus");
        assert_eq!(journal::lire(&dossier).len(), ops, "rien de noté de plus");
    }

    #[test]
    fn un_changement_est_note_au_journal_par_le_socle() {
        let (_temp, dossier) = dossier_avec(FICHIER_V2);
        convertir_a(&dossier, date()).unwrap();
        let notes = journal::lire(&dossier).len();
        let reglages = Reglages {
            chercher_mises_a_jour: true,
            ..Reglages::charger(&dossier)
        };
        reglages.enregistrer(&dossier).unwrap();
        let ops = journal::lire(&dossier);
        assert_eq!(ops.len(), notes + 1);
        let derniere = ops.last().unwrap();
        assert_eq!(derniere.genre, "réglages");
        assert!(
            derniere.bilan.contains("chercherMisesAJour"),
            "{}",
            derniere.bilan
        );
    }

    #[test]
    fn un_fichier_illisible_est_copie_avant_d_etre_reecrit() {
        let (_temp, dossier) = dossier_avec("{ pas du json");
        Reglages::default().enregistrer(&dossier).unwrap();
        let noms = sauvegardes(&dossier);
        assert!(!noms.is_empty(), "une copie est gardée : {noms:?}");
        assert!(
            noms.iter().any(
                |n| fs::read_to_string(dossier.sauvegardes().join(n)).is_ok_and(|t| t == "{ pas du json")
            ),
            "{noms:?}"
        );
        assert_eq!(Reglages::charger(&dossier), Reglages::default());
        assert!(fichier(&dossier).is_object());
    }

    #[test]
    fn seules_les_vingt_dernieres_sauvegardes_restent() {
        let temp = tempfile::tempdir().unwrap();
        let destination = temp.path();
        for i in 0..25 {
            fs::write(
                destination.join(format!("reglages-20261101-1000{i:02}-000000.json")),
                "{}",
            )
            .unwrap();
        }
        fs::write(destination.join("reglages-avant-socle-20261101-100000.json"), "x").unwrap();
        fs::write(destination.join("2026-11-21_19-05-00_journal.json"), "[]").unwrap();
        elaguer(destination);
        let mut restes: Vec<String> = fs::read_dir(destination)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        restes.sort();
        let gardees: Vec<&String> = restes.iter().filter(|n| est_sauvegarde(n)).collect();
        assert_eq!(gardees.len(), SAUVEGARDES_GARDEES);
        assert_eq!(gardees[0], "reglages-20261101-100005-000000.json");
        assert!(restes.contains(&"reglages-avant-socle-20261101-100000.json".to_owned()));
        assert!(restes.contains(&"2026-11-21_19-05-00_journal.json".to_owned()));
    }

    #[test]
    fn le_nom_d_une_sauvegarde_est_reconnu() {
        assert!(est_sauvegarde("reglages-20261122-141005-123456.json"));
        assert!(!est_sauvegarde("reglages-avant-socle-20261122-141005.json"));
        assert!(!est_sauvegarde("reglages-illisible-20261122-141005.json"));
        assert!(!est_sauvegarde("reglages-20261122-141005.json"));
        assert!(!est_sauvegarde("2026-11-22_14-10-05_reglages.json"));
        assert!(!est_sauvegarde("reglages-2026112a-141005-123456.json"));
    }

    #[test]
    fn les_bornes_du_fond_sont_ramenees_et_remises_dans_l_ordre() {
        let r = Reglages::depuis_json(r#"{ "fond": { "minimum": 40, "maximum": -3 } }"#);
        assert_eq!((r.fond.minimum, r.fond.maximum), (1, 12));
        let r = Reglages::depuis_json(r#"{ "fond": { "minimum": 8, "maximum": 4 } }"#);
        assert_eq!((r.fond.minimum, r.fond.maximum), (4, 8));
    }

    #[test]
    fn une_vitesse_inconnue_donne_normale() {
        for valeur in ["\"turbo\"", "12", "null", "\" RAPIDE \""] {
            let texte = String::from(r#"{ "fond": { "vitesse": "#) + valeur + " } }";
            let r = Reglages::depuis_json(&texte);
            let attendue = if valeur.contains("RAPIDE") {
                Vitesse::Rapide
            } else {
                Vitesse::Normale
            };
            assert_eq!(r.fond.vitesse, attendue, "{valeur}");
        }
    }

    #[test]
    fn un_champ_manquant_ou_d_un_mauvais_type_prend_sa_valeur_par_defaut() {
        let r = Reglages::depuis_json(r#"{ "mises_a_jour": { "active": false } }"#);
        assert!(!r.chercher_mises_a_jour);
        assert!(r.proposer_installation);
        assert_eq!(r.fond, ReglagesFond::default());
        let r = Reglages::depuis_json(r#"{ "installation": { "proposee": "non" }, "mises_a_jour": 3 }"#);
        assert!(r.proposer_installation);
        assert!(r.chercher_mises_a_jour);
    }

    #[test]
    fn les_notifications_gardent_les_cles_de_la_v2_et_les_autres() {
        // Sans section : cochées toutes les deux, comme en v2 ; une clé absente ou d'un mauvais type aussi.
        assert_eq!(
            Reglages::depuis_json("{}").notifications,
            ReglagesNotifications::default()
        );
        let r = Reglages::depuis_json(r#"{ "notifications": { "active": false, "son": "oui" } }"#);
        assert_eq!(
            r.notifications,
            ReglagesNotifications {
                active: false,
                son: true,
            }
        );
        // Une clé d'une autre version reste dans la section quand on change le son.
        let (_temp, dossier) = dossier_avec(r#"{"notifications": {"son": true, "autre": 3}}"#);
        let reglages = Reglages {
            notifications: ReglagesNotifications {
                active: true,
                son: false,
            },
            ..Reglages::charger(&dossier)
        };
        reglages.enregistrer(&dossier).unwrap();
        let ecrit = fichier(&dossier);
        assert_eq!(ecrit["notifications"], Value::Bool(true));
        assert_eq!(ecrit["appli"]["notifications"]["son"], Value::Bool(false));
        assert_eq!(ecrit["appli"]["notifications"]["autre"], Value::from(3));
    }

    #[test]
    fn modifier_une_section_garde_le_reste() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::write(
            dossier.reglages(),
            r#"{"favoris": {"generation": {"texte_vers_image": "krea2_turbo"}}, "workflows": "abîmé"}"#,
        )
        .unwrap();
        modifier_section(&dossier, "workflows", |s| {
            s.insert("krea2_turbo".to_owned(), serde_json::json!({"cfg": 1.0}));
        })
        .unwrap();
        assert_eq!(
            section(&dossier, "workflows").unwrap()["krea2_turbo"]["cfg"],
            serde_json::json!(1.0)
        );
        assert!(section(&dossier, "favoris").is_some());
        // Une section vidée est retirée.
        modifier_section(&dossier, "workflows", Map::clear).unwrap();
        assert!(section(&dossier, "workflows").is_none());
    }
}
