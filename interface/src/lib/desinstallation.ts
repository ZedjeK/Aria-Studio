// « Désinstaller » (Paramètres) : les textes que le dialogue dit, tirés de ce que l'appli a fait ou va faire.

import type { BilanDesinstallation, InfosDesinstallation } from './api';

/** La phrase qui prévient que les moteurs, s'ils sont dans le dossier de données, partiraient avec lui. */
export function avertissementDonnees(infos: InfosDesinstallation): string | null {
  if (!infos.moteursDansLesDonnees) return null;
  return 'Le dossier de données contient aussi les moteurs (ComfyUI, llama-server) : ils sont effacés avec lui, et ils se retéléchargent longtemps.';
}

/** Ce que deviennent les données après la désinstallation. Ne dit jamais de supprimer un dossier où sont les modèles. */
export function suiteDonnees(bilan: BilanDesinstallation, infos: InfosDesinstallation): string {
  if (infos.modelesDansLesDonnees) {
    return bilan.donneesEffacees
      ? `Tes données (${bilan.donnees}) seront effacées une fois l'appli fermée, sauf tes modèles : ils restent dans ${infos.modeles}.`
      : `Tes données sont toujours dans ${bilan.donnees}, et tes modèles dans ${infos.modeles}.`;
  }
  return bilan.donneesEffacees
    ? `Tes données (${bilan.donnees}) seront effacées une fois l'appli fermée.`
    : `Tes données sont toujours dans ${bilan.donnees}.`;
}

/** La ligne d'état sous le bilan : ce qui reste à faire, ou que c'est fait. */
export function texteEtat(bilan: BilanDesinstallation): { texte: string; erreur: boolean } {
  if (bilan.etapes.some((e) => !e.reussie)) {
    return { texte: 'Une partie reste à faire à la main : le détail est ci-dessus.', erreur: true };
  }
  if (bilan.donneesEffacees) return { texte: "Tes données seront effacées quand l'appli se fermera.", erreur: false };
  if (bilan.aLaFermeture) return { texte: "programme\\ sera supprimé quand l'appli se fermera.", erreur: false };
  return { texte: 'Désinstallation faite.', erreur: false };
}
