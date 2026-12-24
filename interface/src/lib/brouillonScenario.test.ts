import { describe, expect, it } from 'vitest';
import { finalDuBrouillon } from './brouillonScenario';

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
});
