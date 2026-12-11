import { describe, expect, it } from 'vitest';
import { suivreErreurs } from './surveillance';

const evenement = (type: string, champs: Record<string, unknown>) => Object.assign(new Event(type), champs);

describe('suivreErreurs', () => {
  it('note une erreur avec son endroit et une promesse rejetée avec sa raison', () => {
    const cible = new EventTarget();
    const notees: string[] = [];
    suivreErreurs(cible, (m) => notees.push(m));
    cible.dispatchEvent(evenement('error', { message: 'x est indéfini', filename: 'index.js', lineno: 12 }));
    cible.dispatchEvent(evenement('unhandledrejection', { reason: 'commande refusée' }));
    expect(notees).toEqual(['x est indéfini (index.js:12)', 'promesse rejetée : commande refusée']);
  });

  it('ne note plus rien une fois arrêté', () => {
    const cible = new EventTarget();
    const notees: string[] = [];
    const arreter = suivreErreurs(cible, (m) => notees.push(m));
    arreter();
    cible.dispatchEvent(evenement('error', { message: 'trop tard', filename: 'a.js', lineno: 1 }));
    expect(notees).toEqual([]);
  });
});
