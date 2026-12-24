import { describe, expect, it } from 'vitest';
import { boite } from './livraisons';

describe('Livraisons', () => {
  it('garde pour la page suivante un résultat arrivé après son départ', () => {
    const b = boite<string, string>();
    const vus: string[] = [];
    const quitter = b.recevoir((r) => vus.push(r));
    b.livrer('ouverte');
    quitter();
    b.livrer('après le départ');
    expect(vus).toEqual(['ouverte']);
    b.recevoir((r) => vus.push(r));
    expect(vus).toEqual(['ouverte', 'après le départ']);
  });
});

describe('Demande en cours', () => {
  it('se reprend à la page suivante, qui apprend sa fin', () => {
    const b = boite<string, string>();
    b.commencer('ecrire');
    expect(b.enCours()).toBe('ecrire');
    let fini = 0;
    b.recevoir(
      () => {},
      () => (fini += 1),
    );
    b.finir();
    expect(b.enCours()).toBeNull();
    expect(fini).toBe(1);
  });

  it('une demande oubliée ne livre plus rien', () => {
    const b = boite<string, string>();
    const livrer = b.commencer('tout');
    livrer('déjà en attente');
    b.oublier();
    livrer('arrivé trop tard');
    const vus: string[] = [];
    b.recevoir((r) => vus.push(r));
    expect(vus).toEqual([]);
  });
});
