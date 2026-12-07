import '../styles/tokens.css';
import '../styles/editor.css';
import { mount } from 'svelte';
import Editor from './Editor.svelte';

mount(Editor, { target: document.getElementById('app')! });
