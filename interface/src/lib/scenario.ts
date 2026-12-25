// Le Scénario : les règles des listes appliquées en direct pour guider le choix (le cœur fait foi à l'assemblage).
// Genre, âge (mineur), « Avec <sous-liste> », conditions, incompatibilités et remplacements sont des règles ; le
// filtre par origine (teint, yeux, nez) n'est qu'une aide, que « Toutes les options » lève.

import type { ChoixListes, OngletScenario, SousListeScenario, StructureScenario, ValeurListe } from './api';

export const ONGLETS: { id: OngletScenario; titre: string }[] = [
  { id: 'sujet', titre: 'Sujet' },
  { id: 'decor', titre: 'Décor et ambiance' },
  { id: 'scene', titre: 'Mise en scène' },
];

/** Le format que l'atelier Image envoie au LLM et au Plateau : celui qu'il a choisi si le Plateau le propose ; rien
 * pour un autre atelier, pour Redessiner (le format est celui de l'image) ou quand le modèle cible décide. */
export function formatDemande(
  atelier: string,
  depart: 'inspirer' | 'variation' | null,
  choisi: string,
  formats: string[],
): string | null {
  if (atelier !== 'image' || depart === 'variation') return null;
  return formats.includes(choisi) ? choisi : null;
}

/** L'âge de la majorité (comme le filtre AS-18). */
export const AGE_MAJORITE = 18;

/** Ce que les choix en cours disent du sujet. */
export interface ContexteListes {
  choix: ChoixListes;
  genre: 'femme' | 'homme' | null;
  mineur: boolean;
  /** Les familles de l'origine choisie (aide au choix). */
  familles: string[];
  /** « Toutes les options » : le filtre par origine est levé. */
  toutes: boolean;
}

function valeurDe(structure: StructureScenario, bloc: string, sousListe: string, nom: string): ValeurListe | undefined {
  return structure.blocs
    .find((b) => b.id === bloc)
    ?.groupes.flatMap((g) => g.sousListes)
    .find((s) => s.nom === sousListe)
    ?.valeurs.find((v) => v.nom === nom);
}

/** Le contexte des règles : genre, mineur (tranche ou âge précis) et familles de l'origine. */
export function contexteListes(
  structure: StructureScenario,
  choix: ChoixListes,
  age: number | null,
  toutes: boolean,
): ContexteListes {
  const perso = choix['personnage'] ?? {};
  const genreChoisi = perso['Genre']?.toLowerCase();
  const genre = genreChoisi === 'femme' || genreChoisi === 'homme' ? genreChoisi : null;
  const tranche = perso['Âge'] ? valeurDe(structure, 'personnage', 'Âge', perso['Âge']) : undefined;
  const origine = perso['Origine'] ? valeurDe(structure, 'personnage', 'Origine', perso['Origine']) : undefined;
  return {
    choix,
    genre,
    mineur: (tranche?.mineur ?? false) || (age !== null && age < AGE_MAJORITE),
    familles: origine?.familles ?? [],
    toutes,
  };
}

/** Une sous-liste se montre-t-elle ? Une sous-liste toute adulte disparaît pour un mineur ; une sous-liste à
 *  condition attend la valeur qui la permet (un motif de tatouage attend un tatouage). */
export function sousListeVisible(bloc: string, sl: SousListeScenario, ctx: ContexteListes): boolean {
  if (sl.adulte && ctx.mineur) return false;
  if (sl.condition) {
    const requise = ctx.choix[bloc]?.[sl.condition.sousListe] ?? '';
    return requise.toLowerCase().includes(sl.condition.contient);
  }
  return true;
}

/** Les valeurs proposées d'une sous-liste, d'après le genre, l'âge, « Avec » et l'origine. */
export function valeursProposees(bloc: string, sl: SousListeScenario, ctx: ContexteListes): ValeurListe[] {
  return sl.valeurs.filter((v) => {
    if (v.genre && ctx.genre && v.genre !== ctx.genre) return false;
    if (v.adulte && ctx.mineur) return false;
    for (const [reference, noms] of Object.entries(v.avec)) {
      const choisie = ctx.choix[bloc]?.[reference];
      if (choisie && !noms.includes(choisie)) return false;
    }
    if (!ctx.toutes && ctx.familles.length > 0 && v.origines.length > 0) {
      return v.origines.some((f) => ctx.familles.includes(f));
    }
    return true;
  });
}

