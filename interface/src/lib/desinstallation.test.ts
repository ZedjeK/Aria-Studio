import { describe, expect, it } from 'vitest';
import type { BilanDesinstallation, InfosDesinstallation } from './api';
import { avertissementDonnees, contenuEmporte, modelesGardes, texteEtat } from './desinstallation';

const infos = (surcharge: Partial<InfosDesinstallation> = {}): InfosDesinstallation => ({
  nom: 'Aria Studio',
  donnees: 'C:\\Users\\moi\\.Aria-Studio',
  enFond: true,
  modeles: 'C:\\Users\\moi\\.Aria-Studio\\modeles',
  modelesDansLesDonnees: true,
  moteursDansLesDonnees: true,
  effacementPossible: true,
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
  it('cite les modèles et les moteurs qui vivent dans le dossier de données', () => {
    expect(contenuEmporte(infos())).toEqual(['les modèles téléchargés', 'les moteurs (ComfyUI, llama-server)']);
    expect(avertissementDonnees(infos())).toContain('les modèles téléchargés et les moteurs');
  });

  it('ne cite pas des modèles rangés ailleurs, et dit où ils restent', () => {
    const ailleurs = infos({ modelesDansLesDonnees: false, modeles: 'D:\\Modeles' });
    expect(contenuEmporte(ailleurs)).toEqual(['les moteurs (ComfyUI, llama-server)']);
    expect(modelesGardes(ailleurs)).toBe('D:\\Modeles');
    expect(modelesGardes(infos())).toBeNull();
  });

  it('ne prévient de rien quand rien de lourd ne part', () => {
    const rien = infos({ modelesDansLesDonnees: false, moteursDansLesDonnees: false });
    expect(avertissementDonnees(rien)).toBeNull();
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
