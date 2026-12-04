import './lib/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { followAppearance, showWindow } from './lib/platform';

const target = document.getElementById('app');
void followAppearance(document).finally(() => {
  if (target) mount(App, { target });
  requestAnimationFrame(() => void showWindow());
});