/** Une valeur est-elle incompatible avec un choix déjà fait ? */
export function incompatible(
  structure: StructureScenario,
  choix: ChoixListes,
  bloc: string,
  sousListe: string,
  valeur: string,
): boolean {
  return structure.incompatibilites.some(([g, d]) => {
    const [gb, gs, gv] = g;
    const [db, ds, dv] = d;
    if (gb === bloc && gs === sousListe && gv === valeur) return choix[db]?.[ds] === dv;
    if (db === bloc && ds === sousListe && dv === valeur) return choix[gb]?.[gs] === gv;
    return false;
  });
}

/** Pose un choix (vide : le retire) ; une valeur qui en remplace d'autres (une robe, le Bas) les retire. */
export function poserChoix(
  structure: StructureScenario,
  choix: ChoixListes,
  bloc: string,
  sousListe: string,
  valeur: string,
): ChoixListes {
  const suivant: ChoixListes = { ...choix, [bloc]: { ...(choix[bloc] ?? {}) } };
  const dansBloc = suivant[bloc] ?? {};
  if (valeur === '') {
    delete dansBloc[sousListe];
  } else {
    dansBloc[sousListe] = valeur;
    for (const cible of valeurDe(structure, bloc, sousListe, valeur)?.remplace ?? []) delete dansBloc[cible];
  }
  suivant[bloc] = dansBloc;
  return suivant;
}

/** Le nombre de choix faits dans un onglet. */
export function choixDansOnglet(structure: StructureScenario, choix: ChoixListes, onglet: OngletScenario): number {
  let n = 0;
  for (const b of structure.blocs) {
    for (const g of b.groupes) {
      if (g.onglet !== onglet) continue;
      for (const s of g.sousListes) if (choix[b.id]?.[s.nom]) n += 1;
    }
  }
  return n;
}

/** Les choix gardés en brouillon, s'ils ont la bonne forme : {sujet: {bloc: {sous-liste: valeur}}}. */
export function choixDuBrouillon(v: unknown): Record<string, ChoixListes> {
  const sortie: Record<string, ChoixListes> = {};
  if (typeof v !== 'object' || v === null) return sortie;
  for (const [sujet, blocs] of Object.entries(v)) {
    if (typeof blocs !== 'object' || blocs === null) continue;
    const parBloc: ChoixListes = {};
    for (const [bloc, listes] of Object.entries(blocs)) {
      if (typeof listes !== 'object' || listes === null) continue;
      const valeurs: Record<string, string> = {};
      for (const [sl, valeur] of Object.entries(listes)) if (typeof valeur === 'string') valeurs[sl] = valeur;
      parBloc[bloc] = valeurs;
    }
    sortie[sujet] = parBloc;
  }
  return sortie;
}

/** L'aide du départ d'un atelier (« 1 · Départ » de la v2) : ce que font ses images. */
export function aideReference(
  atelier: 'image' | 'retouche' | 'clip' | 'sequence',
  depart: 'inspirer' | 'variation' | null,
  max: number,
): string {
  if (atelier === 'retouche') {
    return "L'image à retoucher : le LLM la regarde pour écrire une consigne qui lui correspond. Le masque se dessine ensuite dans la page Retouche.";
  }
  if (atelier === 'clip') return "Le rush à animer : il devient la première image du clip. Sans lui, le clip part du texte seul.";
  if (atelier === 'sequence') {
    return 'Le personnage de référence de la séquence (facultatif) : son visage et sa tenue tiennent sur les plans.';
  }
  if (depart === 'inspirer') {
    return (
      `Tes images sont des ingrédients : le modèle d'édition les regarde et compose une nouvelle scène (format libre). ` +
      `Jusqu'à ${max} images. Cite-les par numéro dans ton idée (« la femme de l'image 1 sur le dragon de l'image 2 »). ` +
      "Le LLM écrit le prompt en gardant ce que chaque image montre, sauf si tu demandes de le changer."
    );
  }
  if (depart === 'variation') {
    return (
      "Ton image est le point de départ : le modèle la redessine en partie. Composition, sujets et style sont gardés, " +
      "ton idée dit ce qui change. La Liberté du Plateau décide de la force : plus elle monte, plus l'image change."
    );
  }
  return "Pas d'image : le modèle crée tout à partir de ton idée et de tes compléments (sujet, décor, mise en scène).";
}

