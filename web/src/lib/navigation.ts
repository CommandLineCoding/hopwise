import { router } from './router.svelte';
import { ui } from './ui.svelte';

export const REPO_URL = 'https://github.com/CommandLineCoding/hopwise';
export const ISSUES_URL = `${REPO_URL}/issues/new`;

/** How a lab gets into the community library. The dialog, the library page and the guide all show this one list. */
export const SHARE_STEPS = [
  'Save your lab as a .clc file.',
  'Fork github.com/commandlinecoding/hopwise to your own GitHub account.',
  'Add the file to the labs/community folder, and add an entry for it at the end of labs/community/labs.toml, as in the example.',
  'Run the tests in the web folder. They open every lab file and check the entries.',
  'Open a pull request with one line on what the lab teaches.',
  'A maintainer opens the lab in Hopwise to check that it loads and that its title and unit are right, then merges it. The lab appears in the library after the next site build.',
];

export const SHARE_EXAMPLE = '[[lab]]\nfile   = "college-lan.clc"\ntitle  = "Three-floor college LAN"\nunit   = 2\nauthor = "your-github-name"';

/** Goes to the app front page. It shows the lab that was open, or the start page. */
export function openApp() {
  router.go('/');
}

export function showStart() {
  ui.view = 'start';
  router.go('/');
}

/** The links at the top of every page, in this order. */
export const SITE_LINKS = [
  { label: 'Guide', href: '/guide' },
  { label: 'Lab library', href: '/library' },
  { label: 'About', href: '/about/project' },
];
