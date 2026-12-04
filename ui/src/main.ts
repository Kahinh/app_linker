import './lib/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { store } from './folders/store.svelte';
import { setLanguage } from './lib/i18n';
import { followAppearance, pageReady, reportErrors } from './lib/platform';

reportErrors();
const target = document.getElementById('app');
// La fenêtre est affichée côté Rust à la fin du chargement de la page. L'état du résident
// n'attend pas : il arrive en parallèle du premier rendu (#142).
void store.refresh();
void Promise.allSettled([followAppearance(document), store.load()]).then(() => {
  setLanguage(store.config?.settings.language ?? 'system', navigator.language);
  if (target) mount(App, { target });
  pageReady();
});
