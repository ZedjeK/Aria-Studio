// Une action à la fois : un double clic ne l'envoie pas deux fois.

/** Rend de quoi lancer une action ; tant qu'elle n'est pas finie, les suivantes sont ignorées. `occupe` suit l'état,
 * pour griser les boutons. */
export function unALaFois(occupe: (etat: boolean) => void = () => {}) {
  let enCours = false;
  return async (action: () => Promise<unknown>): Promise<void> => {
    if (enCours) return;
    enCours = true;
    occupe(true);
    try {
      await action();
    } finally {
      enCours = false;
      occupe(false);
    }
  };
}
