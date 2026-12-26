import * as THREE from 'three';
import { GLYPHS } from '../glyphs';

const EDGE = 0.05; // a barely visible bevel, so that the edge catches the light

type Contour = [number, number][];

function toShape(contours: Contour[], ox: number, oy: number) {
  const pts = (c: Contour) => c.map(([x, y]) => new THREE.Vector2(x - ox, oy - y));
  const shape = new THREE.Shape(pts(contours[0]));
  shape.holes.push(...contours.slice(1).map((c) => new THREE.Path(pts(c))));
  return shape;
}

/** Extrudes backwards: the front face is at z = 0, the outline stays exactly the drawn one. */
function extrude(shape: THREE.Shape, depth: number, edge = EDGE) {
  const geometry = new THREE.ExtrudeGeometry(shape, {
    depth: depth - 2 * edge, bevelEnabled: true, bevelThickness: edge, bevelSize: edge, bevelOffset: -edge, bevelSegments: 2,
  });
  geometry.translate(0, 0, -depth + edge);
  return geometry;
}

/** The C of the sign, centred, in units. */
export const sign = (depth: number) => extrude(toShape(GLYPHS[0].contours, 4, 4), depth);

/** A letter of the logotype, standing on its baseline. */
export const letter = (index: number, depth: number) => extrude(toShape(GLYPHS[index].contours, 0, 8), depth);

/** A block with sharp edges, front face at z = 0. */
export function block(w: number, h: number, depth: number) {
  const contour: Contour = [[0, 0], [w, 0], [w, h], [0, h]];
  return extrude(toShape([contour], w / 2, h / 2), depth);
}
