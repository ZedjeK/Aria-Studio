// Ce que le LLM rend à une page qui a peut-être été quittée pendant qu'il écrivait : une page quittée est détruite, son
// résultat attend la suivante.

/** La boîte d'une page : la demande en cours, et les résultats à lui remettre. */
export function boite<D, R>() {
  let demande: D | null = null;
  let tour = 0;
  let attente: R[] = [];
  let destinataire: ((recu: R) => void) | null = null;
  let surFin: (() => void) | null = null;

  function livrer(recu: R): void {
    if (destinataire) destinataire(recu);
    else attente.push(recu);
  }

  return {
    livrer,
    /** La demande en cours, ou null : une page rouverte la reprend, ses boutons attendent. */
    enCours: (): D | null => demande,
    /** Ouvre une demande ; rend de quoi livrer son résultat, tant qu'elle n'a pas été oubliée. */
    commencer(nouvelle: D): (recu: R) => void {
      demande = nouvelle;
      const sien = tour;
      return (recu) => {
        if (sien === tour) livrer(recu);
      };
    },
    /** La demande est finie (réussie ou non) : la page affichée le sait. */
    finir(): void {
      demande = null;
      surFin?.();
    },
    /** La page a changé de travail : ce qui attend, et ce qui arrivera des demandes d'avant, ne la concerne plus. */
    oublier(): void {
      tour += 1;
      attente = [];
    },
    /** La page s'ouvre : elle reçoit ce qui l'attend, puis ce qui arrive. Rend de quoi se désabonner. */
    recevoir(surRecu: (recu: R) => void, fin: () => void = () => {}): () => void {
      destinataire = surRecu;
      surFin = fin;
      for (const recu of attente.splice(0)) surRecu(recu);
      return () => {
        if (destinataire !== surRecu) return;
        destinataire = null;
        surFin = null;
      };
    },
  };
}
