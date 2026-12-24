import { describe, expect, it } from 'vitest';
import { unALaFois } from './unALaFois';

describe('Une action à la fois', () => {
  it('ignore le second clic tant que la première n’est pas finie', async () => {
    const etats: boolean[] = [];
    const lancer = unALaFois((e) => etats.push(e));
    let envois = 0;
    let finir = () => {};
    const attente = new Promise<void>((resoudre) => (finir = resoudre));
    const envoyer = () => {
      envois += 1;
      return attente;
    };
    const premier = lancer(envoyer);
    const second = lancer(envoyer);
    finir();
    await Promise.all([premier, second]);
    expect(envois).toBe(1);
    expect(etats).toEqual([true, false]);
    await lancer(envoyer);
    expect(envois).toBe(2);
  });

  it('se libère quand l’action échoue', async () => {
    const lancer = unALaFois();
    await expect(lancer(() => Promise.reject(new Error('refusé')))).rejects.toThrow('refusé');
    let passee = false;
    await lancer(async () => void (passee = true));
    expect(passee).toBe(true);
  });
});
