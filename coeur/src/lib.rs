//! Le cœur d'Aria Studio : ce que toute appli Aria doit tenir, sans rien qui dépende de l'interface.
//!
//! Tout ici se teste sur n'importe quel système, sauf les accès à Windows (registre, DPAPI), marqués
//! `cfg(windows)` et testés par la CI Windows.

pub mod assistant;
pub mod carte;
pub mod casting;
pub mod catalogue;
pub mod cles;
pub mod collection;
pub mod comfy;
pub mod comfy_serveur;
pub mod conversation;
mod copie;
pub mod creations;
pub mod decoupage;
pub mod decouvrir;
pub mod demarrage;
pub mod diagnostic;
pub mod directions;
pub mod emplacements;
pub mod estimation;
pub mod expliquer;
pub mod fiches;
pub mod garde;
pub mod gguf;
pub mod h3;
pub mod identite;
pub mod images;
pub mod installation;
pub mod installations;
pub mod journal;
pub mod listes;
pub mod llama;
pub mod llama_serveur;
pub mod llm;
pub mod local;
pub mod mcp;
pub mod mises_a_jour;
pub mod modeles;
pub mod modeles_gardes;
pub mod montage;
pub mod moteurs;
pub mod notifications;
pub mod optimiseur;
pub mod orchestrateur;
pub mod paliers;
pub mod personnages;
pub mod plateau;
pub mod pont_v2;
pub mod presence;
pub mod prompt;
pub mod reglages;
pub mod reglages_fins;
pub mod reprise;
pub mod retouche;
pub mod retrouver;
pub mod rushes;

pub mod scenario;
pub mod securite;
pub mod securite_reglages;
pub mod sequences;
pub mod suggestions;
pub mod telechargement;
pub mod usage_commun;
pub mod usages;
pub mod verification;
pub mod voix;
pub mod workflows;

// Du socle partagé du dépôt modèle (`aria-coeur`) : le dossier de données, les secrets et les erreurs du cœur.
pub use aria_coeur::{Dossier, Erreur, donnees, sauvegardes, secrets};
pub use reglages::{Reglages, ReglagesFond, Vitesse};

use std::path::PathBuf;

/// Raccourci pour une erreur de fichier : celui du socle (`Erreur::fichier`) n'est pas public.
pub(crate) fn erreur_fichier(
    action: &'static str,
    chemin: impl Into<PathBuf>,
    source: std::io::Error,
) -> Erreur {
    Erreur::Fichier {
        action,
        chemin: chemin.into(),
        source,
    }
}
