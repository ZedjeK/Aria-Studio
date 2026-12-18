// Prépare la compilation Tauri : icône et version dans l'exe, et une autorisation par commande. Une commande absente
// de ces listes n'est pas appelable depuis l'interface, même si le code Rust l'expose.
//
// Les commandes du socle viennent du socle lui-même (DEP_ARIA_COEUR_COMMANDES, publiée par son build.rs) : l'appli
// ne liste que les siennes.

/// Les commandes de l'appli (main.rs, `generate_handler!`). Le préfixe `socle_` est réservé à celles du socle.
const COMMANDES_APPLI: &[&str] = &[
    "lire_moteurs",
    "lire_vram",
    "installer_moteur",
    "annuler_installation_moteur",
    "revenir_moteur",
    "liberer_carte",
    "choisir_comfyui",
    "options_plateau",
    "commander_image",
    "etat_modeles",
    "lire_telechargements",
    "telecharger_workflow",
    "installer_llm",
    "annuler_telechargement",
    "collection_modeles",
    "valider_steps_modele",
    "regler_lora",
    "oublier_reglage_lora",
    "jeter_modele",
    "corbeille_modeles",
    "restaurer_modele",
    "vider_corbeille_modeles",
    "familles_decouvrir",
    "chercher_modeles",
    "fichiers_depot",
    "preparer_lien",
    "telecharger_lien",
    "vignette_modele",
    "retrouver_sources",
    "etat_sources",
    "relire_lora",
    "sujets_scenario",
    "structure_scenario",
    "assembler_prompt",
    "ecrire_prompt_scenario",
    "traduire_precisions",
    "decouper_sequence",
    "proposer_directions",
    "expliquer_erreur",
    "etat_vision",
    "verifier_images",
    "choisir_meilleures",
    "relancer_avec_prompt",
    "annuler_ecriture",
    "lire_personnages",
    "enregistrer_personnage",
    "supprimer_personnage",
    "conversation_scenario",
    "usages_modeles",
    "definir_favori",
    "definir_llm_workflow",
    "etat_emplacements",
    "ouvrir_dossier",
    "parcourir_dossier",
    "choisir_dossier_modeles",
    "etat_cles",
    "enregistrer_cle",
    "supprimer_cle",
    "tester_cle",
    "etat_reglages",
    "modifier_reglages_llm",
    "modifier_reglages_workflow",
    "modifier_reglages_variante",
    "adapter_a_ma_machine",
    "recommander_workflow",
    "etat_securite",
    "essayer_securite",
    "ajouter_terme_securite",
    "retirer_terme_securite",
    "ajouter_temoin_securite",
    "retirer_temoin_securite",
    "options_retouche",
    "commander_retouche",
    "commander_agrandissement",
    "importer_image",
    "lire_commandes",
    "annuler_commande",
    "valider_checkpoint",
    "lire_rushes",
    "etat_rushes",
    "agir_rushes",
    "vider_corbeille",
    "creer_dossier",
    "renommer_dossier",
    "supprimer_dossier",
    "image_creation",
    "options_montage",
    "estimer_tournage",
    "commander_clip",
    "video_creation",
    "lire_voix",
    "essayer_voix",
    "garder_voix",
    "supprimer_voix",
    "importer_voix",
    "son_voix",
    "commande_mcp",
    "etat_assistant",
    "plan_assistant",
    "accepter_licences_assistant",
    "telecharger_assistant",
    "terminer_assistant",
    "essai_assistant",
    "lire_sequences",
    "creer_sequence",
    "modifier_sequence",
    "supprimer_sequence",
    "restaurer_sequence",
    "vider_corbeille_sequences",
    "tourner_sequence",
    "lire_castings",
    "lire_casting",
    "image_casting",
    "source_casting",
    "noter_casting",
    "reveler_casting",
    "favori_casting",
    "source_depuis_casting",
    "importer_source_casting",
    "source_casting_depuis_rush",
    "lancer_casting",
];

fn main() {
    let socle = std::env::var("DEP_ARIA_COEUR_COMMANDES").unwrap_or_default();
    let mut commandes: Vec<&'static str> = socle
        .split(',')
        .filter(|c| !c.is_empty())
        .map(|c| &*c.to_owned().leak())
        .collect();
    if commandes.is_empty() {
        // Un script de build signale son échec en s'arrêtant : cargo affiche le message.
        panic!("le socle (aria-coeur) n'a pas publié ses commandes");
    }
    commandes.extend_from_slice(COMMANDES_APPLI);
    let commandes = tauri_build::AppManifest::new().commands(commandes.leak());
    let attributs = tauri_build::Attributes::new().app_manifest(commandes);
    // Les bibliothèques de Windows se chargent depuis System32 : un fichier posé à côté de l'exe n'en prend pas la place.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    if let Err(erreur) = tauri_build::try_build(attributs) {
        panic!("préparation de Tauri impossible : {erreur:#}");
    }
}
