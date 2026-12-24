<!--
  Ce qu'une page (Réglages, Ma collection) montre tant que sa lecture n'est pas arrivée : « Lecture… », ou, quand elle a
  échoué, de quoi relire sans changer de page.
-->
<script lang="ts">
  import { Bouton } from 'aria-interface';

  interface Props {
    echec: boolean;
    relire: () => unknown;
  }

  let { echec, relire }: Props = $props();
</script>

{#if echec}
  <p class="ko" role="alert">La lecture a échoué.</p>
  <Bouton genre="secondaire" onclick={() => void relire()}>Relire</Bouton>
{:else}
  <p class="discret">Lecture…</p>
{/if}

<style>
  .ko {
    color: var(--rouge);
  }
</style>
