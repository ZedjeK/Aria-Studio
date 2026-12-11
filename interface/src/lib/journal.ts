// Le journal : le résultat que dit un bilan (la page Journal est celle du socle).

import type { Resultat } from './api';

/** Les marqueurs qui ouvrent un bilan dont le résultat n'est pas « ok » : les mêmes que `MARQUEURS` de coeur/src/journal.rs. */
const MARQUEURS: ReadonlyArray<readonly [string, Resultat]> = [
  ['[erreur]', 'erreur'],
  ['[en partie]', 'partiel'],
  ['[annulé]', 'annule'],
];

/** Un bilan du journal, le résultat à part. */
export interface BilanLu {
  resultat: Resultat;
  /** Le bilan sans son marqueur : « flux.gguf — connexion coupée ». */
  texte: string;
}

/**
 * Le résultat que dit un bilan, et le bilan sans son marqueur (journal::lire_bilan côté Rust). Un bilan sans marqueur,
 * comme ceux que note le socle lui-même, est « ok ».
 */
export function lireBilan(bilan: string): BilanLu {
  for (const [marqueur, resultat] of MARQUEURS) {
    if (!bilan.startsWith(marqueur)) continue;
    const reste = bilan.slice(marqueur.length);
    if (reste === '' || reste.startsWith(' ')) return { resultat, texte: reste.trimStart() };
  }
  return { resultat: 'ok', texte: bilan };
}
