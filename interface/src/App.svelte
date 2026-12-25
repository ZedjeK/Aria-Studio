<!--
  La fenêtre d'Aria Studio : le socle (Fenetre) apporte le menu latéral, le décor, le fond animé, la barre de titre, le
  bandeau de mise à jour, le Journal et les Paramètres ; Studio donne son logo, ses familles de pages, les pastilles de
  ses moteurs, son assistant de premier lancement et ses pages.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { erreurInterface, Fenetre, repeterVisible, type Famille, type Outils } from 'aria-interface';
  import {
    etatAssistant,
    lireMoteurs,
    lireVram,
    messageErreur,
    type Creation,
    type EnvoiClip,
    type EnvoiPlateau,
    type EnvoiRetouche,
    type Attente,
    type EtatMoteur,
    type Sequence,
    type Vram,
  } from './lib/api';
  import logo from './logo.svg';
  import { pastillesEtat } from './lib/menu';
  import type { VersPage } from './lib/rushes';
  import DialogueAssistant from './dialogues/Assistant.svelte';
  import Casting from './pages/Casting.svelte';
  import Modeles from './pages/Modeles.svelte';
  import Montage from './pages/Montage.svelte';
  import Plateau from './pages/Plateau.svelte';
  import Retouche from './pages/Retouche.svelte';
  import Scenario from './pages/Scenario.svelte';
  import PageReglages from './pages/Reglages.svelte';

  // Les familles de pages : ce qu'on crée, puis ce qu'on prépare ; la famille « Appli » (Journal, Paramètres) vient du
  // socle. Aria Studio s'ouvre sur le Plateau.
  const familles: Famille[] = [
    {
      titre: 'Création',
      pages: [
        { id: 'scenario', titre: 'Scénario' },
        { id: 'plateau', titre: 'Plateau' },
        { id: 'retouche', titre: 'Retouche' },
        { id: 'montage', titre: 'Montage' },
      ],
    },
    {
      titre: 'Préparation',
      pages: [
        { id: 'modeles', titre: 'Modèles' },
        { id: 'casting', titre: 'Casting' },
        { id: 'reglages', titre: 'Réglages' },
      ],
    },
  ];

  /** L'assistant de premier lancement : ouvert tout seul tant qu'il manque de quoi générer, ou depuis Réglages. */
  let assistant = $state(false);
  /** Change quand l'assistant se ferme après avoir lancé quelque chose : la page dessous se recrée et relit ses listes
   * (favoris, moteurs, modèles). Sinon elle reste telle quelle, ses saisies avec. */
  let apresAssistant = $state(0);
  /** Un prompt écrit au Scénario, en route vers le Plateau. */
  let versPlateau = $state<EnvoiPlateau | null>(null);
  /** Une séquence écrite au Scénario, à ouvrir au Montage ; une séquence du Montage, à retravailler au Scénario. */
  let versMontage = $state<string | null>(null);
  let versScenario = $state<Sequence | null>(null);
  /** Une consigne de retouche, ou le prompt d'un clip, écrits au Scénario. */
  let versRetouche = $state<EnvoiRetouche | null>(null);
  let versClip = $state<EnvoiClip | null>(null);
  /** Change quand un rush envoyé d'une page à l'autre doit être repris : la page d'arrivée repart de zéro avec lui. */
  let reprisePage = $state(0);

  /** Un rush de la galerie part vers une autre page : son prompt au Plateau, comme référence, animé ou retouché. */
  function depuisRush(outils: Outils, action: VersPage, rush: Creation) {
    reprisePage += 1;
    if (action === 'reutiliser') {
      versPlateau = {
        prompt: rush.prompt || rush.idee || '',
        workflow: rush.workflow ?? null,
        references: [],
        modeReference: null,
      };
      outils.ouvrir('plateau');
    } else if (action === 'reference') {
      versPlateau = { prompt: '', workflow: null, references: [rush.id], modeReference: 'inspirer' };
      outils.ouvrir('plateau');
    } else if (action === 'animer') {
      versClip = { prompt: '', mode: 'animer', source: rush.id, duree: 5 };
      outils.ouvrir('montage');
    } else {
      versRetouche = { source: rush.id, instruction: '', workflow: null };
      outils.ouvrir('retouche');
    }
  }

  /** L'état des moteurs, relu toutes les quelques secondes pour les pastilles du haut. */
  let moteurs = $state<EtatMoteur[] | null>(null);
  /** La VRAM de la carte, relue avec les moteurs : le fond des pastilles. null : pas de carte NVIDIA, ou pas de lecture. */
  let vram = $state<Vram | null>(null);
  /** Ce qui attend la carte graphique, relu avec les moteurs. */
  let attente = $state<Attente | null>(null);
  const pastilles = $derived(pastillesEtat(moteurs, vram, attente));

  /** Relit l'état des moteurs ; une lecture ratée garde la précédente (la page Moteurs, elle, dit l'erreur). */
  async function relireMoteurs() {
    try {
      const etat = await lireMoteurs();
      moteurs = etat.moteurs;
      attente = etat.attente;
    } catch {
      // Les pastilles gardent leur dernier état ; une attente, elle, ne reste pas affichée sans lecture.
      attente = null;
    }
    try {
      vram = await lireVram();
    } catch {
      // Une lecture ratée ne laisse pas un chiffre périmé : le fond disparaît jusqu'à la prochaine lecture.
      vram = null;
    }
  }

  onMount(() => {
    void (async () => {
      try {
        if ((await etatAssistant()).ouvrir) assistant = true;
      } catch (e) {
        // Sans cet état, l'assistant ne s'ouvre pas tout seul ; « Relancer l'assistant » (Réglages) reste là.
        void erreurInterface(`état de l'assistant illisible : ${messageErreur(e)}`).catch(() => {});
      }
    })();
    // Les pastilles ComfyUI et LLM : une lecture au lancement, puis toutes les 5 secondes tant que la fenêtre se voit.
    return repeterVisible(relireMoteurs, 5000);
  });
