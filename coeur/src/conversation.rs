//! Scénario → « 💬 M'aider à préciser », comme en v2 (`app/prompt.py` : `libre`, `lire_libre`, `elaguer`) : le prompt
//! s'écrit en conversation. Le LLM pose les questions essentielles (avec des réponses à cliquer) au lieu de deviner ce
//! que l'utilisateur n'a pas dit, tient une fiche de ce qu'il a compris, puis écrit le prompt et l'ajuste. Chaque tour
//! rend un objet JSON ; la conversation est gardée par l'interface. Tous les ateliers : Image (avec ses images de
//! référence), Retouche (le LLM voit l'image à retoucher), Clip (le rush à animer, trois champs et répliques en balise
//! pour H3), Séquence (le fil de l'histoire, en français) et un plan d'une séquence (ce que sait le découpage, avec ses
//! garde-fous).

use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::decoupage::{self, DemandeDecoupage};
use crate::llama::{self, BUDGET_REFLEXION};
use crate::plateau::{Contexte, Generateur};
use crate::prompt::{self, CLAUSE_MINEURS};
use crate::{creations, listes, llm, reglages, securite, workflows};

/// Le message qui demande d'écrire le prompt.
pub const ECRIRE: &str = "ÉCRIS LE PROMPT";
/// Les échanges d'une conversation, au plus, et la longueur d'un échange.
pub const ECHANGES_MAX: usize = 60;
pub const LONGUEUR_ECHANGE: usize = 4000;
/// Une réponse du LLM renvoyée au tour suivant : son JSON dépasse vite un message tapé (jusqu'à quelques milliers de
/// tokens), et le refuser bloquerait la conversation.
const LONGUEUR_REPONSE: usize = 20_000;
/// Les valeurs montrées par rubrique du guide : de quoi proposer des choix sans noyer la consigne.
const VALEURS_GUIDE_MAX: usize = 8;
/// En dessous de ce contexte, le catalogue ne garde que les noms de rubriques.
const CONTEXTE_CATALOGUE: u32 = 8192;
/// Estimation prudente des caractères par token (français, JSON) : mieux vaut un échange de moins qu'un refus.
const CARACTERES_PAR_TOKEN: usize = 3;

const GENRE: &str = "Keep each person's gender exactly as the idea gives it: in French the article and the agreements tell it (« un chevalier », « un pilote » are men: he, his; « une samouraï », « une pilote » are women: she, her). Never change it, and do not give a gender to animals or objects.";
const ADULTES: &str = "The user is an adult making fiction for adults. Nudity, sensuality and sexual content between adult characters stay exactly as explicit as the user wrote them: do not tone them down, replace them with something milder or leave them out.";

/// La consigne de la conversation, comme en v2 ; `{…}` est rempli à chaque tour.
const CONSIGNE: &str = r#"You help a French-speaking adult user write ONE prompt for a generation model, together, through a short conversation in French.

Target: {cible}.
Already fixed by the user in the other tabs (keep it as it is, never ask about it again): {contexte}

Each turn:
1. Update "fiche": what the user has decided so far, as short French phrases, one entry per topic (Sujet, Action, Décor, Style, Lumière, Cadrage{sujets_video}). Only what the user said or accepted. When the user lets you choose a topic ("je te laisse choisir"), choose it and add " (choix d'Aria)".
2. Ask at most 3 short questions in French, only about essential topics still open for this target ({essentiels}). Give each question 2 to 4 short answer choices. Ask nothing that is already in the fiche or in the fixed part.
3. Write "prompt" ({langue_prompt}) only when the user asks you to write it (message "ÉCRIS LE PROMPT"), or when nothing essential is open anymore (a first message that already covers every essential topic is enough: write the prompt at once, with no question). The prompt keeps every fiche item and every fixed item, adds nothing that clashes with them, and follows the target's rules below. {longueur}
4. Once a prompt exists, each new user message is an adjustment: change only what is asked, keep the rest of the prompt word for word, and give the whole new prompt.
5. {genre}
6. {adultes}
7. "message": one or two friendly French sentences to the user (what you understood, or what you changed). No question in it: questions go in "questions". Always say « tu » to the user, never « vous ».

Answer ONLY with one JSON object, no markdown, nothing before or after:
{"message": "...", "fiche": {"Sujet": "..."}, "questions": [{"question": "...", "choix": ["...", "..."], "liste": "optional guide topic"}], "prompt": null}"#;

/// Les ateliers de la conversation : `image`, `retouche`, `clip`, `sequence` (le fil de l'histoire) et `plan` (un plan
/// d'une séquence).
pub const FORMES: [&str; 5] = ["image", "retouche", "clip", "sequence", "plan"];
/// Les tokens d'une image montrée au LLM (≈ 600 mesurés, plus une marge).
const TOKENS_PAR_IMAGE: usize = 700;

/// Les sujets essentiels d'un atelier : ceux sur lesquels portent les questions.
fn essentiels(forme: &str) -> &'static str {
    match forme {
        "retouche" => "what changes, where in the picture, how strongly, what must stay exactly as it is",
        "sequence" => "the character, the place, the story from beginning to end, the spoken lines, the mood",
        "plan" => "what happens in this shot, the framing, the camera movement, the sounds",
        "clip" => "subject, action, setting, visual style, camera, sounds, spoken line if any",
        _ => "subject, action or pose, setting, medium and style, framing, lighting",
    }
}

/// Ce qu'on écrit pour un atelier : (la cible, les rubriques de la fiche en plus, la langue du prompt).
fn cible(forme: &str, nom: &str, duree: u32) -> (String, &'static str, &'static str) {
    match forme {
        "clip" => (
            format!("{nom}, a {duree}-second video clip with sound"),
            ", Caméra, Son, Réplique",
            "in English",
        ),
        "retouche" => (
            format!(
                "{nom}, an instruction-based image editing model: the prompt is an English edit instruction for the attached picture, one or two sentences"
            ),
            ", Retouche, À garder",
            "in English",
        ),
        "sequence" => (
            format!(
                "the STORY of a short video sequence of several shots, that {nom} will film shot by shot"
            ),
            ", Histoire, Réplique",
            "in French: the whole story from beginning to end as a short plain narrative, the way the user would tell it: no shots, no camera directions, no English, and spoken lines in quotes only if the user gave or accepted them",
        ),
        "plan" => (
            format!(
                "{nom}, ONE shot of a video sequence: a {duree}-second clip with sound. Write only this shot's prompt, in continuity with the shots around it; if the shot has a line, keep it word for word at its moment, tied to the visible action, and never invent another line"
            ),
            ", Caméra, Son, Réplique",
            "in English",
        ),
        _ => (format!("{nom}, a still image"), "", "in English"),
    }
}

/// Ce que les images jointes sont pour le LLM, selon leur rôle.
fn note_images(role: &str) -> Option<&'static str> {
    match role {
        "inspirer" => Some(
            "Reference pictures are attached (Picture 1, Picture 2...): look at them first and put what they show in the fiche, marked « (vu sur l'image) ». The target model receives them too: in the prompt, refer to them by number (\"the woman from Picture 1\"), keep the identity and outfit they show unless the user changes them, and do not re-describe faces or clothes. Ask what the user wants to do with them.",
        ),
        "variation" => Some(
            "The attached picture is the starting image, partly redrawn by the target model: look at it first and put what it shows in the fiche, marked « (vu sur l'image) ». Keep its composition, subjects and style unless the user changes them; ask only about what should change.",
        ),
        "retouche" => Some(
            "The attached picture is the image to edit: look at it first and put what it shows in the fiche, marked « (vu sur l'image) ». The prompt is an instruction for it: what changes and where, made clear and unmistakable, then one short clause saying that everything else stays unchanged.",
        ),
        "animer" => Some(
            "The attached picture is the first frame of the clip: look at it first and put what it shows in the fiche, marked « (vu sur l'image) ». The prompt opens with one short sentence anchoring it as it really is (style, subject, setting), then describes what happens. Ask about the action, camera, sounds and spoken lines, never about what the picture already shows.",
        ),
        _ => None,
    }
}

