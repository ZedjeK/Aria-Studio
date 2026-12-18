//! Les dates de Studio : l'heure locale, dans les formes déjà écrites sur disque et dans les noms de fichiers, que la
//! v2 écrivait aussi. Elles ne changent pas sans migration. `time` remplace `chrono`, qui n'est plus maintenu
//! (RUSTSEC-2026-0543), comme dans le socle.

use time::format_description::BorrowedFormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, PrimitiveDateTime};

/// Une date et une heure locales, sans décalage : c'est ce que Studio écrit.
pub(crate) type Date = PrimitiveDateTime;

const INSTANT: &[BorrowedFormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
const HORODATAGE: &[BorrowedFormatItem<'static>] =
    format_description!("[year][month][day]-[hour][minute][second]");
const HORODATAGE_FIN: &[BorrowedFormatItem<'static>] =
    format_description!("[year][month][day]-[hour][minute][second]-[subsecond digits:6]");
const DE_DOSSIER: &[BorrowedFormatItem<'static>] =
    format_description!("[year]-[month]-[day]_[hour][minute][second]");
const JOUR: &[BorrowedFormatItem<'static>] = format_description!("[year]-[month]-[day]");
const HEURE: &[BorrowedFormatItem<'static>] = format_description!("[hour]:[minute]:[second]");

/// Maintenant, à l'heure locale ; à l'heure UTC si Windows ne donne pas le décalage.
pub(crate) fn maintenant() -> Date {
    let la = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    PrimitiveDateTime::new(la.date(), la.time())
}

// Ces formes ne demandent que des champs qu'une date a toujours : le formatage ne peut pas échouer.
fn ecrire(date: Date, forme: &[BorrowedFormatItem<'static>]) -> String {
    date.format(forme).unwrap_or_default()
}

/// `2026-11-22T15:04:05` : la date d'une fiche ou d'une entrée.
pub(crate) fn instant(date: Date) -> String {
    ecrire(date, INSTANT)
}

/// `20261122-150405` : la tête d'un identifiant ou d'une copie.
pub(crate) fn horodatage(date: Date) -> String {
    ecrire(date, HORODATAGE)
}

/// `20261122-150405-000007` : à la microseconde, pour les copies des réglages.
pub(crate) fn horodatage_fin(date: Date) -> String {
    ecrire(date, HORODATAGE_FIN)
}

/// `2026-11-22_150405` : le nom d'un dossier ou d'un casting.
pub(crate) fn de_dossier(date: Date) -> String {
    ecrire(date, DE_DOSSIER)
}

/// `2026-11-22`.
pub(crate) fn jour(date: Date) -> String {
    ecrire(date, JOUR)
}

/// `15:04:05`.
pub(crate) fn heure(date: Date) -> String {
    ecrire(date, HEURE)
}

/// Relit ce qu'écrit [`instant`] ; rien pour toute autre forme.
pub(crate) fn lire_instant(texte: &str) -> Option<Date> {
    PrimitiveDateTime::parse(texte, INSTANT).ok()
}

/// Ce texte est-il un jour qui existe, sous la forme de [`jour`] ?
pub(crate) fn est_un_jour(texte: &str) -> bool {
    time::Date::parse(texte, JOUR).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn chaque_forme_reste_celle_deja_ecrite_sur_disque() {
        let date = datetime!(2026-01-02 03:04:05.000007);
        assert_eq!(instant(date), "2026-01-02T03:04:05");
        assert_eq!(horodatage(date), "20260102-030405");
        assert_eq!(horodatage_fin(date), "20260102-030405-000007");
        assert_eq!(de_dossier(date), "2026-01-02_030405");
        assert_eq!(jour(date), "2026-01-02");
        assert_eq!(heure(date), "03:04:05");
    }

    #[test]
    fn un_instant_ecrit_se_relit() {
        let date = datetime!(2026-11-22 15:04:05);
        assert_eq!(lire_instant(&instant(date)), Some(date));
        for autre in [
            "",
            "2026-11-22",
            "2026-11-22T15:04:05.5",
            "2026-11-22 15:04:05",
            "2026-13-01T00:00:00",
        ] {
            assert_eq!(lire_instant(autre), None, "{autre}");
        }
    }

    /// Sans cela, [`maintenant`] se replierait sur l'heure UTC sans que rien ne le dise.
    #[cfg(windows)]
    #[test]
    fn windows_donne_le_decalage_local() {
        assert!(OffsetDateTime::now_local().is_ok());
    }

    #[test]
    fn un_jour_qui_n_existe_pas_est_refuse() {
        assert!(est_un_jour("2028-02-29"));
        for autre in ["2026-02-29", "2026-2-9", "22/11/2026", ""] {
            assert!(!est_un_jour(autre), "{autre}");
        }
    }
}
