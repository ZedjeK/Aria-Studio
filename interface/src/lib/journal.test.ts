import { describe, expect, it } from 'vitest';
import { lireBilan } from './journal';

describe('journal', () => {
  it('lit le résultat en tête d’un bilan, comme coeur/src/journal.rs', () => {
    expect(lireBilan('[erreur] flux.gguf — coupé')).toEqual({ resultat: 'erreur', texte: 'flux.gguf — coupé' });
    expect(lireBilan('[en partie] a')).toEqual({ resultat: 'partiel', texte: 'a' });
    expect(lireBilan('[annulé]')).toEqual({ resultat: 'annule', texte: '' });
  });

  it('prend pour « ok » un bilan sans marqueur, ou qui n’en est pas un', () => {
    expect(lireBilan('flux.gguf')).toEqual({ resultat: 'ok', texte: 'flux.gguf' });
    expect(lireBilan('service non démarré')).toEqual({ resultat: 'ok', texte: 'service non démarré' });
    expect(lireBilan('[erreurs] x')).toEqual({ resultat: 'ok', texte: '[erreurs] x' });
  });
});
