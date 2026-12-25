// Les pastilles de l'état en direct d'Aria Studio, en haut à droite des pages (composant EtatDirect du socle).
import type { Pastille } from 'aria-interface';
import type { Attente, EtatMoteur, Vram } from './api';

/**
 * Les pastilles des moteurs : ComfyUI et le LLM (llama.cpp, officiel ou PrismML). Un moteur en marche est « actif », un
 * moteur installé qui attend est « au repos » (Aria le lance au besoin), un moteur absent est « à regarder ». `null` :
 * l'état n'est pas encore lu.
 */
export function pastillesMoteurs(moteurs: EtatMoteur[] | null): Pastille[] {
  const pastille = (nom: string, parmi: EtatMoteur[] | undefined): Pastille => {
    if (!parmi) return { nom, detail: 'lecture…', ton: 'repos' };
    if (parmi.some((m) => m.occupe)) return { nom, detail: 'en marche', ton: 'actif' };
    if (parmi.length === 0 || parmi.every((m) => m.statut === 'absent')) {
      return { nom, detail: 'à installer', ton: 'attention' };
    }
    return { nom, detail: 'au repos', ton: 'repos' };
  };
  const comfy = moteurs?.filter((m) => m.id === 'comfyui');
  const llm = moteurs?.filter((m) => m.id.startsWith('llama'));
  return [pastille('ComfyUI', comfy), pastille('LLM', llm)];
}

/** Une lecture de VRAM n'est utilisable que si les deux valeurs existent et que la carte a une mémoire. */
function vramLisible(vram: Vram | null): vram is Vram {
  return (
    vram !== null &&
    Number.isFinite(vram.utiliseeGo) &&
    Number.isFinite(vram.totaleGo) &&
    vram.totaleGo > 0 &&
    vram.utiliseeGo >= 0
  );
}

/**
 * La part de VRAM utilisée, de 0 à 1 : le fond orangé des pastilles ComfyUI et LLM, dont le bloc entier représente la
 * VRAM totale, et la jauge de Réglages. `null` sans lecture : pas de fond, jamais une part supposée.
 */
export function fractionVram(vram: Vram | null): number | null {
  if (!vramLisible(vram)) return null;
  return Math.min(1, vram.utiliseeGo / vram.totaleGo);
}

/** Des Go à la française, au dixième, sans « ,0 » inutile : 9,8 ou 16. */
function enGo(valeur: number): string {
  return valeur.toFixed(1).replace('.', ',').replace(/,0$/, '');
}

/** La VRAM en clair pour la jauge de Réglages : « 9,8 Go sur 16 Go ». `null` sans lecture. */
export function texteVram(vram: Vram | null): string | null {
  if (!vramLisible(vram)) return null;
  return `${enGo(Math.min(vram.utiliseeGo, vram.totaleGo))} Go sur ${enGo(vram.totaleGo)} Go`;
}

/** La VRAM en clair dans la pastille du haut, où la place est comptée : « 9,8 / 16 Go ». `null` sans lecture. */
export function detailVram(vram: Vram | null): string | null {
  if (!vramLisible(vram)) return null;
  return `${enGo(Math.min(vram.utiliseeGo, vram.totaleGo))} / ${enGo(vram.totaleGo)} Go`;
}

/** Pendant qu'un moteur attend que les autres applis rendent la carte : le dire, et pourquoi. */
function pastilleAttente(attente: Attente): Pastille {
  // 22 signes au plus : au-delà, la pastille coupe son détail.
  return { nom: 'Attend la carte', detail: `${enGo(attente.vramGo)} Go pris ailleurs`, ton: 'attention' };
}

/**
 * Toutes les pastilles de l'état en direct : l'attente de la carte s'il y en a une, puis les moteurs, avec la VRAM de
 * la carte en fond (le bloc entier de la pastille est la VRAM totale), puis la VRAM en clair. Sans lecture de la carte
 * (pas de NVIDIA), ni fond ni pastille de VRAM.
 */
export function pastillesEtat(
  moteurs: EtatMoteur[] | null,
  vram: Vram | null,
  attente: Attente | null = null,
): Pastille[] {
  const attend = attente ? [pastilleAttente(attente)] : [];
  const remplissage = fractionVram(vram);
  const lisible = detailVram(vram);
  const engins = pastillesMoteurs(moteurs).map((p): Pastille => (remplissage === null ? p : { ...p, remplissage }));
  if (lisible === null) return [...attend, ...engins];
  return [...attend, ...engins, { nom: 'VRAM', detail: lisible, ton: 'repos' }];
}
