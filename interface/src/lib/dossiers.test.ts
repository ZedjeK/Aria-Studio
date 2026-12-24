import { describe, expect, it } from 'vitest';
import { questionSupprimerDossier } from './dossiers';

describe('Suppression d’un dossier', () => {
  it('se confirme, en disant que ce qu’il contient est gardé', () => {
    const images = questionSupprimerDossier('Renards', 'images');
    expect(images?.texte).toContain('« Renards »');
    expect(images?.texte).toContain('Ses images sont gardées');
    expect(images?.bouton).toBe('Supprimer le dossier');
    expect(questionSupprimerDossier('Essais', 'clips')?.texte).toContain('Ses clips sont gardés');
  });
});
