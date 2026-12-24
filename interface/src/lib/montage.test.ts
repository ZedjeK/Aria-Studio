import { describe, expect, it } from 'vitest';
import type { EstimationTournage, QualiteVideo } from './api';
import { dureeLisible, estimationClips, formulaireComplet, questionJeterVoix, texteEstimation } from './montage';

const compromis: QualiteVideo = {
  cle: 'compromis',
  nom: '0,6 MP',
  aide: 'compromis',
  megapixels: 0.6,
  steps: 12,
  estimationS: 170,
};

describe('Montage', () => {
  it('estime un tournage', () => {
    expect(estimationClips(compromis, 5, 1, 1.57)).toBe(170);
    expect(estimationClips(compromis, 5, 3, 1.57)).toBe(510);
    expect(Math.round(estimationClips(compromis, 15, 1, 1.57))).toBe(954);
  });

  it('dit le calcul dans son ordre', () => {
    const calcul: EstimationTournage = {
      source: 'calcul',
      clipS: 126,
      totalS: 378,
      nombre: 3,
      checkpoint: 'h3.safetensors',
      poidsGo: 19.5,
      steps: 12,
      aValider: false,
      vramLibreGo: 15.2,
      facteurVram: 0.74,
    };
    expect(texteEstimation(calcul, 510, '0,6 MP', 5)).toBe(
      '≈ 6 min sur ta carte : 15,2 Go de VRAM libre → 12 steps → modèle de 19,5 Go → 0,6 MP → 5 s → 3 clips de ≈ 2 min' +
        ' · à chaud, sans le chargement du modèle au premier clip',
    );
    expect(texteEstimation(null, 170, '0,6 MP', 5)).toContain("≈ 3 min sur ta carte (tableau d'origine");
    // Sans VRAM lue, le cœur a quand même tenu compte des steps du checkpoint.
    expect(texteEstimation({ ...calcul, source: 'tableau_d_origine', totalS: 340 }, 510, '0,6 MP', 5)).toContain('≈ 6 min');
  });

  it('écrit une durée', () => {
    expect(dureeLisible(45)).toBe('45 s');
    expect(dureeLisible(954)).toBe('16 min');
    expect(dureeLisible(3900)).toBe('1 h 05');
  });
});

describe('Voix', () => {
  it('demande avant de jeter une voix gardée ou un essai', () => {
    expect(questionJeterVoix({ nom: 'Maya' })?.texte).toContain('« Maya »');
    expect(questionJeterVoix({ nom: null })?.texte).toContain('cet essai');
  });
});

describe('Tourner un clip', () => {
  const complet = { prompt: 'A fox', seed: null, nombre: 1, nombreMax: 4, modele: 'h3.safetensors', mode: 'texte' as const, sources: 0 };

  it('attend un prompt, une seed lisible et le rush à animer', () => {
    expect(formulaireComplet(complet)).toBe(true);
    expect(formulaireComplet({ ...complet, prompt: ' ' })).toBe(false);
    expect(formulaireComplet({ ...complet, seed: undefined })).toBe(false);
    expect(formulaireComplet({ ...complet, mode: 'animer' })).toBe(false);
  });

  it('attend un nombre de clips permis et un checkpoint validé', () => {
    for (const nombre of [null, 0, 1.5, 5]) expect(formulaireComplet({ ...complet, nombre })).toBe(false);
    expect(formulaireComplet({ ...complet, modele: '' })).toBe(false);
  });
});
