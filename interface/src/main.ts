// Point d'entrée de l'interface d'Aria Studio : le socle (aria-interface) charge les polices et le thème, puis montre
// la vue de la fenêtre : celle de l'appli (App.svelte) dans la fenêtre principale, la sienne dans les autres (le menu de
// l'icône de notification, la proposition d'installation).
import { demarrer } from 'aria-interface';
import App from './App.svelte';

export default demarrer(App);
