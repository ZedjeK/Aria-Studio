// Le brouillon du Scénario : ce que chaque atelier garde (son idée et son prompt final).

export type Atelier = 'image' | 'retouche' | 'clip' | 'sequence';

export interface Brouillon {
  idee: string;
  final: string;
  finalRetouche: boolean;
}

/** L'atelier affiché, ses champs, et le brouillon des autres. */
export interface EtatAteliers {
  atelier: Atelier;
  courant: Brouillon;
  autres: Record<string, Brouillon>;
}

const VIDE: Brouillon = { idee: '', final: '', finalRetouche: false };

/** Change d'atelier : celui qu'on quitte garde son idée et son prompt final, celui qu'on ouvre retrouve les siens. */
export function passerAtelier(etat: EtatAteliers, nouveau: Atelier): EtatAteliers {
  if (nouveau === etat.atelier) return etat;
  return {
    atelier: nouveau,
    courant: etat.autres[nouveau] ?? VIDE,
    autres: { ...etat.autres, [etat.atelier]: etat.courant },
  };
}

/** Pose le prompt écrit par le LLM dans l'atelier qui l'a demandé, même si un autre est affiché depuis. */
export function poserFinal(etat: EtatAteliers, pour: Atelier, final: string): EtatAteliers {
  if (pour === etat.atelier) return { ...etat, courant: { ...etat.courant, final, finalRetouche: true } };
  const brouillon = etat.autres[pour] ?? VIDE;
  return { ...etat, autres: { ...etat.autres, [pour]: { ...brouillon, final, finalRetouche: true } } };
}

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
