// The logotype in 3D, at the foot of the page. The letters rise from the floor, the pointer carries the light.
import * as THREE from 'three';
import { GAP, GLYPHS, WIDTH } from '../glyphs';
import { color } from './palette';
import { block, letter } from './shapes';
import type { View } from './stage';

const DEPTH = 5;

export function createWord(host: HTMLElement, drift: () => THREE.Vector2) {
  const scene = new THREE.Scene();
  const nuit = color('nuit');
  scene.background = nuit;
  scene.fog = new THREE.Fog(nuit, 60, 130);
  const camera = new THREE.PerspectiveCamera(24, 1, 1, 300);

  const milk = new THREE.MeshPhysicalMaterial({ color: color('lait'), roughness: 0.5, clearcoat: 0.6, clearcoatRoughness: 0.2, envMapIntensity: 0.3 });
  const word = new THREE.Group();
  let x = -WIDTH / 2;
  const letters = GLYPHS.map((g, i) => {
    const mesh = new THREE.Mesh(letter(i, DEPTH), milk);
    mesh.position.x = x;
    mesh.castShadow = mesh.receiveShadow = true;
    word.add(mesh);
    x += g.width + GAP;
    return mesh;
  });
  const heart = new THREE.Mesh(block(2, 2, DEPTH), new THREE.MeshPhysicalMaterial({
    color: color('violet-400'), emissive: color('violet-600'), emissiveIntensity: 0.7, roughness: 0.3, clearcoat: 1,
  }));
  heart.position.set(4, 4, 0);
  letters[0].add(heart);
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(400, 200), new THREE.MeshStandardMaterial({ color: color('violet-300'), roughness: 0.95, envMapIntensity: 0 }));
  floor.rotation.x = -Math.PI / 2;
  floor.receiveShadow = true;
  scene.add(word, floor);

  // One lamp in front, to read the word. Another behind, so that the word casts its shadow towards us.
  const torch = new THREE.SpotLight(0xffffff, 2600, 140, 0.5, 0.8, 1.9);
  const back = new THREE.SpotLight(color('violet-500'), 2600, 160, 0.85, 0.9, 1.7);
  back.target.position.set(0, 0, 8);
  back.castShadow = true;
  back.shadow.mapSize.set(2048, 2048);
  back.shadow.bias = -0.0006;
  back.shadow.normalBias = 0.04;
  back.shadow.camera.near = 8;
  back.shadow.camera.far = 110;
  scene.add(torch, torch.target, back, back.target);

  const state = { rise: 0 };
  let portrait = false;

  function tick(_dt: number, time: number) {
    const p = drift();
    letters.forEach((mesh, i) => {
      const t = Math.min(Math.max((state.rise - i * 0.1) / 0.5, 0), 1);
      mesh.position.y = -8.4 * (1 - t) ** 3;
    });
    torch.position.set(p.x * 26 + Math.sin(time * 0.4) * 2, 20 + p.y * 6, 34);
    torch.target.position.set(p.x * 14, 9, 0);
    back.position.set(-p.x * 22 + Math.sin(time * 0.3) * 3, 21, -30);
    camera.position.set(p.x * 5, portrait ? 26 : 13 + p.y * 2, portrait ? 150 : 70);
    camera.lookAt(p.x * 1.5, portrait ? 4 : 3.4, 0);
  }

  const view: View = {
    host, scene, camera, tick,
    resize(w, h) {
      portrait = w / h < 1;
      // The word always fits the width, whatever the window.
      const distance = portrait ? 152 : 71;
      const half = Math.atan(((WIDTH * 0.57) / distance) * (h / w));
      camera.fov = THREE.MathUtils.clamp(THREE.MathUtils.radToDeg(half) * 2, 8, 40);
    },
  };
  return { view, state };
}
