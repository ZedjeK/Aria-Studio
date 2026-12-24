import { describe, expect, it } from 'vitest';
import { finalDuBrouillon, passerAtelier, poserFinal, type EtatAteliers } from './brouillonScenario';

const ateliers: EtatAteliers = {
  atelier: 'image',
  courant: { idee: 'un renard', final: '', finalRetouche: false },
  autres: {},
};

describe('Brouillon du Scénario', () => {
  it('rend le prompt final écrit ou retouché', () => {
    const brouillon: unknown = JSON.parse(JSON.stringify({ idee: 'un renard', final: 'A red fox', finalRetouche: true }));
    expect(finalDuBrouillon(brouillon)).toEqual({ final: 'A red fox', finalRetouche: true });
  });

  it('laisse l’assemblage refaire un prompt jamais retouché', () => {
    expect(finalDuBrouillon({ final: 'A fox', finalRetouche: false })).toEqual({ final: '', finalRetouche: false });
    expect(finalDuBrouillon(null)).toEqual({ final: '', finalRetouche: false });
    expect(finalDuBrouillon({ final: 12, finalRetouche: true })).toEqual({ final: '', finalRetouche: false });
  });

  it('pose le prompt écrit dans l’atelier qui l’a demandé, pas dans celui ouvert depuis', () => {
    const surClip = passerAtelier(ateliers, 'clip');
    const apres = poserFinal(surClip, 'image', 'A red fox');
    expect(apres.courant.final).toBe('');
    expect(passerAtelier(apres, 'image').courant).toEqual({ idee: 'un renard', final: 'A red fox', finalRetouche: true });
    expect(poserFinal(ateliers, 'image', 'A fox').courant.final).toBe('A fox');
  });

  it('garde l’idée d’image quand on passe à la Séquence et qu’on revient', () => {
    const sequence = passerAtelier(ateliers, 'sequence');
    expect(passerAtelier(sequence, 'image').courant).toEqual(ateliers.courant);
    expect(passerAtelier(ateliers, 'image')).toBe(ateliers);
  });
});
