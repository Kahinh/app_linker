import './lib/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { followAppearance } from './lib/platform';

const target = document.getElementById('app');
void followAppearance(document).finally(() => {
  // La fenêtre est affichée côté Rust à la fin du chargement de la page.
  if (target) mount(App, { target });
});