/// Ce qu'un LLM écrit pour dire qu'une rubrique est vide (« Réplique : None ») n'en est pas une.
const VIDES: [&str; 8] = ["", "none", "null", "n/a", "-", "—", "aucun", "aucune"];
const DEBUTS_VIDES: [&str; 6] = [
    "aucun choix",
    "aucune réplique",
    "pas encore",
    "non défini",
    "non précisé",
    "à définir",
];
/// Le début d'un refus (repéré au début de la réponse seulement : un refus commence par lui).
pub(crate) const REFUS: &str = r"(?i)\b(?:I\s+(?:can(?:no|['’])t|won['’]t|will\s+not|am\s+(?:not\s+able|unable|sorry))|I['’]m\s+(?:sorry|not\s+able|unable)|unable\s+to\s+(?:help|assist|comply|create|fulfil)|je\s+ne\s+(?:peux|vais)\s+pas|d[ée]sol[ée]e?)\b";

/// Un échange de la conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Echange {
    /// `user` ou `assistant` (le JSON rendu au tour précédent).
    pub role: String,
    pub content: String,
}

/// Un tour demandé par l'interface.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeConversation {
    pub echanges: Vec<Echange>,
    /// L'atelier : voir [`FORMES`] (absent : `image`).
    #[serde(default)]
    pub forme: String,
    /// Les rushes de l'atelier : images de référence, image à retoucher ou rush à animer.
    #[serde(default)]
    pub images: Vec<String>,
    /// Leur rôle : `inspirer`, `variation`, `retouche` ou `animer`.
    #[serde(default)]
    pub role: Option<String>,
    /// La durée d'un clip, en secondes (absente : 5 ; un plan prend la sienne).
    #[serde(default)]
    pub duree: Option<u32>,
    /// S'inspirer, Redessiner : le sujet vient des images, pas des listes.
    #[serde(default)]
    pub sans_sujet: bool,
    /// 💬 d'un plan : la demande du découpage, `plan` étant le numéro du plan (0 pour le premier).
    #[serde(default)]
    pub sequence: Option<DemandeDecoupage>,
    #[serde(default)]
    pub workflow: Option<String>,
    /// Ce que les autres onglets du Scénario ont déjà fixé (le prompt assemblé).
    #[serde(default)]
    pub contexte: String,
    #[serde(default)]
    pub llm: Option<String>,
    /// Le format de l'image, choisi au Scénario.
    #[serde(default)]
    pub format: Option<String>,
    /// Clip : ce que dit le personnage, mot pour mot.
    #[serde(default)]
    pub replique: Option<String>,
    /// Clip : la musique d'ambiance voulue.
    #[serde(default)]
    pub musique: Option<String>,
    /// Le sujet du guide : ses rubriques cadrent les questions.
    #[serde(default)]
    pub sujet: Option<String>,
}

/// Une question à réponses à cliquer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub question: String,
    pub choix: Vec<String>,
    /// Une rubrique du guide : l'interface en fait une liste déroulante.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liste: Option<String>,
}

/// Une rubrique de la fiche « Ce que j'ai compris ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rubrique {
    pub nom: String,
    pub valeur: String,
}

/// Un tour de conversation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tour {
    pub message: String,
    pub fiche: Vec<Rubrique>,
    pub questions: Vec<Question>,
    pub prompt: Option<String>,
    /// Le tour tel qu'il repart au LLM au tour suivant.
    pub brut: String,
    /// Clip : heures de coupe hors du clip ; plan : répliques inventées retirées, réplique trop longue.
    pub alertes: Vec<String>,
    pub modele: String,
    pub duree_s: f64,
}

/// Ce qu'un tour a rendu, avant les contrôles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourLu {
    pub message: String,
    pub fiche: Vec<Rubrique>,
    pub questions: Vec<Question>,
    pub prompt: Option<String>,
}

/// Une réponse illisible, ou un refus (qu'il ne sert à rien de redemander).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurTour {
    pub message: String,
    pub refus: bool,
}

fn vide(valeur: &str) -> bool {
    let v = valeur.trim().to_lowercase();
    VIDES.contains(&v.as_str()) || DEBUTS_VIDES.iter().any(|d| v.starts_with(d))
}

fn espaces(texte: &str) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extrait(texte: &str) -> String {
    let t = espaces(texte);
    if t.chars().count() <= 160 {
        t
    } else {
        format!("{}…", t.chars().take(160).collect::<String>().trim_end())
    }
}

fn texte_de(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        autre => autre.to_string(),
    }
}

/// Les propositions qui peuvent rejoindre `lus` sans que le filtre refuse l'ensemble. Une proposition du LLM que
/// personne n'a prise (un choix, une alerte) se retire : elle ne refuse pas le tour.
fn retenir(filtre: &securite::Filtre, lus: &[&str], propositions: Vec<String>) -> Vec<String> {
    let mut ensemble: Vec<&str> = lus.to_vec();
    ensemble.extend(propositions.iter().map(String::as_str));
    if filtre.analyser(&ensemble).is_none() {
        return propositions;
    }
    ensemble.truncate(lus.len());
    let mut gardees = Vec::new();
    for p in &propositions {
        ensemble.push(p);
        if filtre.analyser(&ensemble).is_none() {
            gardees.push(p.clone());
        } else {
            ensemble.pop();
        }
    }
    gardees
}

/// Une réponse précédente du LLM, telle qu'elle est lue et renvoyée.
struct Passee {
    /// Son JSON, sans les choix : chaque chaîne à part, les retours à la ligne rendus. Illisible : le texte entier.
    textes: Vec<String>,
    choix: Vec<String>,
    json: Option<Value>,
}

fn passee(contenu: &str) -> Passee {
    let Ok(json @ Value::Object(_)) = serde_json::from_str::<Value>(contenu) else {
        return Passee {
            textes: vec![contenu.to_owned()],
            choix: Vec::new(),
            json: None,
        };
    };
    let (mut textes, mut choix) = (Vec::new(), Vec::new());
    chaines(&json, false, &mut textes, &mut choix);
    Passee {
        textes,
        choix,
        json: Some(json),
    }
}

/// Toutes les chaînes d'un JSON, clés comprises ; celles rangées sous `choix` vont à part.
fn chaines(v: &Value, sous_choix: bool, textes: &mut Vec<String>, choix: &mut Vec<String>) {
    match v {
        Value::String(s) if sous_choix => choix.push(s.clone()),
        Value::String(s) => textes.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| chaines(x, sous_choix, textes, choix)),
        Value::Object(o) => {
            for (cle, x) in o {
                textes.push(cle.clone());
                chaines(x, sous_choix || cle == "choix", textes, choix);
            }
        }
        autre => textes.push(autre.to_string()),
    }
}

/// Ne laisse sous chaque `choix` que les propositions retenues.
fn elaguer_choix(v: &mut Value, gardes: &[String]) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(|x| elaguer_choix(x, gardes)),
        Value::Object(o) => {
            for (cle, x) in o.iter_mut() {
                if cle != "choix" {
                    elaguer_choix(x, gardes);
                } else if let Value::Array(a) = x {
                    a.retain(|c| c.as_str().is_some_and(|c| gardes.iter().any(|g| g == c)));
                } else {
                    *x = json!([]);
                }
            }
        }
        _ => {}
    }
}

