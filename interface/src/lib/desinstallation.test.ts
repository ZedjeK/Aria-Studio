import { describe, expect, it } from 'vitest';
import type { BilanDesinstallation, InfosDesinstallation } from './api';
import { avertissementDonnees, suiteDonnees, texteEtat } from './desinstallation';

const infos = (surcharge: Partial<InfosDesinstallation> = {}): InfosDesinstallation => ({
  nom: 'Aria Studio',
  donnees: 'C:\\Users\\moi\\.Aria-Studio',
  enFond: true,
  modeles: 'C:\\Users\\moi\\.Aria-Studio\\modeles',
  modelesDansLesDonnees: true,
  moteursDansLesDonnees: true,
  effacementPossible: true,
  refusEffacement: null,
  ...surcharge,
});

const bilan = (surcharge: Partial<BilanDesinstallation> = {}): BilanDesinstallation => ({
  etapes: [{ etape: 'Raccourci du Bureau', reussie: true, bilan: 'retiré' }],
  donnees: 'C:\\Users\\moi\\.Aria-Studio',
  aLaFermeture: false,
  donneesEffacees: false,
  ...surcharge,
});

describe('ce que l’effacement des données emporte', () => {
  it('cite les moteurs du dossier de données, jamais les modèles', () => {
    expect(avertissementDonnees(infos())).toContain('les moteurs (ComfyUI, llama-server)');
    expect(avertissementDonnees(infos())).not.toContain('modèles');
  });

  it('ne prévient de rien quand rien de lourd ne part', () => {
    expect(avertissementDonnees(infos({ moteursDansLesDonnees: false }))).toBeNull();
  });
});

describe('suiteDonnees', () => {
  it('dit que les modèles restent quand les données s’effacent', () => {
    const texte = suiteDonnees(bilan({ donneesEffacees: true }), infos());
    expect(texte).toContain('sauf tes modèles');
    expect(texte).toContain('C:\\Users\\moi\\.Aria-Studio\\modeles');
  });

  it('ne conseille jamais de supprimer le dossier qui contient les modèles', () => {
    for (const donneesEffacees of [true, false]) {
      expect(suiteDonnees(bilan({ donneesEffacees }), infos())).not.toMatch(/supprime/i);
    }
  });

  it('ne parle pas de modèles rangés ailleurs', () => {
    const ailleurs = infos({ modelesDansLesDonnees: false, modeles: 'D:\\Modeles' });
    expect(suiteDonnees(bilan({ donneesEffacees: true }), ailleurs)).not.toContain('modèles');
  });
});

describe('texteEtat', () => {
  it('dit que c’est fait quand rien ne reste', () => {
    expect(texteEtat(bilan())).toEqual({ texte: 'Désinstallation faite.', erreur: false });
  });

  it('annonce la suppression de programme\\ à la fermeture', () => {
    const { texte, erreur } = texteEtat(bilan({ aLaFermeture: true }));
    expect(texte).toContain('programme\\ sera supprimé');
    expect(erreur).toBe(false);
  });

  it('annonce l’effacement des données à la fermeture, avant programme\\', () => {
    const { texte } = texteEtat(bilan({ aLaFermeture: true, donneesEffacees: true }));
    expect(texte).toContain('Tes données seront effacées');
  });

  it('signale en erreur une étape ratée, même si le reste est fait', () => {
    const rate = bilan({
      aLaFermeture: true,
      etapes: [
        { etape: 'Démarrage avec Windows', reussie: false, bilan: 'pas retiré : accès refusé' },
        { etape: 'Programme', reussie: true, bilan: 'sera supprimé une fois l’appli fermée' },
      ],
    });
    expect(texteEtat(rate)).toEqual({
      texte: 'Une partie reste à faire à la main : le détail est ci-dessus.',
      erreur: true,
    });
  });
});
