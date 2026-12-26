// The key of Chjave. From the front it is the sign, a C and its square. From the side, the square is a shank and the C a bow.
import * as THREE from 'three';
import { color } from './palette';
import { block, sign } from './shapes';

export const BOW = 3; // depth of the C
export const SHANK = 15; // length of the shank

// The five blocks of the C (x, y, width, height, in units from the centre) and where each comes from.
const PARTS: [number, number, number, number, THREE.Vector3Tuple][] = [
  [-3, 0, 2, 4, [-9, 0, 5]],
  [0, 3, 8, 2, [0, 11, -4]],
  [0, -3, 8, 2, [0, -11, 4]],
  [3, 1.5, 2, 1, [10, 7, 9]],
  [3, -1.5, 2, 1, [10, -7, -9]],
];

// The teeth: distance from the face, length under the shank, thickness.
const TEETH: [number, number, number][] = [[-10.2, 2.4, 1], [-12.1, 1.4, 1], [-13.9, 2.9, 1.1]];

const clamp = (v: number) => Math.min(Math.max(v, 0), 1);
const out = (v: number) => 1 - (1 - clamp(v)) ** 4;

export function buildKey() {
  const group = new THREE.Group();
  const milk = new THREE.MeshPhysicalMaterial({ color: color('lait'), roughness: 0.5, clearcoat: 0.6, clearcoatRoughness: 0.18, envMapIntensity: 0.6 });
  const violet = new THREE.MeshPhysicalMaterial({
    color: color('violet-500'), roughness: 0.28, metalness: 0.35, clearcoat: 1, clearcoatRoughness: 0.08,
    emissive: color('violet-700'), emissiveIntensity: 0.3, envMapIntensity: 1.1,
  });
  const cast = <T extends THREE.Mesh>(mesh: T) => Object.assign(mesh, { castShadow: true, receiveShadow: true });

  const bow = cast(new THREE.Mesh(sign(BOW), milk));
  const parts = PARTS.map(([x, y, w, h, from]) => {
    const mesh = cast(new THREE.Mesh(block(w, h, BOW), milk));
    return { mesh, home: new THREE.Vector3(x, y, 0), from: new THREE.Vector3(...from) };
  });

  const core = new THREE.Group();
  const shank = cast(new THREE.Mesh(block(2, 2, 1), violet));
  const teeth = TEETH.map(([z, length, thick]) => {
    const mesh = cast(new THREE.Mesh(block(1.2, length, thick), violet));
    mesh.position.z = z;
    return { mesh, length };
  });
  core.add(shank, ...teeth.map((t) => t.mesh));
  group.add(bow, core, ...parts.map((p) => p.mesh));

  /** The state of the key. `built`: 0 is the square alone, 1 the whole key. `length`: that of the shank. */
  function pose(built: number, length = 2 + (SHANK - 2) * clamp((built - 0.12) / 0.7)) {
    const whole = built >= 0.72;
    bow.visible = whole;
    parts.forEach(({ mesh, home, from }, i) => {
      const t = out((built - 0.1 - i * 0.07) / 0.32);
      mesh.visible = !whole && t > 0;
      mesh.position.copy(home).addScaledVector(from, 1 - t);
      mesh.rotation.set((1 - t) * from.y * 0.12, (1 - t) * from.x * 0.12, 0);
    });
    shank.scale.z = length;
    teeth.forEach(({ mesh, length: down }, i) => {
      const t = out((built - 0.74 - i * 0.07) / 0.12) * clamp((length + TEETH[i][0]) / 1.2);
      mesh.visible = t > 0.001;
      mesh.scale.y = Math.max(t, 0.001);
      mesh.position.y = -1 - (down * t) / 2 + 0.02;
    });
  }

  pose(1);
  return { group, core, pose, milk, violet };
}

export type Key = ReturnType<typeof buildKey>;