</script>

<Fenetre {logo} {familles} {pastilles} accueil="plateau" ouvrirAssistant={() => (assistant = true)}>
  {#snippet contenu(page, outils)}
    {#key apresAssistant}
      {#if page === 'scenario'}
        <Scenario
          signaler={outils.signaler}
          envoyer={(envoi) => {
            versPlateau = envoi;
            outils.ouvrir('plateau');
          }}
          versMontage={(id) => {
            versMontage = id;
            outils.ouvrir('montage');
          }}
          recuSequence={versScenario}
          recuLu={() => (versScenario = null)}
          envoyerRetouche={(envoi) => {
            versRetouche = envoi;
            outils.ouvrir('retouche');
          }}
          envoyerClip={(envoi) => {
            versClip = envoi;
            outils.ouvrir('montage');
          }}
          ouvrirModeles={() => outils.ouvrir('modeles')}
        />
      {:else if page === 'plateau'}
        {#key reprisePage}
          <Plateau
            signaler={outils.signaler}
            recu={versPlateau}
            recuLu={() => (versPlateau = null)}
            ouvrirScenario={() => outils.ouvrir('scenario')}
            ouvrirModeles={() => outils.ouvrir('modeles')}
            versPage={(action, rush) => depuisRush(outils, action, rush)}
          />
        {/key}
      {:else if page === 'retouche'}
        {#key reprisePage}
          <Retouche
            signaler={outils.signaler}
            recu={versRetouche}
            recuLu={() => (versRetouche = null)}
            ouvrirScenario={() => outils.ouvrir('scenario')}
          />
        {/key}
      {:else if page === 'montage'}
        {#key reprisePage}
          <Montage
            signaler={outils.signaler}
            ouvrirScenario={() => outils.ouvrir('scenario')}
            ouvrirModeles={() => outils.ouvrir('modeles')}
            recu={versMontage}
            recuLu={() => (versMontage = null)}
            recuClip={versClip}
            recuClipLu={() => (versClip = null)}
            retravailler={(s) => {
              versScenario = s;
              outils.ouvrir('scenario');
            }}
          />
        {/key}
      {:else if page === 'modeles'}
        <Modeles signaler={outils.signaler} />
      {:else if page === 'casting'}
        <Casting signaler={outils.signaler} />
      {:else if page === 'reglages'}
        <PageReglages
          signaler={outils.signaler}
          ouvrirAssistant={() => (assistant = true)}
          ouvrirModeles={() => outils.ouvrir('modeles')}
        />
      {/if}
    {/key}
  {/snippet}
</Fenetre>

{#if assistant}
  <DialogueAssistant
    fermer={(aChange) => {
      assistant = false;
      if (aChange) apresAssistant += 1;
    }}
  />
{/if}
