import { describe, expect, it } from 'vitest';
import type { ReglagesFond } from './api';
import { bornes, dureePassage, IMAGES_PAR_SECONDE, imageADessiner, modeFond, tirage } from './fond';

const fond = (r: Partial<ReglagesFond> = {}): ReglagesFond => ({
  actif: true,
  vitesse: 'normale',
  minimum: 2,
  maximum: 5,
  ...r,
});

describe('modeFond', () => {
  it('est coupé si le réglage le désactive', () => {
    expect(modeFond(fond({ actif: false }), true, true)).toBe('coupe');
  });
  it('est coupé si Windows demande moins d’animations', () => {
    expect(modeFond(fond(), true, false)).toBe('coupe');
  });
  it('est en pause quand la fenêtre est cachée', () => {
    expect(modeFond(fond(), false, true)).toBe('pause');
  });
  it('tourne sinon', () => {
    expect(modeFond(fond(), true, true)).toBe('actif');
  });
});

describe('dureePassage', () => {
  it('suit la vitesse', () => {
    expect(dureePassage('lente')).toBe(14_000);
    expect(dureePassage('normale')).toBe(7_000);
    expect(dureePassage('rapide')).toBe(3_500);
  });
});

describe('bornes et tirage', () => {
  it('ramène les bornes entre 1 et 12 et les remet dans l’ordre', () => {
    expect(bornes(fond({ minimum: 40, maximum: -3 }))).toEqual({ minimum: 1, maximum: 12 });
    expect(bornes(fond({ minimum: 8, maximum: 4 }))).toEqual({ minimum: 4, maximum: 8 });
  });
  it('tire entre minimum et maximum compris', () => {
    expect(tirage(fond(), () => 0)).toBe(2);
    expect(tirage(fond(), () => 0.999_999)).toBe(5);
    expect(tirage(fond({ minimum: 3, maximum: 3 }), () => 0.5)).toBe(3);
  });
});

/** Nombre d'images dessinées en une seconde sur un écran à `hz` images par seconde. */
function imagesEnUneSeconde(hz: number): number {
  let derniere: number | undefined;
  let dessinees = 0;
  for (let i = 0; i < hz; i++) {
    const maintenant = (i * 1000) / hz;
    if (imageADessiner(maintenant, derniere)) {
      derniere = maintenant;
      dessinees++;
    }
  }
  return dessinees;
}

describe('imageADessiner', () => {
  it('dessine la première image', () => {
    expect(imageADessiner(123, undefined)).toBe(true);
  });
  it('attend un trentième de seconde entre deux images', () => {
    expect(imageADessiner(1016.7, 1000)).toBe(false);
    expect(imageADessiner(1033.3, 1000)).toBe(true);
  });
  it('dessine au retour de la fenêtre, après une longue pause', () => {
    expect(imageADessiner(60_000, 1000)).toBe(true);
  });
  it('dessine 30 images par seconde sur un écran à 60 Hz', () => {
    expect(imagesEnUneSeconde(60)).toBe(IMAGES_PAR_SECONDE);
  });
  it('ne dépasse jamais 30 images par seconde sur un écran rapide', () => {
    for (const hz of [75, 120, 144, 240]) {
      const n = imagesEnUneSeconde(hz);
      expect(n).toBeLessThanOrEqual(IMAGES_PAR_SECONDE);
      expect(n).toBeGreaterThanOrEqual(24);
    }
  });
  it('dessine chaque image sur un écran à 30 Hz', () => {
    expect(imagesEnUneSeconde(30)).toBe(30);
  });
});
