// The intro and the top of the page: the key is built, turns to its face, opens, and the camera enters through the C.
// Behind it the same C repeats: the wards of a lock, whose doors line up on scroll.
import * as THREE from 'three';
import { BOW, SHANK, buildKey } from './key';
import { color } from './palette';
import { sign } from './shapes';
import type { View } from './stage';

const RINGS = 14;
const STEP = 3.3; // distance between two Cs
const DEPTH = 2.3; // depth of a C

const mix = THREE.MathUtils.lerp;
const smooth = (a: number, b: number, v: number) => THREE.MathUtils.smoothstep(v, a, b);

export function createVault(host: HTMLElement, pointer: () => THREE.Vector2) {
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(28, 1, 0.05, 200);
  const nuit = color('nuit');
  const myrte = color('myrte');
  const deep = color('violet-900');
  const background = nuit.clone();
  scene.background = background;
  const fog = new THREE.Fog(background, 60, 120);
  scene.fog = fog;

  // ------------------------------------------------ the key
  const key = buildKey();
  const spin = new THREE.Group();
  const roll = new THREE.Group();
  spin.add(key.group);
  roll.add(spin);
  scene.add(roll);

  const sun = new THREE.DirectionalLight(0xffffff, 1.9);
  sun.position.set(-7, 12, 20);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  sun.shadow.radius = 5;
  sun.shadow.bias = -0.0008;
  sun.shadow.normalBias = 0.03;
  Object.assign(sun.shadow.camera, { left: -16, right: 16, top: 16, bottom: -16, near: 1, far: 60 });
  const rim = new THREE.DirectionalLight(color('lavande'), 1.4);
  rim.position.set(14, -6, 6);
  // A lamp close by: its light fades across the faces, which a sun does not do.
  const bulb = new THREE.PointLight(0xfff6e8, 0, 60, 1.7);
  bulb.position.set(-6.5, 7.5, 8);
  scene.add(sun, rim, bulb);

  // ------------------------------------------------ the corridor
  const walls = new THREE.MeshStandardMaterial({ color: 0x000000, roughness: 0.6, metalness: 0, envMapIntensity: 0.32 });
  const light = new THREE.MeshBasicMaterial({ color: 0x000000 });
  const rings = new THREE.InstancedMesh(sign(DEPTH), walls, RINGS);
  const doorShape = new THREE.BoxGeometry(0.3, 2, DEPTH);
  doorShape.translate(4.1, 0, -DEPTH / 2);
  const doors = new THREE.InstancedMesh(doorShape, light, RINGS);
  const tunnel = new THREE.Group();
  tunnel.add(rings, doors);
  rings.frustumCulled = doors.frustumCulled = false;
  scene.add(tunnel);
  const lamps = [0, 1].map((i) => {
    const lamp = new THREE.PointLight(color('violet-100'), 0, 18, 1.5);
    lamp.position.set(i ? -0.8 : 1.1, i ? 1.2 : -0.9, -BOW - 5 - i * 5);
    tunnel.add(lamp);
    return lamp;
  });

  /** Everything the page animates. */
  const state = {
    built: 0, // 0 → 1: the key is built
    turn: 0, // 0: from the side; 1: from the front
    open: 0, // 0 → 1: the square leaves through the door, the light comes on
    dive: 0, // 0 → 1: the camera enters
    travel: 0, // distance covered in the corridor, in Cs
    align: 0, // 0: doors in a spiral; 1: all lined up
    sway: 1, // share of the pointer
    lift: 0, // height of the vanishing point above the middle, as a share of the screen
  };

  let portrait = false;
  const size = { width: 1, height: 1 };
  let near = 27;
  let far = 34;
  const dummy = new THREE.Object3D();
  const violet = color('violet-600');
  const glow = color('lavande');

  function tick(_dt: number, time: number) {
    const s = state;
    const p = pointer();

    // The key: its middle stays in the centre, then the C takes its place.
    const facing = smooth(0, 1, s.turn);
    const shank = mix(2 + (SHANK - 2) * smooth(0.12, 0.82, s.built), BOW, smooth(0.35, 0.95, s.turn));
    key.pose(s.built, shank);
    spin.rotation.y = mix(-Math.PI / 2 + 0.34 * smooth(0, 0.6, s.built), 0, facing) + Math.sin(facing * Math.PI) * 0.12;
    spin.rotation.z = Math.sin(facing * Math.PI) * -0.35;
    spin.position.x = -((shank - 2) / 2) * (1 - facing);
    roll.rotation.z = portrait ? mix(-Math.PI / 2, 0, facing) : mix(-0.16, 0, facing) * smooth(0, 0.6, s.built);
    roll.rotation.x = p.y * -0.12 * s.sway * (1 - s.open) + 0.2 * (1 - facing) * smooth(0, 0.6, s.built);
    roll.rotation.y = p.x * 0.22 * s.sway * (1 - s.open) + Math.sin(time * 0.8) * 0.03 * (1 - facing);
    key.core.position.x = smooth(0, 1, s.open) * 14;
    key.group.visible = s.dive < 0.98;

    // The light comes on inside when the door opens.
    const lit = smooth(0.15, 0.9, s.open);
    tunnel.visible = lit > 0;
    walls.color.copy(nuit).lerp(violet, lit);
    light.color.copy(nuit).lerp(glow, lit).multiplyScalar(mix(1, 1.25, lit));
    lamps.forEach((lamp) => (lamp.intensity = lit * 11));

    background.copy(nuit).lerp(myrte, smooth(0.45, 1, s.dive)).lerp(deep, 0.12 * s.align);
    fog.color.copy(background);
    fog.near = mix(near + 14, 1.5, s.dive);
    fog.far = mix(near + 40, 17, s.dive);

    // The corridor never ends: each C that passes behind the camera goes back to the far end.
    const offset = s.travel % 1;
    const first = Math.floor(s.travel);
    for (let i = 0; i < RINGS; i++) {
      const id = i + first;
      dummy.position.set(0, 0, -BOW - 1 - i * STEP + offset * STEP);
      const loose = id * (Math.PI / 2) + Math.sin(time * 0.22 + id * 1.7) * 0.16;
      const locked = Math.round(id / 4) * 2 * Math.PI;
      dummy.rotation.z = mix(loose, locked, smooth(0, 1, s.align));
      dummy.updateMatrix();
      rings.setMatrixAt(i, dummy.matrix);
      doors.setMatrixAt(i, dummy.matrix);
    }
    rings.instanceMatrix.needsUpdate = doors.instanceMatrix.needsUpdate = true;

    const start = mix(near, far, facing);
    camera.position.z = mix(start, -BOW - 0.6, s.dive);
    camera.position.x = p.x * 0.5 * smooth(0.6, 1, s.dive) * s.sway;
    camera.position.y = p.y * 0.35 * smooth(0.6, 1, s.dive) * s.sway;
    camera.rotation.set(0, 0, 0);
    camera.rotation.y = -p.x * 0.05 * s.dive * s.sway;
    camera.rotation.x = p.y * 0.04 * s.dive * s.sway;
    const fov = mix(28, portrait ? 78 : 64, smooth(0.35, 1, s.dive));
    const { width, height } = size;
    camera.fov = fov;
    camera.setViewOffset(width, height, 0, s.lift * height, width, height);
    sun.intensity = mix(0.75, 0.25, s.dive);
    bulb.intensity = mix(150, 0, s.dive);
    rim.intensity = mix(1.4, 0.2, s.dive);
  }

  const view: View = {
    host, scene, camera, tick,
    resize(w, h) {
      size.width = w;
      size.height = h;
      portrait = w / h < 0.85;
      // At first the square is 2u for a view of 13.46u: the size of the CSS square shown while loading.
      near = 27;
      far = portrait ? 46 : 34;
    },
  };
  return { view, state };
}
