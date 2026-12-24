//! Les moteurs d'Aria ne lui survivent pas : chacun est rattaché à un « job » de Windows, que Windows ferme avec
//! Aria, même après un plantage ou un arrêt forcé, en arrêtant ce qu'il contient (et ce que ces processus ont lancé).
//! Hors de Windows : rien.

/// Rattache le moteur `pid` au job d'Aria. Sans effet si Windows refuse : l'arrêt ordinaire des moteurs reste.
#[cfg(windows)]
pub(crate) fn rattacher(pid: u32) {
    static TRAVAIL: std::sync::OnceLock<Option<windows_job::Travail>> = std::sync::OnceLock::new();
    if let Some(travail) = TRAVAIL.get_or_init(windows_job::Travail::nouveau) {
        travail.rattacher(pid);
    }
}

#[cfg(not(windows))]
pub(crate) fn rattacher(_pid: u32) {}

#[cfg(windows)]
mod windows_job {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
    use windows::core::PCWSTR;

    /// Un job sans nom, dont Aria tient le seul descripteur (gardé en entier : il passe d'un fil à l'autre).
    pub(super) struct Travail(usize);

    impl Travail {
        fn descripteur(&self) -> HANDLE {
            HANDLE(self.0 as *mut core::ffi::c_void)
        }

        pub(super) fn nouveau() -> Option<Self> {
            // SAFETY : ni attributs de sécurité (le descripteur n'est pas hérité) ni nom : aucun pointeur à garder.
            #[allow(unsafe_code)]
            let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.ok()?;
            let travail = Self(job.0 as usize);
            let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let taille = u32::try_from(size_of_val(&limites)).ok()?;
            // SAFETY : `limites` est la structure attendue pour cette classe, de la taille donnée, et vit pendant
            // l'appel, qui la copie.
            #[allow(unsafe_code)]
            unsafe {
                SetInformationJobObject(
                    travail.descripteur(),
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&limites).cast(),
                    taille,
                )
            }
            .ok()?;
            Some(travail)
        }

        /// Vrai si le processus est dans le job.
        pub(super) fn rattacher(&self, pid: u32) -> bool {
            // SAFETY : aucun pointeur ; le descripteur ouvert est refermé ci-dessous.
            #[allow(unsafe_code)]
            let Ok(processus) = (unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid) })
            else {
                return false;
            };
            // SAFETY : les deux descripteurs sont ouverts pendant l'appel.
            #[allow(unsafe_code)]
            let rattache = unsafe { AssignProcessToJobObject(self.descripteur(), processus) }.is_ok();
            // SAFETY : `processus` vient d'`OpenProcess` et n'est plus utilisé.
            #[allow(unsafe_code)]
            let _ = unsafe { CloseHandle(processus) };
            rattache
        }
    }

    impl Drop for Travail {
        fn drop(&mut self) {
            // SAFETY : le descripteur vient de `CreateJobObjectW` et n'est fermé qu'ici.
            #[allow(unsafe_code)]
            let _ = unsafe { CloseHandle(self.descripteur()) };
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::windows_job::Travail;
    use crate::local;

    #[test]
    fn fermer_le_job_arrete_le_moteur_rattache() {
        let temp = tempfile::tempdir().unwrap();
        let systeme = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let (_, journal) = local::journal(temp.path(), "essai").unwrap();
        // Un « moteur » qui durerait une minute.
        let arguments = ["-n", "60", "127.0.0.1"].map(std::ffi::OsString::from);
        let mut moteur = local::lancer(
            &systeme.join("System32").join("PING.EXE"),
            &arguments,
            None,
            &journal,
            &[],
        )
        .unwrap();
        let travail = Travail::nouveau().unwrap();
        assert!(travail.rattacher(moteur.id()));
        assert!(local::tourne(&mut moteur));
        drop(travail);
        let fin = Instant::now() + Duration::from_secs(10);
        while local::tourne(&mut moteur) && Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(50));
        }
        let survit = local::tourne(&mut moteur);
        local::arreter(&mut moteur);
        assert!(!survit, "le moteur survit à la fermeture du job");
    }
}
