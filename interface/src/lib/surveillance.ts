// Les erreurs de la fenêtre vont au journal, comme avec la fenêtre du socle : une erreur JavaScript ou une promesse
// rejetée sans traitement. Le cœur en borne le nombre et la longueur.
import { messageErreur } from './api';

/** Écoute les erreurs de `cible` (la fenêtre) et les passe à `noter` ; renvoie de quoi arrêter d'écouter. */
export function suivreErreurs(cible: EventTarget, noter: (message: string) => void): () => void {
  const surErreur = (e: Event) => {
    const { message, filename, lineno } = e as ErrorEvent;
    noter(`${message} (${filename}:${lineno})`);
  };
  const surRejet = (e: Event) => noter(`promesse rejetée : ${messageErreur((e as PromiseRejectionEvent).reason)}`);
  cible.addEventListener('error', surErreur);
  cible.addEventListener('unhandledrejection', surRejet);
  return () => {
    cible.removeEventListener('error', surErreur);
    cible.removeEventListener('unhandledrejection', surRejet);
  };
}