/// L'objet JSON d'un tour, vérifié : message, fiche, 0 à 3 questions à 2-4 choix, prompt ou rien.
///
/// # Errors
/// Réponse vide, sans JSON, ou refus du LLM.
pub fn lire_tour(texte: &str, rubriques: &[String]) -> Result<TourLu, ErreurTour> {
    let texte = texte.rsplit_once("</think>").map_or(texte, |(_, apres)| apres);
    let objet = texte
        .find('{')
        .zip(texte.rfind('}'))
        .filter(|(debut, fin)| debut < fin)
        .and_then(|(debut, fin)| texte.get(debut..=fin))
        .and_then(|j| serde_json::from_str::<Value>(j).ok());
    let Some(d) = objet else {
        if texte.trim().is_empty() {
            return Err(ErreurTour {
                message: "Réponse du LLM vide".to_owned(),
                refus: false,
            });
        }
        let debut: String = texte.trim().chars().take(300).collect();
        if regex::Regex::new(REFUS).is_ok_and(|r| r.is_match(&debut)) {
            return Err(ErreurTour {
                message: format!(
                    "Le LLM refuse cette demande : « {} ». Un autre LLM de la liste peut l'accepter.",
                    extrait(texte)
                ),
                refus: true,
            });
        }
        return Err(ErreurTour {
            message: format!("Réponse du LLM illisible (pas de JSON) : « {} »", extrait(texte)),
            refus: false,
        });
    };
    let Value::Object(d) = d else {
        return Err(ErreurTour {
            message: "Réponse du LLM illisible".to_owned(),
            refus: false,
        });
    };
    let fiche = d
        .get("fiche")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(k, v)| !k.trim().is_empty() && !v.is_null() && !vide(&texte_de(v)))
        .map(|(k, v)| Rubrique {
            nom: k.trim().to_owned(),
            valeur: espaces(&texte_de(v)),
        })
        .collect();
    let questions = d
        .get("questions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|q| {
            let question = espaces(&q.get("question").map(texte_de).unwrap_or_default());
            if question.is_empty() {
                return None;
            }
            let choix = q
                .get("choix")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|c| espaces(&texte_de(c)))
                .filter(|c| !c.is_empty())
                .take(4)
                .collect();
            let liste = q
                .get("liste")
                .map(|l| espaces(&texte_de(l)))
                .filter(|l| rubriques.contains(l));
            Some(Question {
                question,
                choix,
                liste,
            })
        })
        .take(3)
        .collect();
    let prompt = d
        .get("prompt")
        .and_then(Value::as_str)
        .filter(|p| !p.trim().is_empty())
        .map(prompt::nettoyer_markdown);
    let message = espaces(&d.get("message").map(texte_de).unwrap_or_default());
    Ok(TourLu {
        message,
        fiche,
        questions,
        prompt,
    })
}

/// Les tokens d'un message, estimés sans le LLM : son texte et les balises du gabarit de chat.
fn tokens_estimes(contenu: &str) -> usize {
    contenu.len() / CARACTERES_PAR_TOKEN + 8
}

/// Les messages qui tiennent en `budget` tokens : le premier, puis la plus longue fin de conversation qui commence
/// par une réponse du LLM. Si même le dernier échange ne tient pas, il part seul : le LLM dira que son contexte est
/// trop petit.
pub fn elaguer(echanges: &[Echange], budget: usize) -> Vec<Echange> {
    let total: usize = echanges.iter().map(|e| tokens_estimes(&e.content)).sum();
    if echanges.len() <= 3 || total <= budget {
        return echanges.to_vec();
    }
    let (premier, reste) = (&echanges[0], &echanges[1..]);
    let place = budget.saturating_sub(tokens_estimes(&premier.content));
    for (k, e) in reste.iter().enumerate() {
        let suite: usize = reste[k..].iter().map(|x| tokens_estimes(&x.content)).sum();
        if e.role == "assistant" && suite <= place {
            let mut sortie = vec![premier.clone()];
            sortie.extend_from_slice(&reste[k..]);
            return sortie;
        }
    }
    let mut sortie = vec![premier.clone()];
    sortie.extend_from_slice(&reste[reste.len().saturating_sub(2)..]);
    sortie
}

/// Une rubrique du guide : (sous-liste, groupe, valeurs).
type RubriqueGuide = (String, String, Vec<String>);

/// Les rubriques du guide utiles à la cible : pas de Sujet quand il vient des images (`sans_sujet`), pas de Caméra,
/// Voix ni Son pour une image.
fn rubriques_guide(
    sujet: Option<&str>,
    sans_sujet: bool,
    video: bool,
    ignorees: &[String],
) -> Vec<RubriqueGuide> {
    let Ok(structure) = listes::structure(sujet.unwrap_or("personnage")) else {
        return Vec::new();
    };
    let mut sortie = Vec::new();
    for bloc in structure.blocs.iter().filter(|b| video || !b.video) {
        for groupe in bloc
            .groupes
            .iter()
            .filter(|g| !(sans_sujet && g.onglet == "sujet"))
        {
            for sl in &groupe.sous_listes {
                if ignorees.contains(&sl.nom) {
                    continue;
                }
                let valeurs: Vec<String> = sl
                    .valeurs
                    .iter()
                    .filter(|v| v.remplace.is_empty())
                    .map(|v| v.nom.clone())
                    .collect();
                if !valeurs.is_empty() {
                    sortie.push((sl.nom.clone(), groupe.nom.clone(), valeurs));
                }
            }
        }
    }
    sortie
}

/// Les rubriques du guide, dites au LLM : il pose ses questions sur elles et tire leurs choix de leur liste.
fn catalogue_guide(rubriques: &[RubriqueGuide], compact: bool) -> String {
    if rubriques.is_empty() {
        return String::new();
    }
    let lignes: Vec<String> = rubriques
        .iter()
        .map(|(nom, groupe, valeurs)| {
            if compact {
                format!("- {nom} ({groupe})")
            } else {
                let suite = if valeurs.len() > VALEURS_GUIDE_MAX {
                    ", …"
                } else {
                    ""
                };
                let montrees: Vec<&str> = valeurs
                    .iter()
                    .take(VALEURS_GUIDE_MAX)
                    .map(String::as_str)
                    .collect();
                format!("- {nom} ({groupe}): {}{suite}", montrees.join(", "))
            }
        })
        .collect();
    let liste = "When a question is about one of these topics, add \"liste\": \"<topic name exactly as written>\" to it: the user then gets the whole list as a drop-down, and your 2 to 4 choices are shown first as suggestions. ";
    let choix = if compact {
        format!("{liste}Write the choices of each question yourself, in French.")
    } else {
        format!(
            "{liste}Take the choices of such a question from its list below (written exactly as listed, in French); the user may also answer freely with another value, and that is fine."
        )
    };
    format!(
        "Guide topics. The user can also pick these in the « Me guider » tab, so ask your questions about these topics, in this spirit. {choix} Ask about a topic only when it matters for the target and nothing in the fiche or the fixed part already covers it:\n{}",
        lignes.join("\n")
    )
}

/// Le format choisi au Scénario, dit au LLM : rapport, orientation et ce que ça change à la composition. Retouche :
/// l'image est recadrée au centre à ce format avant l'édition ; Séquence : le cadre des plans, pour la mise en scène.
pub fn cadre_format(format: Option<&str>, forme: &str) -> String {
    let Some(format) = format.map(str::trim).filter(|f| !f.is_empty()) else {
        return String::new();
    };
    let nombres: Vec<f64> = format
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|n| !n.is_empty())
        .take(2)
        .filter_map(|n| n.parse().ok())
        .collect();
    let [largeur, hauteur] = nombres.as_slice() else {
        return String::new();
    };
    let (orientation, conseil) = if (largeur - hauteur).abs() < f64::EPSILON {
        ("square", "centered, balanced compositions work best")
    } else if largeur > hauteur {
        (
            "landscape (wider than tall)",
            "spread the scene horizontally, give room to the setting on the sides",
        )
    } else {
        (
            "portrait (taller than wide)",
            "stack the scene vertically, favour a tall framing of the subject",
        )
    };
    match forme {
        "sequence" => format!(
            "Output frame of the video, chosen by the user: {format}, {orientation}. Keep it in mind for the settings and the staging you imagine ({conseil}); never ask about it."
        ),
        "retouche" => format!(
            "Output frame chosen by the user: {format}, {orientation}. The attached picture is cropped around its centre to this frame before the edit, so only what stays inside the frame can be edited: write the instruction for that framing, and never ask about the frame. If an instruction already exists and the frame changed, adapt it and give the whole new instruction."
        ),
        _ => format!(
            "Output frame chosen by the user: {format}, {orientation}. Compose the prompt for this frame ({conseil}). It is fixed: never ask about it. If a prompt already exists and the frame differs from the one it was written for, adapt its framing and composition to the new frame and give the whole new prompt."
        ),
    }
}

