// « 💬 M'aider à préciser » : la conversation gardée par l'interface, et ce qui en repart vers le LLM.

import type { EchangeConversation, FormeConversation, TourConversation } from './api';
import { PLANS_MAX } from './decoupage';

/** Le message qui demande d'écrire le prompt (comme le cœur). */
export const ECRIRE = 'ÉCRIS LE PROMPT';

/** Un message affiché : ce que tu as écrit, ou un tour du LLM. */
export type MessageConversation = { role: 'user'; texte: string } | { role: 'assistant'; tour: TourConversation };

/** Les échanges envoyés au LLM : tes messages tels quels, ses tours tels qu'il les a rendus (JSON). */
export function echanges(messages: MessageConversation[]): EchangeConversation[] {
  return messages.map((m) => (m.role === 'user' ? { role: 'user', content: m.texte } : { role: 'assistant', content: m.tour.brut }));
}

/** La réponse à une question à choix, telle qu'elle part. */
export function reponse(question: string, choix: string): string {
  return `${question} → ${choix}`;
}

/** Un tour en arrière : la conversation d'avant ta dernière réponse (et celle du LLM qui l'a suivie). */
export function unTourEnArriere(messages: MessageConversation[]): MessageConversation[] {
  const sans = messages.at(-1)?.role === 'assistant' ? messages.slice(0, -1) : messages;
  return sans.at(-1)?.role === 'user' ? sans.slice(0, -1) : sans;
}

/** ↻ Réessayer : la conversation d'avant la dernière réponse du LLM, et le message qui la demandait. */
export function pourReessayer(messages: MessageConversation[]): { avant: MessageConversation[]; texte: string } | null {
  if (messages.at(-1)?.role !== 'assistant') return null;
  const demande = messages.at(-2);
  if (demande?.role !== 'user') return null;
  return { avant: messages.slice(0, -2), texte: demande.texte };
}

/** ✎ Modifier : le message n° `i` revient dans le champ ; la conversation reprend juste avant lui. */
export function pourModifier(
  messages: MessageConversation[],
  i: number,
): { avant: MessageConversation[]; texte: string } | null {
  const m = messages[i];
  if (m?.role !== 'user' || m.texte === ECRIRE) return null;
  return { avant: messages.slice(0, i), texte: m.texte };
}

/** « Compris : » ce que le LLM a noté au dernier tour (rien tant qu'il n'a pas répondu). */
export function comprisDernier(messages: MessageConversation[]): { nom: string; valeur: string }[] {
  const dernier = messages.at(-1);
  return dernier?.role === 'assistant' ? dernier.tour.fiche : [];
}

/** ✕ sur une puce « Compris » : la demande qui part au LLM pour qu'il l'oublie. */
export function demandeRetrait(nom: string, valeur: string): string {
  return `Retire ça de ce que tu as compris : ${nom} : ${valeur}`;
}

/** Le texte d'un message à copier : ce que tu as écrit, ou ce que le LLM a dit (avec le prompt, s'il en a écrit un). */
export function texteACopier(m: MessageConversation): string {
  if (m.role === 'user') return m.texte;
  return m.tour.prompt ?? m.tour.message;
}

/** Le dernier prompt écrit dans la conversation, s'il y en a un. */
export function dernierPrompt(messages: MessageConversation[]): string | null {
  for (let i = messages.length - 1; i >= 0; i -= 1) {
    const m = messages[i];
    if (m?.role === 'assistant' && m.tour.prompt) return m.tour.prompt;
  }
  return null;
}

function estTour(v: unknown): v is TourConversation {
  if (typeof v !== 'object' || v === null) return false;
  return (
    'message' in v &&
    typeof v.message === 'string' &&
    'brut' in v &&
    typeof v.brut === 'string' &&
    'fiche' in v &&
    Array.isArray(v.fiche) &&
    'questions' in v &&
    Array.isArray(v.questions) &&
    'prompt' in v &&
    (typeof v.prompt === 'string' || v.prompt === null)
  );
}

