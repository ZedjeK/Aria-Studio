// Le brouillon du Scénario : ce que chaque atelier garde (son idée et son prompt final).

/** Le prompt final d'un atelier, et s'il a été écrit ou retouché (l'assemblage ne l'écrase alors plus). */
export interface FinalGarde {
  final: string;
  finalRetouche: boolean;
}

/** Le prompt final du brouillon relu. */
export function finalDuBrouillon(d: unknown): FinalGarde {
  if (typeof d === 'object' && d !== null && 'finalRetouche' in d && d.finalRetouche === true) {
    if ('final' in d && typeof d.final === 'string') return { final: d.final, finalRetouche: true };
  }
  return { final: '', finalRetouche: false };
}
