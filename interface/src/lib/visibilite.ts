// La fenêtre se voit-elle ? WebView2 laisse document.hidden à faux quand la fenêtre est réduite : le cœur le dit par
// l'événement « visibilite » et la commande fenetre_affichee (appli\src\visibilite.rs). Ce module combine les deux,
// pour que le fond animé se mette en pause quand personne ne le regarde (contrat, « Sobriété »).
import { ecouter, fenetreAffichee } from './api';

/** Ce que le suivi lit de la page : `document` dans la fenêtre, une imitation dans les tests. */
export interface Page {
  readonly hidden: boolean;
  addEventListener(type: 'visibilitychange', rappel: () => void): void;
  removeEventListener(type: 'visibilitychange', rappel: () => void): void;
}

/**
 * Appelle `rappel` tout de suite, puis à chaque changement : vrai quand la fenêtre se voit, faux quand elle est
 * réduite, rangée dans l'icône ou que la page est masquée. Sans réponse du cœur (banc d'essai hors de Tauri), seule
 * la page compte, et le fond tourne comme avant. Renvoie la fonction qui arrête le suivi.
 */
export function suivreVisibilite(page: Page, rappel: (visible: boolean) => void): () => void {
  let affichee = true;
  let signalRecu = false;
  let arrete = false;
  let desabonner: (() => void) | undefined;

  const signaler = (): void => {
    if (!arrete) rappel(!page.hidden && affichee);
  };
  page.addEventListener('visibilitychange', signaler);

  ecouter<unknown>('visibilite', (charge) => {
    if (typeof charge !== 'boolean') return;
    signalRecu = true;
    affichee = charge;
    signaler();
  })
    .then((fin) => {
      // Le suivi a pu s'arrêter avant que l'écoute ne soit posée : elle est retirée aussitôt.
      if (arrete) fin();
      else desabonner = fin;
    })
    .catch(() => {
      // Pas d'écoute possible : le fond suit la page seule. Rien à montrer, ce n'est que du décor.
    });

  fenetreAffichee()
    .then((reponse) => {
      // Un événement arrivé avant la réponse est plus récent qu'elle : il l'emporte.
      if (signalRecu || typeof reponse !== 'boolean') return;
      affichee = reponse;
      signaler();
    })
    .catch(() => {
      // Pas de réponse : le fond suit la page seule, comme ci-dessus.
    });

  signaler();
  return () => {
    arrete = true;
    page.removeEventListener('visibilitychange', signaler);
    desabonner?.();
  };
}