/** Ce qu'on demande avant d'agir sur ce qui ne se récupère pas. */
export interface Question {
  titre: string;
  texte: string;
  bouton: string;
}

/** La question avant d'enregistrer ou de supprimer un personnage ; null : rien n'est perdu, on agit. */
export function questionPersonnage(action: 'enregistrer' | 'supprimer', nom: string, noms: string[]): Question | null {
  // Le cœur retire les blancs autour du nom et tient compte de la casse.
  const propre = nom.trim();
  if (!noms.includes(propre)) return null;
  if (action === 'enregistrer') {
    return {
      titre: 'Remplacer un personnage',
      texte: `« ${propre} » est déjà enregistré : remplacer ses choix et son âge par ceux d'aujourd'hui ? Les anciens ne se récupèrent pas.`,
      bouton: 'Remplacer',
    };
  }
  return {
    titre: 'Supprimer un personnage',
    texte: `Supprimer « ${propre} » de tes personnages enregistrés ? Il ne se récupère pas.`,
    bouton: 'Supprimer',
  };
}

/** La question avant « Tout réinitialiser » ; null : il n'y a rien à perdre. */
export function questionReinitialiser(saisie: {
  choix: ChoixListes;
  age: number | null;
  texte: string;
  precisions: string;
  finalRetouche: boolean;
}): Question | null {
  const complements =
    Object.values(saisie.choix).some((bloc) => Object.keys(bloc).length > 0) ||
    saisie.age !== null ||
    saisie.texte.trim() !== '' ||
    saisie.precisions.trim() !== '';
  if (!complements && !saisie.finalRetouche) return null;
  const prompt = saisie.finalRetouche ? " Ton prompt final, écrit ou retouché, est remplacé par l'assemblage." : '';
  return {
    titre: 'Tout réinitialiser',
    texte: `Effacer les compléments de ce sujet : listes, âge précis, texte dans l'image et précisions ?${prompt}`,
    bouton: 'Réinitialiser',
  };
}

/** Ce qu'il manque quand l'atelier attend une image. */
export function texteImageManquante(atelier: 'image' | 'retouche' | 'clip', depart: 'inspirer' | 'variation' | null): string {
  if (atelier === 'retouche') return "Choisis l'image à retoucher.";
  if (atelier === 'clip') return 'Choisis le rush à animer.';
  return depart === 'variation' ? "Choisis l'image à redessiner." : 'Choisis au moins une image de référence.';
}

/**
 * Ce que le Scénario dit à la place d'une liste « Modèle cible » vide ; `null` s'il y a de quoi choisir, si les listes
 * ne sont pas encore lues (`proposes` à `null`), ou pour l'atelier Séquence, qui le dit lui-même.
 */
export function texteSansModele(
  atelier: 'image' | 'retouche' | 'clip' | 'sequence',
  depart: 'inspirer' | 'variation' | null,
  proposes: number | null,
  images: number,
): string | null {
  if (atelier === 'sequence' || proposes === null || proposes > 0) return null;
  if (atelier === 'clip') return 'Aucun modèle vidéo prêt.';
  if (atelier === 'retouche') return 'Aucun modèle de retouche prêt.';
  if (images > 0 && depart === 'inspirer') {
    return "Aucun modèle prêt ne reçoit d'images de référence : il faut Qwen-Image 2.1 Edit.";
  }
  if (images > 0 && depart === 'variation') return 'Aucun modèle prêt ne sait redessiner une image.';
  return "Aucun modèle d'image prêt.";
}
