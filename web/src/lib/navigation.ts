import { router } from './router.svelte';
import { ui } from './ui.svelte';

export const REPO_URL = 'https://github.com/CommandLineCoding/hopwise';
export const ISSUES_URL = `${REPO_URL}/issues/new`;

/** Goes to the app front page. It shows the lab that was open, or the start page. */
export function openApp() {
  router.go('/');
}

export function showStart() {
  ui.view = 'start';
  router.go('/');
}
