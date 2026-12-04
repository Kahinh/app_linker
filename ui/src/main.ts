import './lib/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { followAppearance, showWindow } from './lib/platform';

const target = document.getElementById('app');
void followAppearance(document).finally(() => {
  // `mount` rend le DOM de façon synchrone. Pas de requestAnimationFrame : WebView2 ne le
  // déclenche pas tant que la fenêtre est masquée, elle ne s'afficherait jamais.
  if (target) mount(App, { target });
  void showWindow();
});
