<!--
  La désinstallation, posée sur la page des Paramètres : ce qui sera retiré, puis le bilan étape par étape. Les données
  restent, et le dialogue dit où elles sont, sauf si l'utilisateur coche « Supprimer aussi mes données » : la case dit
  alors ce qui part avec elles (les modèles et les moteurs, s'ils sont dans le dossier de données).
-->
<script lang="ts">
  import { desinstaller, fermerApresDesinstallation, messageErreur } from '../lib/api';
  import type { BilanDesinstallation, InfosDesinstallation } from '../lib/api';
  import ASavoir from '../lib/composants/ASavoir.svelte';
  import Bouton from '../lib/composants/Bouton.svelte';
  import Dialogue from '../lib/composants/Dialogue.svelte';
  import Panneau from '../lib/composants/Panneau.svelte';
  import { avertissementDonnees, modelesGardes, texteEtat } from '../lib/desinstallation';

  interface Props {
    infos: InfosDesinstallation;
    fermer: () => void;
  }

  let { infos, fermer }: Props = $props();
  let enCours = $state(false);
  let bilan = $state<BilanDesinstallation | null>(null);
  let etat = $state('');
  let erreur = $state(false);
  /** Décochée d'office : effacer les données ne se défait pas. */
  let effacerDonnees = $state(false);

  const avertissement = $derived(avertissementDonnees(infos));
  const modelesAilleurs = $derived(modelesGardes(infos));

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  async function lancer() {
    enCours = true;
    signaler('Désinstallation en cours…');
    try {
      bilan = await desinstaller(effacerDonnees);
      const { texte, erreur: rate } = texteEtat(bilan);
      signaler(texte, rate);
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      enCours = false;
    }
  }

  async function fermerAppli() {
    enCours = true;
    try {
      await fermerApresDesinstallation();
    } catch (e) {
      signaler(messageErreur(e), true);
      enCours = false;
    }
  }
</script>

<Dialogue titre={`Désinstaller ${infos.nom}`} fermer={() => !enCours && fermer()}>
  {#if bilan === null}
    <ASavoir>
      Tes données sont dans <span class="code">{infos.donnees}</span> : réglages, journal, sauvegardes, secrets, création
      et ce qu'Aria a produit. Elles restent, sauf si tu coches la case ci-dessous.
    </ASavoir>

    <Panneau titre="Ce qui sera retiré" accentue>
      <ul>
        {#if infos.enFond}<li>Le démarrage avec Windows, s'il lance cette appli.</li>{/if}
        <li>Le raccourci du Bureau, s'il pointe vers cette appli.</li>
        <li>
          Le programme installé (<span class="code">programme\</span>) : une fois l'appli fermée si elle tourne depuis
          là.
        </li>
        {#if effacerDonnees}
          <li class="alerte">Tout le dossier de données, une fois l'appli fermée.</li>
        {/if}
      </ul>
    </Panneau>

    <Panneau titre="Données">
      <label class="ligne">
        <input type="checkbox" bind:checked={effacerDonnees} disabled={enCours || !infos.effacementPossible} />
        Supprimer aussi mes données
      </label>
      {#if !infos.effacementPossible}
        <p class="aide">
          Impossible ici : ce dossier n'est pas <span class="code">.Aria-Studio</span> dans ton profil (mode portable
          d'un essai, par exemple). Supprime-le à la main si tu veux le retirer.
        </p>
      {:else}
        <p class="aide">
          Réglages, journal, sauvegardes, secrets et créations sont effacés une fois l'appli fermée, et ne se récupèrent
          pas. Les autres applis Aria et leur dossier commun <span class="code">.Aria</span> ne sont pas touchés.
        </p>
        {#if avertissement}
          <p class="aide alerte">{avertissement}</p>
        {/if}
        {#if modelesAilleurs}
          <p class="aide">
            Tes modèles sont rangés dans <span class="code">{modelesAilleurs}</span> : ils restent, même avec la case
            cochée.
          </p>
        {/if}
      {/if}
    </Panneau>
  {:else}
    <ASavoir>
      {#if bilan.donneesEffacees}
        Tes données (<span class="code">{bilan.donnees}</span>) seront effacées une fois l'appli fermée. Si le dossier
        est encore là ensuite, supprime-le à la main.
      {:else}
        Tes données sont toujours dans <span class="code">{bilan.donnees}</span>. Pour tout effacer, supprime ce dossier
        une fois l'appli fermée.
      {/if}
    </ASavoir>

    <Panneau titre="Bilan" accentue={bilan.aLaFermeture}>
      <ul>
        {#each bilan.etapes as e (e.etape)}
          <li class:ratee={!e.reussie}>
            <strong>{e.etape}</strong> : {e.bilan}
          </li>
        {/each}
      </ul>
    </Panneau>
  {/if}

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{etat}</p>
    {#if bilan === null}
      <Bouton genre="discret" desactive={enCours} onclick={fermer}>Annuler</Bouton>
      <Bouton genre="principal" desactive={enCours} onclick={lancer}>Désinstaller</Bouton>
    {:else if bilan.aLaFermeture}
      <Bouton genre="discret" desactive={enCours} onclick={fermer}>Plus tard</Bouton>
      <Bouton genre="principal" desactive={enCours} onclick={fermerAppli}>Fermer l'appli</Bouton>
    {:else}
      <Bouton genre="discret" onclick={fermer}>Fermer</Bouton>
    {/if}
  {/snippet}
</Dialogue>

<style>
  ul {
    margin: 0;
    padding-left: 1.2em;
  }

  li + li {
    margin-top: 6px;
  }

  li.ratee {
    color: var(--rouge);
  }

  .ligne {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .alerte {
    color: var(--orange);
  }

  .aide {
    margin: 6px 0 0;
    color: var(--texte-2);
  }

  .aide.alerte {
    color: var(--orange);
  }

  .code {
    font-family: var(--police-code);
    overflow-wrap: anywhere;
  }

  .etat {
    flex: 1;
    min-height: 1.5em;
    color: var(--texte-2);
  }

  .etat.erreur {
    color: var(--rouge);
  }
</style>
