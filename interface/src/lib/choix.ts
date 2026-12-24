// Les choix d'une page quand ses listes sont relues (retour dans la fenêtre, page rouverte).

/** Le checkpoint, le format et le LLM choisis ; une chaîne vide : rien. */
export interface ChoixPage {
  modele: string;
  format: string;
  llm: string;
}

/** Garde les choix de l'utilisateur tant qu'ils sont proposés ; sinon, ceux par défaut. */
export function garderChoix(avant: ChoixPage, proposes: Record<keyof ChoixPage, string[]>, defauts: ChoixPage): ChoixPage {
  const garder = (cle: keyof ChoixPage) => (proposes[cle].includes(avant[cle]) ? avant[cle] : defauts[cle]);
  return { modele: garder('modele'), format: garder('format'), llm: garder('llm') };
}
