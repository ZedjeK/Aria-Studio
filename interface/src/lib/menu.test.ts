import { describe, expect, it } from 'vitest';
import type { EtatMoteur } from './api';
import { detailVram, fractionVram, pastillesEtat, pastillesMoteurs, texteVram } from './menu';

describe('pastilles de l’état en direct', () => {
  const moteur = (id: string, statut: EtatMoteur['statut'], occupe = false): EtatMoteur => ({
    id,
    nom: id,
    role: '',
    facultatif: false,
    dossier: '',
    version: '1',
    versionInstallee: statut === 'absent' ? null : '1',
    statut,
    chemin: '',
    externe: false,
    precedente: false,
    aTelecharger: 0,
    occupe,
    prerequis: null,
  });

  describe('pastilles des moteurs', () => {
    it('attend la lecture avant de conclure', () => {
      expect(pastillesMoteurs(null)).toEqual([
        { nom: 'ComfyUI', detail: 'lecture…', ton: 'repos' },
        { nom: 'LLM', detail: 'lecture…', ton: 'repos' },
      ]);
    });

    it('montre un moteur installé au repos, ou en marche quand un programme écoute', () => {
      const repos = pastillesMoteurs([moteur('comfyui', 'a_jour'), moteur('llama', 'a_jour'), moteur('llama-prism', 'a_jour')]);
      expect(repos.map((p) => [p.detail, p.ton])).toEqual([
        ['au repos', 'repos'],
        ['au repos', 'repos'],
      ]);
      const marche = pastillesMoteurs([moteur('comfyui', 'a_jour', true), moteur('llama', 'a_jour'), moteur('llama-prism', 'a_jour', true)]);
      expect(marche.map((p) => [p.detail, p.ton])).toEqual([
        ['en marche', 'actif'],
        ['en marche', 'actif'],
      ]);
    });

    it('signale un moteur absent, et garde le LLM au repos si une seule variante est installée', () => {
      const p = pastillesMoteurs([moteur('comfyui', 'absent'), moteur('llama', 'absent'), moteur('llama-prism', 'a_jour')]);
      expect(p[0]).toEqual({ nom: 'ComfyUI', detail: 'à installer', ton: 'attention' });
      expect(p[1]).toEqual({ nom: 'LLM', detail: 'au repos', ton: 'repos' });
      expect(pastillesMoteurs([])[0]?.ton).toBe('attention');
    });

    it('prend le ComfyUI de l’utilisateur pour un moteur installé', () => {
      expect(pastillesMoteurs([moteur('comfyui', 'externe')])[0]).toEqual({ nom: 'ComfyUI', detail: 'au repos', ton: 'repos' });
    });
  });

  describe('VRAM en fond des pastilles', () => {
    it('remplit la part utilisée de la VRAM totale', () => {
      expect(fractionVram({ utiliseeGo: 8, totaleGo: 16 })).toBe(0.5);
      expect(fractionVram({ utiliseeGo: 0, totaleGo: 16 })).toBe(0);
    });

    it('ne dépasse jamais le bloc entier', () => {
      expect(fractionVram({ utiliseeGo: 20, totaleGo: 16 })).toBe(1);
      expect(texteVram({ utiliseeGo: 20, totaleGo: 16 })).toBe('16 Go sur 16 Go');
      expect(detailVram({ utiliseeGo: 20, totaleGo: 16 })).toBe('16 / 16 Go');
    });

    it('dit « 9,8 Go sur 16 Go » pour la jauge, sans « ,0 » inutile', () => {
      expect(texteVram({ utiliseeGo: 9.8, totaleGo: 16 })).toBe('9,8 Go sur 16 Go');
      expect(texteVram({ utiliseeGo: 9.8, totaleGo: 15.99 })).toBe('9,8 Go sur 16 Go');
      expect(texteVram({ utiliseeGo: 0.04, totaleGo: 24 })).toBe('0 Go sur 24 Go');
    });

    it('dit « 9,8 / 16 Go » dans la pastille', () => {
      expect(detailVram({ utiliseeGo: 9.8, totaleGo: 16 })).toBe('9,8 / 16 Go');
      expect(detailVram({ utiliseeGo: 0.04, totaleGo: 24 })).toBe('0 / 24 Go');
    });

    it('ne montre rien sans lecture, jamais un chiffre supposé', () => {
      expect(fractionVram(null)).toBeNull();
      expect(texteVram(null)).toBeNull();
      expect(detailVram(null)).toBeNull();
      expect(fractionVram({ utiliseeGo: 3, totaleGo: 0 })).toBeNull();
      expect(texteVram({ utiliseeGo: 3, totaleGo: 0 })).toBeNull();
      expect(fractionVram({ utiliseeGo: Number.NaN, totaleGo: 16 })).toBeNull();
      expect(texteVram({ utiliseeGo: -1, totaleGo: 16 })).toBeNull();
      expect(detailVram({ utiliseeGo: -1, totaleGo: 16 })).toBeNull();
    });
  });

  describe('toutes les pastilles', () => {
    const marche = [moteur('comfyui', 'a_jour', true), moteur('llama', 'a_jour')];

    it('met la VRAM en fond des moteurs et la dit dans une pastille à part', () => {
      const pastilles = pastillesEtat(marche, { utiliseeGo: 8, totaleGo: 16 });
      expect(pastilles.map((p) => p.nom)).toEqual(['ComfyUI', 'LLM', 'VRAM']);
      expect(pastilles[0]?.remplissage).toBe(0.5);
      expect(pastilles[1]?.remplissage).toBe(0.5);
      expect(pastilles[2]).toEqual({ nom: 'VRAM', detail: '8 / 16 Go', ton: 'repos' });
    });

    it('n’ajoute ni fond ni pastille sans lecture de la carte', () => {
      const pastilles = pastillesEtat(marche, null);
      expect(pastilles.map((p) => p.nom)).toEqual(['ComfyUI', 'LLM']);
      expect(pastilles.every((p) => !('remplissage' in p))).toBe(true);
    });
  });
});

describe('pastillesEtat, carte attendue', () => {
  it('dit en tête qu’Aria attend la carte, et pourquoi', () => {
    const attente = { moteur: 'ComfyUI', vramGo: 6.2, seuilGo: 3.5, depuisS: 10 };
    expect(pastillesEtat(null, null, attente)[0]).toEqual({
      nom: 'Attend la carte',
      detail: "6,2 Go pris par d'autres applis (3,5 au plus)",
      ton: 'attention',
    });
  });

  it('ne dit rien quand rien n’attend', () => {
    expect(pastillesEtat(null, null, null).map((p) => p.nom)).not.toContain('Attend la carte');
  });
});
