// The colours of the brand, read from tokens.css: the 3D and the page share one source.
import { Color } from 'three';

const read = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

export const color = (name: string) => new Color(read(name));
