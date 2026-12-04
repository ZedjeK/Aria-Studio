<!--
  Les paramètres de l'appli elle-même (démarrage, installation, mises à jour, affichage), à part des réglages de son
  travail. Chaque changement est enregistré tout de suite. Pas de bouton orange ici, donc aucun panneau accentué.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import {
    chercherMiseAJour,
    diagnostic,
    essayerNotification,
    infosDesinstallation as lireInfosDesinstallation,
    lireDemarrageAuto,
    messageErreur,
    miseAJourDisponible,
    reglerDemarrageAuto,
  } from '../lib/api';
  import type {
    Identite,
    InfosDesinstallation as InfosDesinstallationType,
    InfosMiseAJour,
    Reglages,
  } from '../lib/api';
  import ASavoir from '../lib/composants/ASavoir.svelte';
  import Bouton from '../lib/composants/Bouton.svelte';
  import CarteChoix from '../lib/composants/CarteChoix.svelte';
  import Panneau from '../lib/composants/Panneau.svelte';
  import DialogueDesinstallation from '../dialogues/Desinstallation.svelte';
  import DialogueMiseAJour from '../dialogues/MiseAJour.svelte';
  import { texteRecherche } from '../lib/miseAJour';

  interface Props {
    identite: Identite;
    reglages: Reglages;
    enregistrer: () => void;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { identite, reglages = $bindable(), enregistrer, signaler }: Props = $props();
  let demarrageAuto = $state(false);
  /** La version trouvée au lancement, s'il y en a une : « Voir la mise à jour » n'apparaît qu'alors. */
  let miseAJour = $state<InfosMiseAJour | null>(null);
  let dialogueMiseAJour = $state(false);
  /** Le dialogue de désinstallation est ouvert tant que ceci n'est pas vide. */
  let infosDesinstallation = $state<InfosDesinstallationType | null>(null);
  let diagnosticEnCours = $state(false);
  let retourDiagnostic = $state<{ texte: string; erreur: boolean } | null>(null);
  /** « Vérifier maintenant » : la requête part, puis la ligne dit ce qui a été trouvé ou ce qui a manqué. */
  let recherche = $state<'repos' | 'en_cours'>('repos');
  let retourRecherche = $state<{ texte: string; erreur: boolean } | null>(null);

  async function verifierMaintenant() {
    recherche = 'en_cours';
    retourRecherche = null;
    try {
      const trouvee = await chercherMiseAJour();
      miseAJour = trouvee;
      retourRecherche = { texte: texteRecherche(trouvee, identite.version), erreur: false };
    } catch (e) {
      retourRecherche = { texte: messageErreur(e), erreur: true };
    } finally {
      recherche = 'repos';
    }
  }

  async function relireDemarrageAuto() {
    if (!identite.enFond) return;
    try {
      demarrageAuto = await lireDemarrageAuto();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function changerDemarrageAuto() {
    try {
      demarrageAuto = await reglerDemarrageAuto(demarrageAuto);
      signaler(demarrageAuto ? 'Démarrage avec Windows activé.' : 'Démarrage avec Windows désactivé.');
    } catch (e) {
      signaler(messageErreur(e), true);
      await relireDemarrageAuto();
    }
  }

  /** « Copier le diagnostic » : le texte part dans le presse-papiers, la ligne dit que c'est fait. */
  async function copierDiagnostic() {
    diagnosticEnCours = true;
    retourDiagnostic = null;
    try {
      await navigator.clipboard.writeText(await diagnostic());
      retourDiagnostic = { texte: 'Diagnostic copié : colle-le dans ton signalement.', erreur: false };
    } catch (e) {
      retourDiagnostic = { texte: messageErreur(e), erreur: true };
    } finally {
      diagnosticEnCours = false;
    }
  }

  /** « Désinstaller… » : le dialogue s'ouvre sur ce que l'appli sait de son dossier de données. */
  async function ouvrirDesinstallation() {
    try {
      infosDesinstallation = await lireInfosDesinstallation();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function essayer() {
    try {
      await essayerNotification(reglages.notifications.son);
      signaler('Notification envoyée. Si rien ne s’affiche, Windows la retient (Assistant de concentration, notifications coupées).');
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  onMount(() => {
    void relireDemarrageAuto();
    void miseAJourDisponible()
      .then((infos) => (miseAJour = infos))
      .catch((e: unknown) => signaler(messageErreur(e), true));
    // « Démarrer avec Windows » se change aussi dans Windows et dans le menu de l'icône : relu au retour.
    const auRetour = () => void relireDemarrageAuto();
    window.addEventListener('focus', auRetour);
    return () => window.removeEventListener('focus', auRetour);
  });
</script>

<h1>Paramètres</h1>
<p class="sous-titre">{identite.nom} elle-même : démarrage, installation, mises à jour, affichage.</p>
<ASavoir>
  {identite.enFond
    ? 'Chaque changement est enregistré tout de suite : dans reglages.json, et dans Windows pour le démarrage.'
    : 'Chaque changement est enregistré tout de suite dans reglages.json, dans le dossier de données.'}
</ASavoir>

{#if identite.enFond}
  <Panneau titre="Démarrage">
    <label class="ligne">
      <input type="checkbox" bind:checked={demarrageAuto} onchange={changerDemarrageAuto} />
      Démarrer avec Windows (dans l'icône de notification, sans ouvrir la fenêtre)
    </label>
  </Panneau>
{/if}

{#if identite.installable}
  <Panneau titre="Installation">
    <label class="ligne">
      <input type="checkbox" bind:checked={reglages.proposerInstallation} onchange={enregistrer} />
      Proposer l'installation quand l'exe est lancé hors de son dossier
    </label>
  </Panneau>
{/if}

<Panneau titre="Mises à jour">
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.chercherMisesAJour} onchange={enregistrer} />
    Chercher une nouvelle version au lancement (une requête vers GitHub ; rien n'est installé sans ton accord)
  </label>
  <div class="actions">
    <span class="discret" class:erreur={retourRecherche?.erreur} role="status">
      {#if recherche === 'en_cours'}
        Recherche en cours… (une requête vers GitHub)
      {:else if retourRecherche}
        {retourRecherche.texte}
      {:else if miseAJour}
        {texteRecherche(miseAJour, identite.version)}
      {:else}
        Une seule requête vers GitHub, seulement quand tu cliques ; rien n'est installé sans ton accord.
      {/if}
    </span>
    <div class="boutons">
      <Bouton petit desactive={recherche === 'en_cours'} onclick={() => void verifierMaintenant()}>
        Vérifier maintenant
      </Bouton>
      {#if miseAJour}
        <Bouton petit onclick={() => (dialogueMiseAJour = true)}>Voir la mise à jour</Bouton>
      {/if}
    </div>
  </div>
</Panneau>

<Panneau titre="Notifications">
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.notifications.active} onchange={enregistrer} />
    Me prévenir quand une image, une retouche, un clip, une séquence ou un casting se termine
  </label>
  <div class="actions">
    <label class="ligne">
      <input
        type="checkbox"
        bind:checked={reglages.notifications.son}
        disabled={!reglages.notifications.active}
        onchange={enregistrer}
      />
      Avec un son
    </label>
    <Bouton petit onclick={() => void essayer()}>Essayer</Bouton>
  </div>
  <p class="discret note">
    Une notification Windows, sans réseau. Elle n'apparaît que si la fenêtre d'Aria n'est pas devant toi, et un clic dessus
    ramène la fenêtre. Elle porte l'en-tête « Windows PowerShell » : Windows ne connaît pas encore Aria.
  </p>
</Panneau>

<Panneau titre="Fond animé">
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.fond.actif} onchange={enregistrer} />
    Afficher le fond animé (jamais si Windows demande moins d'animations)
  </label>

  <p class="etiquette">Vitesse</p>
  <div class="cartes">
    <CarteChoix groupe="vitesse" valeur="lente" titre="Lente" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 14 s
    </CarteChoix>
    <CarteChoix groupe="vitesse" valeur="normale" titre="Normale" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 7 s
    </CarteChoix>
    <CarteChoix groupe="vitesse" valeur="rapide" titre="Rapide" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 3,5 s
    </CarteChoix>
  </div>

  <p class="etiquette">Gouttes par passage</p>
  <div class="ligne">
    <label>Au moins <input type="number" min="1" max="12" bind:value={reglages.fond.minimum} onchange={enregistrer} /></label>
    <label>au plus <input type="number" min="1" max="12" bind:value={reglages.fond.maximum} onchange={enregistrer} /></label>
  </div>
</Panneau>

<Panneau titre="Diagnostic">
  <p class="discret">
    Pour signaler un bug : la version, Windows, WebView2, tes réglages communs (sans le contenu de ceux de Studio) et les
    50 dernières lignes du journal. Rien n'est envoyé : le texte va dans le presse-papiers, relis-le avant de le coller (le
    journal peut citer des titres de séquences, des noms de modèles).
  </p>
  <div class="actions">
    <span class="discret" class:erreur={retourDiagnostic?.erreur} role="status">{retourDiagnostic?.texte ?? ''}</span>
    <Bouton petit desactive={diagnosticEnCours} onclick={() => void copierDiagnostic()}>Copier le diagnostic</Bouton>
  </div>
</Panneau>

<Panneau titre="Désinstallation">
  <div class="actions">
    <span class="discret">
      Retire le démarrage avec Windows, le raccourci du Bureau et le programme installé. Tes données restent, sauf si tu
      le demandes.
    </span>
    <Bouton petit onclick={() => void ouvrirDesinstallation()}>Désinstaller…</Bouton>
  </div>
</Panneau>

{#if dialogueMiseAJour && miseAJour}
  <DialogueMiseAJour infos={miseAJour} fermer={() => (dialogueMiseAJour = false)} />
{/if}

{#if infosDesinstallation}
  <DialogueDesinstallation infos={infosDesinstallation} fermer={() => (infosDesinstallation = null)} />
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 16px;
    align-items: center;
    justify-content: space-between;
    margin-top: 10px;
  }

  .discret {
    color: var(--texte-2);
    font-size: 13px;
  }

  .discret.erreur {
    color: var(--rouge);
  }

  .boutons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .note {
    margin: 10px 0 0;
  }

  .ligne {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
  }

  .etiquette {
    margin: 18px 0 8px;
    color: var(--texte-2);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .cartes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  input[type='number'] {
    width: 4.5em;
  }
</style>
