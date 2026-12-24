import './styles/fonts.css';
import './styles/tokens.css';
import './styles/base.css';
import { mount } from 'svelte';
import App from './App.svelte';

const target = document.getElementById('app') as HTMLElement;
// The page shows a line of text until the app is ready to take over.
target.replaceChildren();
mount(App, { target });
