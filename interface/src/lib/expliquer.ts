// « Expliquer une erreur » : la cause connue d'Aria (aussitôt, sans LLM), sinon l'analyse du LLM, et les remèdes
// concrets dans l'appli (studio_coeur::expliquer).

import type { Certitude, Explication } from './api';
import { lireBilan } from './journal';

/** La certitude, telle qu'on la lit. */
export function libelleCertitude(certitude: Certitude): string {
  const libelles: Record<Certitude, string> = {
    sure: 'Cause sûre',
    probable: 'Cause probable',
    possible: 'Cause possible',
    inconnue: 'Cause inconnue',
  };
  return libelles[certitude];
}

/** D'où vient l'explication : une cause connue d'Aria, l'analyse d'un LLM (sans « .gguf »), ou rien. */
export function libelleSource(e: Pick<Explication, 'source' | 'llm'>): string {
  if (e.source === 'base') return 'Cause connue d’Aria';
  if (e.source === 'llm') return e.llm ? `Analyse du LLM ${e.llm.replace(/\.gguf$/i, '')}` : 'Analyse du LLM';
  return 'Aucune cause connue';
}

/**
 * Le message d'une opération du Journal à expliquer : sa précision (ce qui suit le premier « — » du bilan), sinon ce
 * sur quoi elle portait.
 */
export function erreurDuJournal(op: { type: string; bilan: string }): string {
  const { texte } = lireBilan(op.bilan);
  const coupure = texte.indexOf(' — ');
  const detail = coupure >= 0 ? texte.slice(coupure + 3).trim() : '';
  return detail ? detail : `${op.type} · ${texte}`;
}
