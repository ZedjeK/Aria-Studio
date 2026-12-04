// Le Plateau : textes et saisies, d'après ce que rend le cœur.

import type { ChoixLlm, ChoixWorkflow, Commande, EtatCommande, ModeReference, OptionsPlateau } from './api';

const LIBELLES: Record<EtatCommande, string> = {
  attente: 'en attente',
  en_cours: 'en cours',
  termine: 'terminée',
  erreur: 'en erreur',
  annule: 'annulée',
};

/** L'état d'une commande, en mots. */
export function libelleEtat(etat: EtatCommande): string {
  return LIBELLES[etat];
}

/** Vrai tant que la commande peut encore produire une image (elle s'annule alors). */
export function estActive(commande: Commande): boolean {
  return commande.etat === 'attente' || commande.etat === 'en_cours';
}

/** La plus grande seed proposée : un entier que JavaScript garde exact. */
export const SEED_MAX = Number.MAX_SAFE_INTEGER;

/**
 * La seed tapée : `null` si le champ est vide (tirée au hasard), un entier de 0 à SEED_MAX, ou `undefined` si la
 * saisie n'en est pas un.
 */
export function lireSeed(texte: string): number | null | undefined {
  const propre = texte.trim();
  if (propre === '') return null;
  if (!/^\d+$/.test(propre)) return undefined;
  const seed = Number(propre);
  return Number.isSafeInteger(seed) && seed <= SEED_MAX ? seed : undefined;
}

/** Le format proposé pour ce workflow : celui de ses réglages s'il est encore proposé, sinon le premier. */
export function formatInitial(options: OptionsPlateau, workflow: ChoixWorkflow | undefined): string {
  const regle = workflow?.format;
  if (regle && options.formats.includes(regle)) return regle;
  return options.formats[0] ?? '';
}

/** Le checkpoint proposé pour ce workflow : celui de ses réglages s'il est prêt, sinon le premier prêt. */
export function modeleInitial(workflow: ChoixWorkflow | undefined): string {
  if (!workflow) return '';
  const regle = workflow.modeleDefaut;
  if (regle && workflow.modeles.includes(regle)) return regle;
  return workflow.modeles[0] ?? '';
}

/** Le LLM proposé pour ce workflow : le sien s'il est installé, sinon le premier proposé. */
export function llmInitial(options: OptionsPlateau, workflowId: string): string {
  const sien = options.llmParWorkflow[workflowId];
  if (sien && options.llm.some((l) => l.fichier === sien)) return sien;
  return options.llm[0]?.fichier ?? '';
}

/** Le repère d'un LLM qui voit les images, à coller derrière son nom dans une liste ; rien s'il n'en voit pas. */
export function repereVision(choix: ChoixLlm): string {
  return choix.vision ? ' · 👁 voit les images' : '';
}

/** Ce qu'une commande montre : le prompt, ou l'idée tant que le LLM ne l'a pas réécrite. */
export function texteCommande(commande: Commande): string {
  return commande.prompt || commande.idee;
}

/** La liberté d'une variation, au moins et au plus (studio_coeur::workflows::LIBERTE). */
export const LIBERTE = { min: 0.05, max: 1, defaut: 0.6 };

/**
 * Les workflows proposés selon le départ : sans rushes, ceux du texte → image ; pour s'inspirer, ceux de la retouche qui
 * reçoivent des références et ne sont pas réservés à la Retouche ; pour redessiner, ceux qui savent le faire.
 */
export function workflowsPour(
  mode: ModeReference | null,
  options: OptionsPlateau,
  retouche: OptionsPlateau | null,
): ChoixWorkflow[] {
  if (mode === 'inspirer') return (retouche?.workflows ?? []).filter((w) => w.references > 0 && !w.reserveRetouche);
  if (mode === 'variation') return options.workflows.filter((w) => w.variation);
  return options.workflows;
}

/** Le nombre de rushes qu'on peut choisir : un pour redessiner, ce que reçoit le workflow pour s'inspirer. */
export function rushesMax(mode: ModeReference | null, workflow: ChoixWorkflow | undefined): number {
  if (mode === 'variation') return 1;
  if (mode === 'inspirer') return workflow?.references ?? 0;
  return 0;
}

/** Le nom d'un checkpoint sans son extension. */
export function nomCheckpoint(fichier: string): string {
  return fichier.replace(/\.safetensors$/i, '');
}

/** Les steps que dit la fiche, à proposer avant de valider un checkpoint. */
export function texteStepsSuggeres(steps: number[]): string {
  if (steps.length === 0) return 'La fiche ne dit rien de ses steps : essaie, puis ajuste.';
  const [defaut, ...autres] = steps;
  if (autres.length === 0) return `La fiche indique ${defaut} steps.`;
  return `La fiche indique ${defaut} steps par défaut, ${autres.join(' ou ')} recommandé.`;
}

/** L'avancement d'une commande, en une ligne. */
export function texteAvancement(commande: Commande): string {
  // Un casting compte ses générations (rangées dans data\bancs, pas parmi les créations).
  const casting = commande.type === 'casting';
  const faites = casting ? commande.fait : commande.images.length;
  const total = commande.nombre;
  const compte = total > 1 ? ` · ${faites}/${total} ${casting ? 'générations' : 'images'}` : '';
  if (commande.etat === 'en_cours') {
    const etape = commande.etape || 'Préparation';
    return `${etape} · ${Math.round(commande.progression * 100)} %${compte}`;
  }
  if (commande.etat === 'erreur') return commande.erreur ?? 'Erreur inconnue';
  return `${libelleEtat(commande.etat)}${compte}`;
}

/** Ce que le Plateau fait d'un envoi du Scénario qui demande de créer : lancer tout de suite, ou poser le prompt et
 * dire pourquoi la création attend (de quoi compléter, ou plusieurs images à confirmer d'un clic). */
export function lancementDuScenario(peutCreer: boolean, nombre: number): { lancer: boolean; message: string } {
  if (!peutCreer) {
    return {
      lancer: false,
      message: 'Prompt reçu, mais la création attend : complète ce qui manque, puis clique sur Créer.',
    };
  }
  if (nombre > 1) {
    return { lancer: false, message: `Prompt reçu : ${nombre} images sont demandées, clique sur Créer pour confirmer.` };
  }
  return { lancer: true, message: 'Prompt reçu : la création est lancée.' };
}
