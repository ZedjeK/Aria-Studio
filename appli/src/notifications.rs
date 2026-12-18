//! Les notifications Windows de fin de rendu : une image, une retouche, un clip, une séquence ou un casting se
//! termine, et Windows le dit, même fenêtre réduite ou appli rangée dans son icône. Les mots sont dans le cœur
//! (`studio_coeur::notifications`) ; la notification elle-même, son réglage (`notifications` de `reglages.json`, la
//! case des Paramètres), son inscription auprès de Windows et le clic qui ramène la fenêtre sont ceux du socle
//! (`aria_coeur::fenetre::notifications`).
//!
//! Tout reste local : une notification Windows ne passe par aucun réseau.

use std::sync::{Arc, OnceLock};

use aria_coeur::fenetre::notifications::notifier;
use studio_coeur::notifications::annonce;
use studio_coeur::plateau::Commande;
use tauri::AppHandle;

/// L'appli une fois ouverte : la file du Plateau démarre avant la fenêtre, elle ne peut donc pas la tenir d'avance.
pub type Poignee = Arc<OnceLock<AppHandle>>;

/// À la fin d'une commande de la file : prévient l'utilisateur. Le socle ne montre rien si le réglage est décoché ou
/// si la fenêtre d'Aria est déjà devant lui (il voit alors la file) ; une annulation ne prévient pas.
pub fn prevenir(poignee: &Poignee, commande: &Commande) {
    let (Some(app), Some(annonce)) = (poignee.get(), annonce(commande)) else {
        return;
    };
    // Une notification qui ne part pas ne gâche pas le rendu : la création est faite, la file le montre, et le socle
    // note l'échec à son journal.
    let _ = notifier(app, &annonce.titre, &annonce.texte);
}