/** Une conversation gardée, si elle a la bonne forme (sinon, rien). */
export function conversationGardee(v: unknown): MessageConversation[] {
  if (!Array.isArray(v)) return [];
  const sortie: MessageConversation[] = [];
  for (const m of v) {
    if (typeof m !== 'object' || m === null || !('role' in m)) return [];
    if (m.role === 'user' && 'texte' in m && typeof m.texte === 'string') {
      sortie.push({ role: 'user', texte: m.texte });
    } else if (m.role === 'assistant' && 'tour' in m && estTour(m.tour)) {
      // Un tour gardé avant les alertes n'en a pas.
      const brutes: unknown = 'alertes' in m.tour ? m.tour.alertes : undefined;
      const lues = Array.isArray(brutes) ? brutes.filter((a: unknown): a is string => typeof a === 'string') : [];
      sortie.push({ role: 'assistant', tour: { ...m.tour, alertes: lues } });
    } else {
      return [];
    }
  }
  return sortie;
}

/** Où la conversation d'un atelier est gardée : une par atelier, une par plan d'une séquence (l'image garde la clé
 * d'avant les autres ateliers). */
export function cleConversation(forme: FormeConversation, plan: number | null = null): string {
  if (forme === 'image') return 'aria-scenario-conversation';
  if (forme === 'plan') return `aria-scenario-conversation-plan-${plan ?? 0}`;
  return `aria-scenario-conversation-${forme}`;
}

/** Les conversations des plans suivent leur plan : `renumeroter` rend le nouveau rang (0 = le premier) de celui qui
 * était au rang donné, ou null s'il disparaît (sa conversation aussi). */
export function rangerConversations(
  stockage: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>,
  renumeroter: (rang: number) => number | null,
): void {
  const avant = Array.from({ length: PLANS_MAX }, (_, k) => stockage.getItem(cleConversation('plan', k)));
  avant.forEach((_, k) => stockage.removeItem(cleConversation('plan', k)));
  avant.forEach((gardee, k) => {
    const rang = gardee === null ? null : renumeroter(k);
    if (gardee !== null && rang !== null) stockage.setItem(cleConversation('plan', rang), gardee);
  });
}

/** Le message tapé et pas encore envoyé de la conversation `cle`. */
export function lireSaisie(stockage: Pick<Storage, 'getItem'>, cle: string): string {
  try {
    return stockage.getItem(cle) ?? '';
  } catch {
    return '';
  }
}

/** Garde ce message (vide : rien à garder). L'interface le range le temps de la fenêtre, sous la clé de sa conversation :
 * `rangerConversations` le fait suivre son plan. */
export function garderSaisie(stockage: Pick<Storage, 'setItem' | 'removeItem'>, cle: string, texte: string): void {
  try {
    if (texte === '') stockage.removeItem(cle);
    else stockage.setItem(cle, texte);
  } catch {
    // stockage indisponible : le message vaut tant que la page reste ouverte
  }
}

/** Une réponse attendue du LLM. Sa conversation change de clé si son plan bouge ; elle survit à la page quittée. */
export interface Attente {
  /** null : son plan a été supprimé, la réponse ne va nulle part. */
  cle: string | null;
  /** La conversation à montrer : avec le message parti, puis avec la réponse (ou comme avant, après un échec). */
  messages: MessageConversation[];
  /** Après un échec, le message à remettre dans le champ. */
  rendu: string | null;
}

/** Les réponses attendues, et les pages à prévenir quand elles arrivent. */
export function attentesConversation() {
  const enAttente = new Set<Attente>();
  const ecoutes = new Set<(attente: Attente) => void>();
  return {
    commencer(cle: string, messages: MessageConversation[]): Attente {
      const attente: Attente = { cle, messages, rendu: null };
      enAttente.add(attente);
      return attente;
    },
    /** La réponse attendue de cette conversation : une page rouverte la reprend. */
    pour: (cle: string): Attente | undefined => [...enAttente].find((a) => a.cle === cle),
    /** Comme `rangerConversations`, pour les réponses pas encore arrivées. */
    renumeroter(renumeroter: (rang: number) => number | null): void {
      for (const attente of enAttente) {
        const rang = Array.from({ length: PLANS_MAX }, (_, k) => cleConversation('plan', k)).indexOf(attente.cle ?? '');
        if (rang < 0) continue;
        const neuf = renumeroter(rang);
        attente.cle = neuf === null ? null : cleConversation('plan', neuf);
      }
    },
    finir(attente: Attente): void {
      enAttente.delete(attente);
      for (const ecoute of ecoutes) ecoute(attente);
    },
    ecouter(ecoute: (attente: Attente) => void): () => void {
      ecoutes.add(ecoute);
      return () => void ecoutes.delete(ecoute);
    },
  };
}
