//! Les boîtes de dialogue de Windows, pour ce qui doit être dit hors de toute fenêtre de l'appli : l'appli ne peut
//! pas démarrer, ou un avertissement au moment de se relancer.

use studio_coeur::identite;

/// Affiche pourquoi l'appli n'a pas pu démarrer.
#[cfg(windows)]
pub fn afficher(message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::HSTRING;

    let titre = HSTRING::from(identite::NOM);
    let texte = HSTRING::from(format!("{} n'a pas pu démarrer.\n\n{message}", identite::NOM));
    // SAFETY : les deux textes sont des HSTRING valides jusqu'à la fin de l'appel ; aucune fenêtre parente.
    #[allow(unsafe_code)]
    unsafe {
        MessageBoxW(None, &texte, &titre, MB_OK | MB_ICONERROR);
    }
}

/// Hors de Windows (tests, outils) : sur la sortie d'erreur.
#[cfg(not(windows))]
pub fn afficher(message: &str) {
    eprintln!("{} n'a pas pu démarrer : {message}", identite::NOM);
}

/// Ce que dit l'appli quand l'exe a été lancé depuis l'aperçu du zip : pourquoi, et quoi faire.
fn texte_decompresser() -> String {
    format!(
        "{} doit d'abord être décompressé.\n\n\
         L'exe a été lancé depuis l'aperçu du zip : Windows n'en a extrait que l'exe, sans les fichiers livrés à \
         côté de lui. Ferme cette fenêtre, fais un clic droit sur le zip, « Extraire tout », puis lance l'exe du \
         dossier obtenu : il te proposera de s'installer.",
        identite::NOM
    )
}

/// L'exe a été lancé depuis l'aperçu du zip : le dit, puis l'appli s'arrête.
#[cfg(windows)]
pub fn decompresser_d_abord() {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    use windows::core::HSTRING;

    let titre = HSTRING::from(identite::NOM);
    let texte = HSTRING::from(texte_decompresser());
    // SAFETY : comme pour `afficher`.
    #[allow(unsafe_code)]
    unsafe {
        MessageBoxW(None, &texte, &titre, MB_OK | MB_ICONINFORMATION);
    }
}

/// Hors de Windows : sur la sortie d'erreur.
#[cfg(not(windows))]
pub fn decompresser_d_abord() {
    eprintln!("{}", texte_decompresser());
}

/// Le texte de la boîte d'un plantage.
fn texte_plantage(ligne: &str) -> String {
    format!(
        "{} s'est arrêtée sur une erreur interne.\n\n{ligne}\n\nLe Journal la garde : relance l'appli, puis « Copier le \
         diagnostic » (Paramètres) pour la signaler.",
        identite::NOM
    )
}

/// Dit que l'appli s'arrête sur une erreur interne (une panique), avec la ligne notée au journal.
#[cfg(windows)]
pub fn plantage(ligne: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::HSTRING;

    let titre = HSTRING::from(identite::NOM);
    let texte = HSTRING::from(texte_plantage(ligne));
    // SAFETY : comme pour `afficher`.
    #[allow(unsafe_code)]
    unsafe {
        MessageBoxW(None, &texte, &titre, MB_OK | MB_ICONERROR);
    }
}

/// Hors de Windows : sur la sortie d'erreur.
#[cfg(not(windows))]
pub fn plantage(ligne: &str) {
    eprintln!("{}", texte_plantage(ligne));
}

/// Prévient d'un problème qui n'empêche pas de continuer (un raccourci non créé, par exemple).
#[cfg(windows)]
pub fn avertir(message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    use windows::core::HSTRING;

    let titre = HSTRING::from(identite::NOM);
    let texte = HSTRING::from(message);
    // SAFETY : comme pour `afficher`.
    #[allow(unsafe_code)]
    unsafe {
        MessageBoxW(None, &texte, &titre, MB_OK | MB_ICONWARNING);
    }
}

/// Hors de Windows : sur la sortie d'erreur.
#[cfg(not(windows))]
pub fn avertir(message: &str) {
    eprintln!("{} : {message}", identite::NOM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_texte_d_un_plantage_dit_la_ligne_et_quoi_faire() {
        let texte = texte_plantage("index hors limites (src/x.rs:12)");
        assert!(texte.contains("index hors limites (src/x.rs:12)"), "{texte}");
        assert!(texte.contains("Copier le diagnostic"), "{texte}");
    }

    #[test]
    fn le_texte_pour_decompresser_dit_quoi_faire() {
        let texte = texte_decompresser();
        assert!(texte.contains(identite::NOM), "{texte}");
        assert!(texte.contains("Extraire tout"), "{texte}");
        assert!(texte.contains("aperçu du zip"), "{texte}");
    }
}
