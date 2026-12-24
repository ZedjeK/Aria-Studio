import { describe, expect, it } from 'vitest';
import { memoire } from './saisies';

describe('Saisies d’une page', () => {
  it('se retrouvent à la page rouverte, la dernière gardée', () => {
    const plateau = memoire<{ prompt: string }>();
    expect(plateau.lire()).toBeNull();
    plateau.garder({ prompt: 'un renard' });
    plateau.garder({ prompt: 'un renard roux' });
    expect(plateau.lire()).toEqual({ prompt: 'un renard roux' });
  });
});