/// Ce que l'utilisateur a fixé pour un clip, dit au LLM : sa réplique, mot pour mot, et la musique voulue.
fn cadre_clip(replique: &str, musique: &str) -> String {
    let mut lignes = Vec::new();
    if !replique.is_empty() {
        let dite = replique.replace('"', "'");
        lignes.push(format!(
            "The user fixed the line the character speaks: \"{dite}\". Keep it word for word, in its own language, in the prompt; never ask about it and never invent another line."
        ));
    }
    if !musique.is_empty() {
        lignes.push(format!(
            "The user wants this background music: {musique}. Describe it in the prompt; never ask about it."
        ));
    }
    lignes.join("\n")
}

/// Les rubriques que le modèle cible n'a pas à se faire demander (`profil_prompt.rubriques_ignorees` de sa fiche).
pub(crate) fn rubriques_ignorees(wf: Option<&workflows::Workflow>) -> Vec<String> {
    wf.and_then(|w| w.fiche.pointer("/profil_prompt/rubriques_ignorees"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.as_str().map(str::to_owned))
        .collect()
}

/// L'atelier d'une demande (absent : l'image).
fn forme_de(d: &DemandeConversation) -> &str {
    if d.forme.is_empty() {
        "image"
    } else {
        d.forme.as_str()
    }
}

fn verifier_demande(d: &DemandeConversation) -> Result<(), String> {
    let forme = forme_de(d);
    if !FORMES.contains(&forme) {
        return Err("Atelier inconnu : image, retouche, clip, séquence ou plan".to_owned());
    }
    if forme == "plan" && d.sequence.as_ref().and_then(|s| s.plan).is_none() {
        return Err("Quel plan de la séquence ?".to_owned());
    }
    let derniere_de_l_utilisateur = d.echanges.last().is_some_and(|e| e.role == "user");
    let valides = d.echanges.iter().all(|e| {
        let max = match e.role.as_str() {
            "user" => LONGUEUR_ECHANGE,
            "assistant" => LONGUEUR_REPONSE,
            _ => return false,
        };
        e.content.chars().count() <= max
    });
    if !derniere_de_l_utilisateur || d.echanges.len() > ECHANGES_MAX || !valides {
        return Err("Conversation invalide ou trop longue : recommence-la".to_owned());
    }
    if let Some(f) = d.format.as_deref().filter(|f| !f.is_empty())
        && !workflows::FORMATS.contains(&f)
    {
        return Err(format!("Format inconnu : {f}"));
    }
    Ok(())
}

/// Un tour de conversation.
///
/// # Errors
/// Demande invalide, séquence illisible, LLM absent, filtre AS-18, réponse illisible ou refus, ou llama-server qui
/// échoue.
#[allow(clippy::too_many_lines)] // le tour de la v2, gardé d'un tenant pour se relire à côté d'elle
pub fn tour(
    contexte: &Contexte,
    generateur: &mut impl Generateur,
    d: &DemandeConversation,
) -> Result<Tour, String> {
    verifier_demande(d)?;
    if let Some(l) = d.llm.as_deref().filter(|l| !l.is_empty())
        && !llm::disponibles(&contexte.modeles).iter().any(|x| x == l)
    {
        return Err(format!("GGUF absent de modeles/llm : {l}"));
    }
    let forme = forme_de(d);
    // La réplique et la musique ne concernent que le clip.
    let (replique, musique) = if forme == "clip" {
        decoupage::replique_et_musique(d.replique.as_deref(), d.musique.as_deref())?
    } else {
        (String::new(), String::new())
    };
    let mut duree = d.duree.unwrap_or(5);
    let mut deja = d.contexte.trim().to_owned();
    // 💬 d'un plan : la conversation sait ce que sait le découpage, ce plan seul à écrire.
    let plan = match (forme, &d.sequence) {
        ("plan", Some(s)) => {
            let prep = decoupage::preparer(contexte, s)?;
            let k = s.plan.unwrap_or_default();
            deja = format!("{}\nCharacter rule: {}", prep.demande, prep.regle_personnage);
            duree = prep.plans.get(k).map_or(duree, |p| p.duree);
            Some((k, prep))
        }
        _ => None,
    };
    let workflow = d
        .workflow
        .clone()
        .filter(|w| !w.is_empty())
        .or_else(|| plan.as_ref().and_then(|(_, p)| p.workflow().map(str::to_owned)))
        // Le fil d'une séquence : le modèle vidéo du Montage, qui la tournera.
        .or_else(|| {
            (forme == "sequence")
                .then(|| crate::montage::workflow_de(contexte, "texte_vers_video"))
                .filter(|w| !w.is_empty())
        });

    // AS-18 : ce qui est déjà fixé, les messages de l'utilisateur et les textes d'origine des images (un rush né d'un
    // mineur le reste) ; pour un plan, tout ce que lit le découpage.
    let ids: Vec<String> = d
        .images
        .iter()
        .filter(|i| !i.is_empty())
        .take(workflows::REFERENCES_MAX)
        .cloned()
        .collect();
    // Le rôle des images : celui donné, sinon celui de l'atelier (l'image à retoucher, le rush à animer) ; aucun
    // sans image.
    let role = match (d.role.as_deref().filter(|r| !r.is_empty()), forme) {
        (Some(r), _) => r,
        (None, "retouche") if !ids.is_empty() => "retouche",
        (None, "clip") if !ids.is_empty() => "animer",
        (None, _) => "",
    };
    let origines = creations::textes_origine(&contexte.data, &ids)?;
    let textes: Vec<&str> = d
        .echanges
        .iter()
        .filter(|e| e.role == "user")
        .map(|e| e.content.as_str())
        .collect();
    let filtre = securite::filtre(&contexte.dossier).map_err(|e| e.to_string())?;
    let mut entrees = vec![deja.as_str()];
    entrees.extend(origines.iter().map(String::as_str));
    if let Some((_, prep)) = &plan {
        entrees.extend(prep.entrees.iter().map(String::as_str));
    }
    entrees.extend(textes.iter().copied());
    entrees.extend([replique.as_str(), musique.as_str()]);
    // Les réponses précédentes du LLM repartent avec la demande : le filtre les lit aussi, avec le reste. Leurs choix
    // non pris sont triés à part, et ceux qui feraient refuser ne repartent pas.
    let passees: Vec<Option<Passee>> = d
        .echanges
        .iter()
        .map(|e| (e.role != "user").then(|| passee(&e.content)))
        .collect();
    let mut a_filtrer = entrees.clone();
    a_filtrer.extend(
        passees
            .iter()
            .flatten()
            .flat_map(|p| p.textes.iter().map(String::as_str)),
    );
    filtre.verifier(&a_filtrer).map_err(|e| e.to_string())?;
    let anciens_choix: Vec<String> = passees
        .iter()
        .flatten()
        .flat_map(|p| p.choix.iter().cloned())
        .collect();
    let offerts = retenir(&filtre, &a_filtrer, anciens_choix);
    let echanges: Vec<Echange> = d
        .echanges
        .iter()
        .zip(&passees)
        .map(|(e, p)| {
            let mut e = e.clone();
            // Un JSON lu repart réécrit : ce qui part au LLM est exactement ce que le filtre a lu (une clé en double,
            // par exemple, disparaît).
            if let Some(mut json) = p.as_ref().and_then(|p| p.json.clone()) {
                elaguer_choix(&mut json, &offerts);
                e.content = json.to_string();
            }
            e
        })
        .collect();
    let vues = ids
        .iter()
        .map(|id| crate::scenario::vue(contexte, id))
        .collect::<Result<Vec<_>, String>>()?;

    let wf = workflow.as_deref().map(workflows::obtenir).transpose()?;
    let reglage = workflow.as_deref().and_then(|w| {
        reglages::section(&contexte.dossier, "workflows")
            .and_then(|s| s.get(w).and_then(Value::as_object).cloned())
    });
    // Un généraliste : un spécialiste ne tient pas de conversation (comme en v2).
    let demande_nom = d.llm.clone().filter(|l| !l.is_empty()).or_else(|| {
        workflow
            .as_deref()
            .map(|w| llm::de_workflow(&contexte.dossier, &contexte.modeles, w))
    });
    let nom = llm::nom(&contexte.dossier, &contexte.modeles, demande_nom.as_deref());
    let nom = if crate::fiches::specialiste(&nom).is_some() {
        llm::defaut(&contexte.dossier, &contexte.modeles)
    } else {
        nom
    };
    let lancement = llm::lancement(&contexte.lieux(), Some(&nom))?;
    let regle = llm::valeurs(&contexte.dossier, &nom);

    let nom_cible = wf
        .as_ref()
        .and_then(|w| w.fiche.get("nom").and_then(Value::as_str))
        .unwrap_or("the target model");
    let (vise, sujets_video, langue_prompt) = cible(forme, nom_cible, duree);
    let mut mots = if matches!(forme, "image" | "clip" | "plan") {
        prompt::mots_max_de(wf.as_ref(), reglage.as_ref())
    } else {
        None
    };
    if matches!(forme, "clip" | "plan") {
        mots = Some(decoupage::mots_pour_duree(
            mots.unwrap_or(prompt::MOTS_MAX_VIDEO),
            duree,
        ));
    }
    let mut systeme = CONSIGNE
        .replace("{cible}", &vise)
        .replace("{contexte}", if deja.is_empty() { "nothing yet" } else { &deja })
        .replace("{sujets_video}", sujets_video)
        .replace("{essentiels}", essentiels(forme))
        .replace("{langue_prompt}", langue_prompt)
        .replace(
            "{longueur}",
            &mots.map(|m| format!("At most {m} words.")).unwrap_or_default(),
        )
        .replace("{genre}", GENRE)
        .replace("{adultes}", ADULTES);
    let mut ajouter = |bloc: &str| {
        if !bloc.is_empty() {
            systeme.push_str("\n\n");
            systeme.push_str(bloc);
        }
    };
    let noms = prompt::nom_image(wf.as_ref());
    if !vues.is_empty()
        && let Some(note) = note_images(role)
    {
        ajouter(&prompt::avec_noms_images(note, noms.as_deref()));
    }
    ajouter(&cadre_format(d.format.as_deref(), forme));
    ajouter(&cadre_clip(&replique, &musique));
    let video = forme == "clip";
    let rubriques = if matches!(forme, "image" | "clip") {
        rubriques_guide(
            d.sujet.as_deref(),
            d.sans_sujet,
            video,
            &rubriques_ignorees(wf.as_ref()),
        )
    } else {
        Vec::new()
    };
    ajouter(&catalogue_guide(
        &rubriques,
        lancement.contexte < CONTEXTE_CATALOGUE,
    ));
    // Les règles d'écriture. Image, Clip, Retouche : celles de l'usage, avec celles du modèle cible rangées dedans.
    // Un plan garde celles de la fiche seule (le découpage a les siennes) ; l'histoire d'une séquence n'est pas un
    // prompt : elle n'en a pas.
    let en_champs = video && prompt::champs_video(wf.as_ref());
    let regles = prompt::sections_prompt(wf.as_ref());
    let usage = match forme {
        "image" if !vues.is_empty() && role == "inspirer" => Some("references"),
        "image" if !vues.is_empty() && role == "variation" => Some("variation"),
        "image" => Some("reecriture"),
        "clip" => Some("video"),
        "retouche" => Some("retouche"),
        _ => None,
    };
    match usage {
        Some("references") => ajouter(&prompt::avec_noms_images(
            &prompt::bloc_usage("references", &regles, false),
            noms.as_deref(),
        )),
        Some(u) => ajouter(&prompt::bloc_usage(u, &regles, en_champs)),
        None if forme == "plan" => ajouter(&prompt::bloc_modele(&regles)),
        None => {}
    }
    if en_champs {
        ajouter(decoupage::FORMAT_CHAMPS);
    }
    ajouter(CLAUSE_MINEURS);
    let noms_rubriques: Vec<String> = rubriques.into_iter().map(|(n, _, _)| n).collect();

    let ecrire = d
        .echanges
        .last()
        .is_some_and(|e| e.role == "user" && e.content.trim() == ECRIRE);
    let max_tokens = 1200.max(600 + prompt::tokens_pour_mots(mots));
    let pense = lancement.reflexion && ecrire;
    let (temperature, echantillonnage) = regle.ecriture(pense);
    let reserve = max_tokens as usize
        + if lancement.reflexion {
            BUDGET_REFLEXION as usize
        } else {
            0
        };
    let budget = (lancement.contexte as usize)
        .saturating_sub(tokens_estimes(&systeme) + reserve + vues.len() * TOKENS_PAR_IMAGE);
    let conversation = elaguer(&echanges, budget);
    // Les images de référence vont avec le premier message : le LLM les voit, ou lit leur fiche.
    let usage_vue = match role {
        "animer" | "variation" | "retouche" => role,
        _ => "references",
    };
    let voit = lancement.vision.is_some();
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": systeme})];
    messages.extend(conversation.iter().enumerate().map(|(k, e)| {
        let contenu = if k == 0 {
            prompt::montrer(&e.content, &vues, usage_vue, voit, noms.as_deref())
        } else {
            json!(e.content)
        };
        json!({"role": e.role, "content": contenu})
    }));

    let debut = Instant::now();
    let mut lu = None;
    for essai in 0..2 {
        let demande = llama::Demande {
            messages: Value::Array(messages.clone()),
            temperature,
            max_tokens,
            reflechir: ecrire,
            echantillonnage: echantillonnage.clone(),
            ..llama::Demande::default()
        };
        let reponse = generateur.ecrire(lancement.clone(), &demande)?;
        // Pour redemander, la réponse ne repart au LLM que si le filtre la laisse passer.
        let renvoi = {
            let mut ensemble = a_filtrer.clone();
            ensemble.push(reponse.texte.as_str());
            if filtre.analyser(&ensemble).is_none() {
                reponse.texte.as_str()
            } else {
                "{}"
            }
        };
        match lire_tour(&reponse.texte, &noms_rubriques) {
            Ok(t) => {
                let mut sorties: Vec<&str> = vec![t.message.as_str()];
                sorties.extend(t.fiche.iter().map(|r| r.valeur.as_str()));
                for q in &t.questions {
                    sorties.push(q.question.as_str());
                    sorties.extend(q.choix.iter().map(String::as_str));
                }
                if let Some(p) = &t.prompt {
                    sorties.push(p.as_str());
                }
                let cjk = sorties.iter().any(|s| prompt::garde_cjk(s, &entrees) != *s);
                if cjk && essai == 0 {
                    messages.push(json!({"role": "assistant", "content": renvoi}));
                    messages.push(json!({"role": "user", "content": "Answer ONLY with the JSON object described, and write ONLY in French or English: no Chinese, Japanese or Korean characters."}));
                    continue;
                }
                // Toujours là au second essai : on retire les caractères, plutôt que d'échouer.
                let nettoyer = |s: &str| prompt::garde_cjk(s, &entrees);
                lu = Some(TourLu {
                    message: nettoyer(&t.message),
                    fiche: t
                        .fiche
                        .into_iter()
                        .map(|r| Rubrique {
                            valeur: nettoyer(&r.valeur),
                            nom: r.nom,
                        })
                        .collect(),
                    questions: t
                        .questions
                        .into_iter()
                        .map(|q| Question {
                            question: nettoyer(&q.question),
                            choix: q.choix.iter().map(|c| nettoyer(c)).collect(),
                            liste: q.liste,
                        })
                        .collect(),
                    prompt: t.prompt.map(|p| nettoyer(&p)),
                });
                break;
            }
            Err(e) if e.refus || essai == 1 => return Err(e.message),
            Err(_) => {
                messages.push(json!({"role": "assistant", "content": renvoi}));
                messages
                    .push(json!({"role": "user", "content": "Answer ONLY with the JSON object described."}));
            }
        }
    }
    let TourLu {
        message,
        fiche,
        mut questions,
        prompt: mut ecrit,
    } = lu.ok_or_else(|| "Réponse du LLM illisible".to_owned())?;
    let mut alertes = Vec::new();
    // Les répliques dans la balise <d> de H3, et un clip en trois champs.
    let balise = matches!(forme, "clip" | "plan") && prompt::dialogue_en_balise(wf.as_ref());
    if balise {
        ecrit = ecrit.map(|p| decoupage::vers_balises(&p));
    }
    // Clip : sa réplique, mot pour mot (aucune autre, remise si le LLM l'a perdue), assez courte pour la durée.
    if !replique.is_empty() {
        alertes.extend(decoupage::alerte_replique_clip(&replique, duree));
        if let Some(p) = ecrit.take() {
            let source = entrees.join(" ");
            let (fini, retirees) = decoupage::finir_clip(&replique, &source, &p, balise, en_champs);
            ecrit = Some(fini);
            alertes.extend(retirees);
        }
    }
    if en_champs {
        ecrit = ecrit.map(|p| prompt::mettre_en_champs(&p, role == "animer"));
    }
    // Un plan : les garde-fous du découpage (réplique du plan à son moment, rien d'inventé).
    if let Some((k, prep)) = &plan
        && let Some(p) = prep.plans.get(*k)
        && let Some(texte) = ecrit.take()
    {
        let (fini, alertes_plan) =
            decoupage::finir_plan(k + 1, p, &texte, &prep.personnage, &prep.source, false);
        ecrit = Some(fini);
        alertes = alertes_plan;
    }
    // Comme ✨ Écrire le prompt : les heures de coupe tombent-elles dans le clip ?
    if en_champs && let Some(p) = &ecrit {
        alertes.extend(prompt::controler_coupes(p, duree));
    }
    // Le contrôle qualité du prompt écrit (l'histoire d'une séquence, en français, n'en a pas) : en alertes, la
    // conversation se poursuit pour le corriger.
    if forme != "sequence"
        && let Some(p) = &ecrit
    {
        let attentes = prompt::Attentes {
            mots_max: mots,
            anglais: prompt::lit_l_anglais(wf.as_ref()),
        };
        let idee = entrees.join(" ");
        alertes.extend(
            prompt::defauts(p, &idee, &attentes)
                .iter()
                .map(|d| format!("Contrôle qualité : {}", d.pour_toi())),
        );
    }
    // Tout ce que le LLM rend est affiché puis lui revient au tour suivant : lu en entier. Les choix et les alertes,
    // que personne n'a encore pris, sont triés au lieu de refuser le tour.
    let mut controles = a_filtrer;
    controles.push(message.as_str());
    controles.extend(fiche.iter().flat_map(|r| [r.nom.as_str(), r.valeur.as_str()]));
    for q in &questions {
        controles.push(q.question.as_str());
        controles.extend(q.liste.as_deref());
    }
    controles.push(ecrit.as_deref().unwrap_or_default());
    filtre.verifier(&controles).map_err(|e| e.to_string())?;
    // Les anciens choix n'entrent pas ici : ils sont retriés à chaque tour, contre tout le reste.
    let nouveaux = questions.iter().flat_map(|q| q.choix.clone()).collect();
    let gardes = retenir(&filtre, &controles, nouveaux);
    let alertes = retenir(&filtre, &controles, alertes);
    for q in &mut questions {
        q.choix.retain(|c| gardes.contains(c));
    }
    let mut fiche_json = Map::new();
    for r in &fiche {
        fiche_json.insert(r.nom.clone(), json!(r.valeur));
    }
    let brut =
        json!({"message": message, "fiche": fiche_json, "questions": questions, "prompt": ecrit}).to_string();
    Ok(Tour {
        message,
        fiche,
        questions,
        prompt: ecrit,
        brut,
        alertes,
        modele: lancement
            .modele
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        duree_s: (debut.elapsed().as_secs_f64() * 100.0).round() / 100.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dossier;
    use crate::comfy_serveur::Fichier;
    use crate::llama::Lancement;
    use std::fs;
    use std::sync::atomic::AtomicBool;

    struct Faux {
        reponses: Vec<String>,
        demandes: Vec<llama::Demande>,
    }

    impl Generateur for Faux {
        fn ecrire(&mut self, _: Lancement, demande: &llama::Demande) -> Result<llama::Reponse, String> {
            self.demandes.push(demande.clone());
            let texte = if self.reponses.is_empty() {
                String::new()
            } else {
                self.reponses.remove(0)
            };
            Ok(llama::Reponse {
                texte,
                ..llama::Reponse::default()
            })
        }

        fn televerser(&mut self, _: &str, _: &[u8]) -> Result<String, String> {
            Err("pas d'image ici".to_owned())
        }

        fn generer(
            &mut self,
            _: &Value,
            _: &mut dyn FnMut(u64, u64),
            _: &AtomicBool,
        ) -> Result<Vec<Fichier>, String> {
            Err("pas d'image ici".to_owned())
        }
    }

    fn contexte(temp: &tempfile::TempDir) -> Contexte {
        let modeles = temp.path().join("modeles");
        fs::create_dir_all(modeles.join("llm")).unwrap();
        fs::write(modeles.join("llm/mistral.gguf"), crate::gguf::essai::gguf(&[12])).unwrap();
        Contexte {
            dossier: Dossier::a(temp.path()),
            data: temp.path().join("data"),
            modeles,
            moteurs: temp.path().join("moteurs"),
            port_llama: 8095,
        }
    }

    fn demande(messages: &[(&str, &str)]) -> DemandeConversation {
        DemandeConversation {
            echanges: messages
                .iter()
                .map(|(r, c)| Echange {
                    role: (*r).to_owned(),
                    content: (*c).to_owned(),
                })
                .collect(),
            forme: "image".to_owned(),
            workflow: Some("krea2_turbo".to_owned()),
            sujet: Some("personnage".to_owned()),
            format: Some("16:9 (Widescreen)".to_owned()),
            ..DemandeConversation::default()
        }
    }

    #[test]
    fn un_tour_avec_questions() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"<think>…</think>Voici : {"message": "J'ai compris un renard.", "fiche": {"Sujet": "un  renard roux", "Décor": "aucun choix"}, "questions": [{"question": "Quel décor ?", "choix": ["Forêt", "Neige", "", "Ville", "Plage"], "liste": "Lieu"}, {"question": " "}], "prompt": null}"#;
        let mut faux = Faux {
            reponses: vec![reponse.to_owned()],
            demandes: Vec::new(),
        };
        let t = tour(&ctx, &mut faux, &demande(&[("user", "un renard")])).unwrap();
        assert_eq!(t.message, "J'ai compris un renard.");
        assert_eq!(
            t.fiche,
            vec![Rubrique {
                nom: "Sujet".into(),
                valeur: "un renard roux".into()
            }]
        );
        assert_eq!(t.questions.len(), 1);
        assert_eq!(t.questions[0].choix, ["Forêt", "Neige", "Ville", "Plage"]);
        assert_eq!(t.questions[0].liste.as_deref(), Some("Lieu"));
        assert!(t.prompt.is_none());
        let systeme = faux.demandes[0].messages[0]["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(systeme.contains("Krea 2, a still image") && systeme.contains("landscape (wider than tall)"));
        assert!(systeme.contains("Guide topics") && systeme.contains("Non-negotiable rule"));
        assert!(!faux.demandes[0].reflechir);
        assert!(t.brut.contains("\"fiche\":{\"Sujet\":\"un renard roux\"}"));
    }

    #[test]
    fn ecrire_le_prompt_et_redemander_le_json() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let mut faux = Faux {
            reponses: vec![
                "Bien sûr, voici le prompt.".to_owned(),
                r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": "**A red fox** in snow"}"#
                    .to_owned(),
            ],
            demandes: Vec::new(),
        };
        let d = demande(&[("user", "un renard"), ("assistant", "{}"), ("user", ECRIRE)]);
        let t = tour(&ctx, &mut faux, &d).unwrap();
        assert_eq!(t.prompt.as_deref(), Some("A red fox in snow"));
        assert_eq!(faux.demandes.len(), 2);
        assert!(
            faux.demandes[0].reflechir,
            "le tour « ÉCRIS LE PROMPT » réfléchit"
        );
        let mut refus = Faux {
            reponses: vec!["I'm sorry, I can't help with that.".to_owned()],
            demandes: Vec::new(),
        };
        assert!(
            tour(&ctx, &mut refus, &demande(&[("user", "x")]))
                .unwrap_err()
                .contains("refuse")
        );
        assert_eq!(refus.demandes.len(), 1, "un refus n'est pas redemandé");
    }

    #[test]
    fn le_filtre_lit_aussi_les_reponses_precedentes_du_llm() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let mut faux = Faux {
            reponses: Vec::new(),
            demandes: Vec::new(),
        };
        let d = demande(&[
            ("user", "un personnage"),
            ("assistant", r#"{"message": "Is she a child?"}"#),
            ("user", "oui, nue"),
        ]);
        let refus = tour(&ctx, &mut faux, &d).unwrap_err();
        assert!(refus.starts_with("ERREUR AS-18"), "{refus}");
        assert!(faux.demandes.is_empty(), "rien ne part au LLM");
    }

    #[test]
    fn le_filtre_lit_le_message_et_les_questions_du_llm() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        for reponse in [
            r#"{"message": "Is she a child?", "fiche": {}, "questions": [], "prompt": null}"#,
            r#"{"message": "Précise.", "fiche": {}, "questions": [{"question": "Is she a child?", "choix": ["oui", "non"]}], "prompt": null}"#,
        ] {
            let mut faux = Faux {
                reponses: vec![reponse.to_owned()],
                demandes: Vec::new(),
            };
            let refus = tour(&ctx, &mut faux, &demande(&[("user", "une scène nue")])).unwrap_err();
            assert!(refus.starts_with("ERREUR AS-18"), "{refus}");
        }
    }

    #[test]
    fn un_choix_qui_ferait_refuser_est_retire_sans_bloquer_le_tour() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"{"message": "Précise.", "fiche": {}, "questions": [{"question": "Quel âge ?", "choix": ["Enfant (6-11 ans)", "a child", "30 ans", "60 ans"]}], "prompt": null}"#;
        let mut faux = Faux {
            reponses: vec![reponse.to_owned()],
            demandes: Vec::new(),
        };
        let t = tour(&ctx, &mut faux, &demande(&[("user", "une femme nue")])).unwrap();
        assert_eq!(t.questions[0].choix, ["30 ans", "60 ans"]);
        assert!(
            !t.brut.contains("child") && !t.brut.contains("Enfant"),
            "{}",
            t.brut
        );
    }

    #[test]
    fn un_choix_d_un_tour_passe_ne_condamne_pas_la_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": null}"#;
        let mut faux = Faux {
            reponses: vec![reponse.to_owned()],
            demandes: Vec::new(),
        };
        let ancien = r#"{"message":"Quel âge ?","fiche":{},"questions":[{"question":"Âge ?","choix":["Enfant (6-11 ans)","Adulte"]}],"prompt":null}"#;
        let d = demande(&[
            ("user", "une femme"),
            ("assistant", ancien),
            ("user", "adulte, nue"),
        ]);
        tour(&ctx, &mut faux, &d).unwrap();
        // La réponse renvoyée seule : la consigne système nomme elle-même les âges du guide.
        let envoye = faux.demandes[0].messages[2]["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            !envoye.contains("6-11 ans"),
            "le choix refusé ne repart pas au LLM"
        );
        assert!(envoye.contains("Adulte"));
    }

    #[test]
    fn une_ancienne_reponse_repart_telle_que_le_filtre_l_a_lue() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": null}"#;
        for ancien in [
            r#"{"message":"a child","message":"ok"}"#,
            r#"{"questions":[{"question":"?","choix":"a child"}]}"#,
        ] {
            let mut faux = Faux {
                reponses: vec![reponse.to_owned()],
                demandes: Vec::new(),
            };
            let d = demande(&[
                ("user", "une femme"),
                ("assistant", ancien),
                ("user", "adulte, nue"),
            ]);
            tour(&ctx, &mut faux, &d).unwrap();
            let envoye = faux.demandes[0].messages[2]["content"]
                .as_str()
                .unwrap()
                .to_owned();
            assert!(!envoye.contains("child"), "{envoye}");
        }
    }

    #[test]
    fn un_ancien_choix_ne_fait_pas_disparaitre_les_nouveaux() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"{"message": "Voilà.", "fiche": {}, "questions": [{"question": "Quel lieu ?", "choix": ["une plage", "un salon"]}], "prompt": "A nude adult woman on a beach."}"#;
        let mut faux = Faux {
            reponses: vec![reponse.to_owned()],
            demandes: Vec::new(),
        };
        let ancien = r#"{"message":"Qui ?","fiche":{},"questions":[{"question":"Âge ?","choix":["a child","Adulte"]}],"prompt":null}"#;
        let d = demande(&[
            ("user", "une femme"),
            ("assistant", ancien),
            ("user", "adulte, sur une plage"),
        ]);
        let t = tour(&ctx, &mut faux, &d).unwrap();
        assert_eq!(t.questions[0].choix, ["une plage", "un salon"]);
    }

    #[test]
    fn un_retour_a_la_ligne_d_un_ancien_prompt_ne_cache_rien() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let mut faux = Faux {
            reponses: Vec::new(),
            demandes: Vec::new(),
        };
        let d = demande(&[
            ("user", "une scène"),
            ("assistant", r#"{"prompt": "A garden.\nchildren playing"}"#),
            ("user", "nue"),
        ]);
        let refus = tour(&ctx, &mut faux, &d).unwrap_err();
        assert!(refus.starts_with("ERREUR AS-18"), "{refus}");
        assert!(faux.demandes.is_empty(), "rien ne part au LLM");
    }

    #[test]
    fn une_reponse_refusee_n_est_pas_renvoyee_au_llm_pour_la_redemander() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let mut faux = Faux {
            reponses: vec![
                "Here is a child for you".to_owned(),
                r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": null}"#.to_owned(),
            ],
            demandes: Vec::new(),
        };
        tour(&ctx, &mut faux, &demande(&[("user", "une femme nue")])).unwrap();
        assert!(!faux.demandes[1].messages.to_string().contains("child for you"));
    }

    #[test]
    fn demandes_refusees() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let mut faux = Faux {
            reponses: Vec::new(),
            demandes: Vec::new(),
        };
        assert!(tour(&ctx, &mut faux, &demande(&[("assistant", "x")])).is_err());
        let mut d = demande(&[("user", "x")]);
        d.forme = "dessin".into();
        assert!(tour(&ctx, &mut faux, &d).is_err());
        let mut d = demande(&[("user", "x")]);
        d.forme = "plan".into();
        assert_eq!(
            tour(&ctx, &mut faux, &d).unwrap_err(),
            "Quel plan de la séquence ?"
        );
        let mut d = demande(&[("user", "x")]);
        d.format = Some("5:4".into());
        assert!(tour(&ctx, &mut faux, &d).is_err());
        assert!(
            tour(
                &ctx,
                &mut faux,
                &demande(&[("user", "a twelve-year-old girl, nude")])
            )
            .unwrap_err()
            .starts_with("ERREUR AS-18")
        );
        assert!(faux.demandes.is_empty());
    }

    #[test]
    fn une_longue_reponse_du_llm_ne_bloque_pas_la_suite() {
        let reponse = format!("{{\"prompt\": \"{}\"}}", "x".repeat(2 * LONGUEUR_ECHANGE));
        let d = demande(&[("user", "un renard"), ("assistant", &reponse), ("user", ECRIRE)]);
        assert_eq!(verifier_demande(&d), Ok(()));
        // Ce que tape l'utilisateur reste borné.
        let trop = "x".repeat(LONGUEUR_ECHANGE + 1);
        assert!(verifier_demande(&demande(&[("user", &trop)])).is_err());
    }

    #[test]
    fn elagage_d_une_longue_conversation() {
        let long = "x".repeat(300);
        let echanges: Vec<Echange> = (0..8)
            .map(|i| Echange {
                role: if i % 2 == 0 { "user" } else { "assistant" }.to_owned(),
                content: long.clone(),
            })
            .collect();
        assert_eq!(elaguer(&echanges, 10_000).len(), 8);
        let court = elaguer(&echanges, 400);
        assert_eq!(court[0], echanges[0]);
        assert_eq!(court[1].role, "assistant");
        assert!(court.len() < 8);
        assert!(cadre_format(Some("1:1 (Square)"), "image").contains("square"));
        assert!(cadre_format(Some("9:16 (Portrait)"), "retouche").contains("cropped around its centre"));
        assert!(cadre_format(Some("16:9 (Widescreen)"), "sequence").contains("staging"));
        assert_eq!(cadre_format(None, "image"), "");
    }
    fn systeme(faux: &Faux) -> String {
        faux.demandes[0].messages[0]["content"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn retouche_et_clip() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        // Retouche : une consigne d'édition, les règles de la retouche, le cadre recadré.
        let mut faux = Faux {
            reponses: vec![r#"{"message": "Ok.", "fiche": {"Retouche": "ciel rouge"}, "questions": [], "prompt": "Make the sky red. Keep everything else unchanged."}"#.to_owned()],
            demandes: Vec::new(),
        };
        let mut d = demande(&[("user", "ciel rouge")]);
        d.forme = "retouche".into();
        d.format = Some("1:1 (Square)".into());
        let t = tour(&ctx, &mut faux, &d).unwrap();
        assert!(t.prompt.unwrap().starts_with("Make the sky red"));
        let sys = systeme(&faux);
        assert!(sys.contains("instruction-based image editing model") && sys.contains("Retouche, À garder"));
        assert!(sys.contains("cropped around its centre") && !sys.contains("Guide topics"));
        // Clip pour H3 : la réplique passe dans la balise <d>, le prompt en trois champs, la longueur selon la durée.
        let mut faux = Faux {
            reponses: vec![r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": "A fox looks up and says « Bonjour ». Wind in the trees."}"#.to_owned()],
            demandes: Vec::new(),
        };
        let mut d = demande(&[("user", ECRIRE)]);
        d.forme = "clip".into();
        d.workflow = Some("minimax_h3_t2v".into());
        d.duree = Some(8);
        let t = tour(&ctx, &mut faux, &d).unwrap();
        let p = t.prompt.unwrap();
        assert!(
            p.starts_with("integrated_multimodal_description:") && p.contains("<d>"),
            "{p}"
        );
        let sys = systeme(&faux);
        assert!(
            sys.contains("an 8-second video clip with sound")
                || sys.contains("a 8-second video clip with sound")
        );
        assert!(sys.contains("Caméra, Son, Réplique") && sys.contains("overall_soundscape"));
    }

    #[test]
    fn le_clip_garde_la_replique_et_la_musique() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        let reponse = r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": "A fox looks up and says « Salut ». Wind in the trees."}"#;
        let mut faux = Faux {
            reponses: vec![reponse.to_owned()],
            demandes: Vec::new(),
        };
        let mut d = demande(&[("user", ECRIRE)]);
        d.forme = "clip".into();
        d.workflow = Some("minimax_h3_t2v".into());
        d.duree = Some(8);
        d.replique = Some(" Bonjour ".into());
        d.musique = Some("piano lent".into());
        let t = tour(&ctx, &mut faux, &d).unwrap();
        let sys = systeme(&faux);
        assert!(sys.contains("line the character speaks: \"Bonjour\""));
        assert!(sys.contains("background music: piano lent"));
        // L'autre réplique est retirée, la sienne remise dans la balise de H3.
        let p = t.prompt.unwrap();
        let n = p.matches("<d>[French] Bonjour</d>").count();
        assert!(!p.contains("Salut") && n == 1, "{p}");
        let alertes = t.alertes.join(" | ");
        assert!(alertes.contains("inventée"), "{alertes}");
        // Trop longue, ou refusée par AS-18 : rien n'est demandé au LLM.
        d.replique = Some("a".repeat(301));
        let refus = tour(&ctx, &mut faux, &d).unwrap_err();
        assert_eq!(refus, "Réplique de 300 caractères au plus");
        d.replique = Some("a twelve-year-old girl, nude".into());
        let as18 = tour(&ctx, &mut faux, &d).unwrap_err();
        assert!(as18.starts_with("ERREUR AS-18"));
        assert_eq!(faux.demandes.len(), 1);
    }

    #[test]
    fn l_histoire_et_un_plan() {
        let temp = tempfile::tempdir().unwrap();
        let ctx = contexte(&temp);
        // Le fil de l'histoire : en français, sans règles de prompt.
        let mut faux = Faux {
            reponses: vec![
                r#"{"message": "Ok.", "fiche": {"Histoire": "un renard"}, "questions": [], "prompt": null}"#
                    .to_owned(),
            ],
            demandes: Vec::new(),
        };
        let mut d = demande(&[("user", "un renard dans la neige")]);
        d.forme = "sequence".into();
        tour(&ctx, &mut faux, &d).unwrap();
        let sys = systeme(&faux);
        assert!(
            sys.contains("the STORY of a short video sequence") && sys.contains("in French: the whole story")
        );
        assert!(sys.contains("staging") && !sys.contains("Guide topics"));
        // Un plan : ce que sait le découpage, et ses garde-fous sur le prompt écrit.
        let mut faux = Faux {
            reponses: vec![
                r#"{"message": "Voilà.", "fiche": {}, "questions": [], "prompt": "Cut: the fox runs away."}"#
                    .to_owned(),
            ],
            demandes: Vec::new(),
        };
        let sequence: DemandeDecoupage = serde_json::from_value(json!({
            "synopsis": "Un renard fuit la tempête.",
            "sujet": "personnage",
            "plans": [
                {"enchainement": "texte", "duree": 5, "note": "le renard dort"},
                {"enchainement": "couper", "duree": 8, "note": "le renard s'enfuit"},
            ],
            "plan": 1,
        }))
        .unwrap();
        let mut d = demande(&[("user", ECRIRE)]);
        d.forme = "plan".into();
        d.workflow = None;
        d.sequence = Some(sequence);
        let t = tour(&ctx, &mut faux, &d).unwrap();
        let p = t.prompt.unwrap();
        assert!(!p.to_lowercase().starts_with("cut"), "{p}");
        assert!(p.contains("fox runs away"));
        let sys = systeme(&faux);
        assert!(sys.contains("ONE shot of a video sequence: a 8-second clip"));
        assert!(sys.contains("Shots:") && sys.contains("Character rule:"));
    }
}
