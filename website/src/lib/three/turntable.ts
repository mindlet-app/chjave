// The key on a turntable: turned with the mouse, a finger or the arrows. Let go, it keeps turning slowly.
import * as THREE from 'three';
import { SHANK, buildKey } from './key';
import { color } from './palette';
import type { View } from './stage';

export function createTurntable(host: HTMLElement) {
  const scene = new THREE.Scene();
  scene.background = color('nuit');
  const camera = new THREE.PerspectiveCamera(26, 1, 1, 200);
  const key = buildKey();
  key.group.position.z = SHANK * 0.42;
  const plate = new THREE.Group();
  plate.add(key.group);
  scene.add(plate);

  const sun = new THREE.DirectionalLight(0xffffff, 2);
  sun.position.set(-8, 14, 18);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  sun.shadow.bias = -0.0008;
  sun.shadow.normalBias = 0.03;
  Object.assign(sun.shadow.camera, { left: -16, right: 16, top: 16, bottom: -16, near: 1, far: 70 });
  const rim = new THREE.DirectionalLight(color('lavande'), 2.2);
  rim.position.set(14, -4, -8);
  scene.add(sun, rim);

  const state = { built: 0, yaw: -1.05, pitch: 0.2 };
  const speed = { yaw: 0.22, pitch: 0 };
  let held: { x: number; y: number } | null = null;

  host.addEventListener('pointerdown', (e) => {
    held = { x: e.clientX, y: e.clientY };
    host.setPointerCapture(e.pointerId);
    host.classList.add('held');
  });
  host.addEventListener('pointermove', (e) => {
    if (!held) return;
    speed.yaw = (e.clientX - held.x) * 0.45;
    speed.pitch = (e.clientY - held.y) * 0.3;
    state.yaw += speed.yaw / 60;
    state.pitch += speed.pitch / 60;
    held = { x: e.clientX, y: e.clientY };
  });
  const drop = () => { held = null; host.classList.remove('held'); };
  host.addEventListener('pointerup', drop);
  host.addEventListener('pointercancel', drop);
  host.addEventListener('keydown', (e) => {
    const push = { ArrowLeft: [-2.4, 0], ArrowRight: [2.4, 0], ArrowUp: [0, -1.6], ArrowDown: [0, 1.6] }[e.key];
    if (!push) return;
    e.preventDefault();
    [speed.yaw, speed.pitch] = push;
  });

  let portrait = false;
  function tick(dt: number) {
    if (!held) {
      const calm = 1 - Math.exp(-dt * 2.2);
      speed.yaw += (0.22 - speed.yaw) * calm;
      speed.pitch += ((0.2 - state.pitch) * 0.9 - speed.pitch) * calm;
      state.yaw += speed.yaw * dt;
      state.pitch += speed.pitch * dt;
    }
    state.pitch = THREE.MathUtils.clamp(state.pitch, -1, 1);
    plate.rotation.set(state.pitch, state.yaw, 0, 'XYZ');
    plate.position.set(portrait ? 0 : 5.4, portrait ? 4.6 : 0.6, 0);
    key.pose(state.built);
    camera.position.set(0, 0, portrait ? 76 : 42);
  }

  const view: View = { host, scene, camera, tick, resize: (w, h) => { portrait = w / h < 1; } };
  return { view, state };
}
