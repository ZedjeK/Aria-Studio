// « Désinstaller » (Paramètres) : les textes que le dialogue dit, tirés de ce que l'appli a fait ou va faire.

import type { BilanDesinstallation, InfosDesinstallation } from './api';

/** Ce que « Supprimer aussi mes données » emporterait avec le dossier de données, hors réglages, journal et secrets. */
export function contenuEmporte(infos: InfosDesinstallation): string[] {
  const emporte: string[] = [];
  if (infos.modelesDansLesDonnees) emporte.push('les modèles téléchargés');
  if (infos.moteursDansLesDonnees) emporte.push('les moteurs (ComfyUI, llama-server)');
  return emporte;
}

/** La phrase qui prévient que des modèles ou des moteurs, souvent de plusieurs dizaines de Go, partiraient aussi. */
export function avertissementDonnees(infos: InfosDesinstallation): string | null {
  const emporte = contenuEmporte(infos);
  if (emporte.length === 0) return null;
  return `Le dossier de données contient aussi ${emporte.join(' et ')} : ils sont effacés avec lui, et ils se retéléchargent longtemps.`;
}

/** Où sont les modèles quand ils sont rangés ailleurs : ils restent, et le dialogue le dit. */
export function modelesGardes(infos: InfosDesinstallation): string | null {
  return infos.modelesDansLesDonnees ? null : infos.modeles;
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
