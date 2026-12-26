// The drawer: each file is a plate, a small vault with its secret. They arrive in a heap and file themselves.
import * as THREE from 'three';
import { files, noise } from '../entries';
import { color } from './palette';
import { block, sign } from './shapes';
import type { View } from './stage';

const THICK = 0.55;
const PITCH = 2.5; // from one plate to the next
const FOLDER = 3.4; // gap between two folders

export function createDrawer(host: HTMLElement, label: HTMLElement) {
  const scene = new THREE.Scene();
  const nuit = color('nuit');
  scene.background = nuit;
  scene.fog = new THREE.Fog(nuit, 26, 78);
  const camera = new THREE.PerspectiveCamera(30, 1, 0.5, 160);

  const random = noise(7);
  const spread = (v: number) => (random() - 0.5) * v;
  let z = 0;
  const plates = files.flatMap((folder) => {
    z += FOLDER;
    return folder.map((path) => {
      z += PITCH;
      return {
        path, z: -z,
        from: new THREE.Vector3(4 + random() * 40, random() * 26 - 6, spread(50)),
        turn: new THREE.Euler(spread(6), spread(6), spread(6)),
        delay: random() * 0.5,
        lift: 0,
        glow: 0,
      };
    });
  });
  const total = z;

  const body = new THREE.MeshPhysicalMaterial({ roughness: 0.45, clearcoat: 0.8, clearcoatRoughness: 0.2, envMapIntensity: 0.8 });
  const heart = new THREE.MeshStandardMaterial({ roughness: 0.4, emissive: 0xffffff, emissiveIntensity: 0.0 });
  const bodies = new THREE.InstancedMesh(sign(THICK), body, plates.length);
  const hearts = new THREE.InstancedMesh(block(2, 2, THICK), heart, plates.length);
  bodies.frustumCulled = hearts.frustumCulled = false;
  scene.add(bodies, hearts);

  const sun = new THREE.DirectionalLight(0xffffff, 2.2);
  sun.position.set(14, 22, 18);
  const rim = new THREE.DirectionalLight(color('lavande'), 2.4);
  rim.position.set(-20, 6, -10);
  scene.add(sun, rim);

  const rest = color('nuit-3').lerp(color('gris'), 0.35);
  const lit = color('lait');
  const asleep = color('violet-700');
  const awake = color('lavande');
  const tint = new THREE.Color();
  const dummy = new THREE.Object3D();
  const spot = new THREE.Vector3();
  const ease = (v: number) => 1 - (1 - Math.min(Math.max(v, 0), 1)) ** 4;

  const state = { order: 0, along: 0 };
  let pointer: { x: number; y: number } | null = null;
  let chosen = -1;
  let size = { w: 1, h: 1 };
  host.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'touch') return;
    const box = host.getBoundingClientRect();
    pointer = { x: e.clientX - box.left, y: e.clientY - box.top };
  }, { passive: true });
  host.addEventListener('pointerleave', () => (pointer = null));

  function tick(dt: number, time: number) {
    const narrow = size.w / size.h < 0.85;
    const look = THREE.MathUtils.lerp(-10, -total + 26, state.along);
    camera.position.set(narrow ? 30 : 27, narrow ? 22 : 15, look + (narrow ? 34 : 25));
    camera.lookAt(narrow ? 0 : -7, narrow ? 6 : 1.5, look - 6);
    camera.updateMatrixWorld();

    // The plate aimed at: the closest to the pointer on screen, or to the centre without a mouse.
    const aim = pointer ?? { x: size.w * (narrow ? 0.5 : 0.6), y: size.h * 0.6 };
    let best = -1;
    let least = Infinity;
    plates.forEach((p, i) => {
      spot.set(0, 0, p.z).project(camera);
      const d = Math.hypot((spot.x * 0.5 + 0.5) * size.w - aim.x, ((0.5 - spot.y * 0.5) * size.h - aim.y) * 0.45);
      if (spot.z < 1 && d < least) [least, best] = [d, i];
    });
    const ready = state.order > 0.92;
    chosen = ready ? best : -1;

    const follow = 1 - Math.exp(-dt * 9);
    plates.forEach((p, i) => {
      const t = ease((state.order - p.delay) / 0.5);
      const near = chosen < 0 ? 0 : Math.exp(-((p.z - plates[chosen].z) ** 2) / 22);
      p.lift += (near * 4.6 - p.lift) * follow;
      p.glow += ((i === chosen ? 1 : near * 0.12) - p.glow) * follow;
      dummy.position.set(p.from.x * (1 - t), p.from.y * (1 - t) + p.lift, p.z + p.from.z * (1 - t));
      dummy.rotation.set(p.turn.x * (1 - t), p.turn.y * (1 - t) + Math.sin(time * 0.3 + i) * 0.4 * (1 - t), p.turn.z * (1 - t));
      dummy.updateMatrix();
      bodies.setMatrixAt(i, dummy.matrix);
      hearts.setMatrixAt(i, dummy.matrix);
      bodies.setColorAt(i, tint.copy(rest).lerp(lit, p.glow));
      hearts.setColorAt(i, tint.copy(asleep).lerp(awake, Math.min(p.glow * 1.6 + 0.25, 1)));
    });
    for (const mesh of [bodies, hearts]) {
      mesh.instanceMatrix.needsUpdate = true;
      mesh.instanceColor!.needsUpdate = true;
    }

    label.classList.toggle('on', chosen >= 0);
    if (chosen >= 0) {
      const p = plates[chosen];
      spot.set(4, 4.6 + p.lift, p.z).project(camera);
      const x = Math.min((spot.x * 0.5 + 0.5) * size.w, size.w - label.offsetWidth - 16);
      label.style.transform = `translate(${x}px, ${(0.5 - spot.y * 0.5) * size.h}px) translateY(-100%)`;
      if (label.dataset.path !== p.path) {
        label.dataset.path = p.path;
        label.textContent = p.path;
      }
    }
  }

  const view: View = { host, scene, camera, tick, resize: (w, h) => (size = { w, h }) };
  return { view, state };
}
