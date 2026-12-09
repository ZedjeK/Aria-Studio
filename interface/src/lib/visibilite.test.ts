import { beforeEach, describe, expect, it, vi, type Mock } from 'vitest';
import { ecouter, fenetreAffichee } from './api';
import { suivreVisibilite, type Page } from './visibilite';

vi.mock('./api', () => ({
  ecouter: vi.fn(),
  fenetreAffichee: vi.fn(),
}));

const ecouterImite = vi.mocked(ecouter);
const fenetreAfficheeImitee = vi.mocked(fenetreAffichee);

/** Une page dont on règle `hidden` et qui prévient ses abonnés, comme document. */
class PageImitee implements Page {
  hidden = false;
  readonly abonnes = new Set<() => void>();
  addEventListener(_type: 'visibilitychange', rappel: () => void): void {
    this.abonnes.add(rappel);
  }
  removeEventListener(_type: 'visibilitychange', rappel: () => void): void {
    this.abonnes.delete(rappel);
  }
  masquer(hidden: boolean): void {
    this.hidden = hidden;
    for (const rappel of this.abonnes) rappel();
  }
}

/** Ce que le cœur envoie par l'événement « visibilite », et le désabonnement rendu par l'écoute. */
let envoyer: (charge: unknown) => void;
let desabonner: Mock<() => void>;

/** Laisse passer les promesses en attente (écoute posée, réponse de fenetre_affichee). */
const attendre = (): Promise<void> => new Promise((fin) => setTimeout(fin, 0));

beforeEach(() => {
  vi.clearAllMocks();
  desabonner = vi.fn<() => void>();
  envoyer = () => {
    throw new Error('aucune écoute posée');
  };
  ecouterImite.mockImplementation((_evenement, rappel) => {
    envoyer = rappel;
    return Promise.resolve(desabonner);
  });
  fenetreAfficheeImitee.mockResolvedValue(true);
});

describe('suivreVisibilite', () => {
  it('écoute l’événement visibilite du cœur', () => {
    suivreVisibilite(new PageImitee(), () => {});
    expect(ecouterImite).toHaveBeenCalledWith('visibilite', expect.any(Function));
  });

  it('dit tout de suite que la fenêtre se voit', () => {
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    expect(rappel).toHaveBeenLastCalledWith(true);
  });

  it('met en pause quand la fenêtre est réduite ou rangée dans l’icône', async () => {
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    await attendre();
    envoyer(false);
    expect(rappel).toHaveBeenLastCalledWith(false);
  });

  it('reprend quand la fenêtre est ramenée', async () => {
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    await attendre();
    envoyer(false);
    envoyer(true);
    expect(rappel).toHaveBeenLastCalledWith(true);
  });

  it('démarre en pause quand la fenêtre est cachée au lancement', async () => {
    fenetreAfficheeImitee.mockResolvedValue(false);
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    await attendre();
    expect(rappel).toHaveBeenLastCalledWith(false);
  });

  it('garde l’événement plutôt qu’une réponse de départ arrivée après lui', async () => {
    let repondre: (affichee: boolean) => void = () => {};
    fenetreAfficheeImitee.mockReturnValue(new Promise((fin) => (repondre = fin)));
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    await attendre();
    envoyer(true);
    repondre(false);
    await attendre();
    expect(rappel).toHaveBeenLastCalledWith(true);
  });

  it('met en pause quand la page est masquée, même fenêtre affichée', async () => {
    const page = new PageImitee();
    const rappel = vi.fn();
    suivreVisibilite(page, rappel);
    await attendre();
    page.masquer(true);
    expect(rappel).toHaveBeenLastCalledWith(false);
    page.masquer(false);
    expect(rappel).toHaveBeenLastCalledWith(true);
  });

  it('reste en pause si la page revient alors que la fenêtre est toujours réduite', async () => {
    const page = new PageImitee();
    const rappel = vi.fn();
    suivreVisibilite(page, rappel);
    await attendre();
    envoyer(false);
    page.masquer(true);
    page.masquer(false);
    expect(rappel).toHaveBeenLastCalledWith(false);
  });

  it('ignore un événement dont la charge n’est pas un booléen', async () => {
    const rappel = vi.fn();
    suivreVisibilite(new PageImitee(), rappel);
    await attendre();
    rappel.mockClear();
    envoyer('reduite');
    envoyer(null);
    expect(rappel).not.toHaveBeenCalled();
  });

  it('suit la page seule quand le cœur ne répond pas', async () => {
    ecouterImite.mockRejectedValue(new Error('hors de Tauri'));
    fenetreAfficheeImitee.mockRejectedValue(new Error('hors de Tauri'));
    const page = new PageImitee();
    const rappel = vi.fn();
    suivreVisibilite(page, rappel);
    await attendre();
    expect(rappel).toHaveBeenLastCalledWith(true);
    page.masquer(true);
    expect(rappel).toHaveBeenLastCalledWith(false);
  });

  it('s’arrête : plus d’appel, écoutes retirées', async () => {
    const page = new PageImitee();
    const rappel = vi.fn();
    const arreter = suivreVisibilite(page, rappel);
    await attendre();
    arreter();
    rappel.mockClear();
    envoyer(false);
    page.masquer(true);
    expect(rappel).not.toHaveBeenCalled();
    expect(desabonner).toHaveBeenCalledOnce();
    expect(page.abonnes.size).toBe(0);
  });

  it('retire l’écoute posée après l’arrêt du suivi', async () => {
    const arreter = suivreVisibilite(new PageImitee(), () => {});
    arreter();
    await attendre();
    expect(desabonner).toHaveBeenCalledOnce();
  });
});
