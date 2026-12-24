// Les dossiers des Rushes et des Bobines : ce qu'on demande avant d'en supprimer un.

import type { GenreRushes } from './api';
import type { Question } from './scenario';

/** La question avant de supprimer un dossier ; null : on agit sans demander. */
export function questionSupprimerDossier(nom: string, genre: GenreRushes): Question | null {
  const gardes = genre === 'clips' ? 'Ses clips sont gardés' : 'Ses images sont gardées';
  return {
    titre: 'Supprimer le dossier',
    texte: `Supprimer le dossier « ${nom} » ? ${gardes}, dans Non rangés.`,
    bouton: 'Supprimer le dossier',
  };
}
