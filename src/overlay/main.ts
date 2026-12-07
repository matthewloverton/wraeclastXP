import '../styles/tokens.css';
import { mount } from 'svelte';
import Overlay from './Overlay.svelte';

mount(Overlay, { target: document.getElementById('app')! });
