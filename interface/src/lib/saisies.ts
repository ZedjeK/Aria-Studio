// Les saisies d'une page : elle est détruite quand on la quitte, et les retrouve ici en rouvrant. En mémoire seulement,
// tant que la fenêtre est ouverte.

/** La mémoire d'une page. */
export function memoire<T>() {
  let gardee: T | null = null;
  return {
    lire: (): T | null => gardee,
    garder: (saisies: T): void => {
      gardee = saisies;
    },
  };
}
