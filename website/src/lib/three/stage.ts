import * as THREE from 'three';

/** A scene attached to a block of the page. */
export interface View {
  host: HTMLElement;
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  /** Called at each frame, only while the scene is on screen. */
  tick(dt: number, time: number): void;
  resize?(width: number, height: number): void;
}

/**
 * One renderer for the whole page. Its canvas moves from block to block:
 * two 3D scenes are never visible at once, and nothing runs off screen.
 */
class Stage {
  readonly renderer: THREE.WebGLRenderer;
  readonly environment: THREE.Texture;
  readonly pointer = new THREE.Vector2();
  private readonly smooth = new THREE.Vector2();
  private readonly views = new Map<Element, View>();
  private readonly visible = new Set<View>();
  private active?: View;
  private last = 0;
  private frame = 0;
  private readonly still = matchMedia('(prefers-reduced-motion: reduce)');

  constructor() {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' });
    this.renderer.toneMapping = THREE.NeutralToneMapping;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.domElement.setAttribute('aria-hidden', 'true');
    this.environment = this.studio();

    addEventListener('pointermove', (e) => {
      this.pointer.set((e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2);
    }, { passive: true });
    document.addEventListener('visibilitychange', () => this.wake());
    this.still.addEventListener('change', () => this.wake());
  }

  /** A photo studio: a black room and a few light panels, for sharp reflections on the edges. */
  private studio() {
    const room = new THREE.Scene();
    room.background = new THREE.Color(0x07070a);
    const panel = (hex: number, power: number, w: number, h: number, x: number, y: number, z: number) => {
      const material = new THREE.MeshBasicMaterial({ color: new THREE.Color(hex).multiplyScalar(power), side: THREE.DoubleSide });
      const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h), material);
      mesh.position.set(x, y, z);
      mesh.lookAt(0, 0, 0);
      room.add(mesh);
    };
    panel(0xffffff, 9, 10, 5, 0, 12, 3);
    panel(0xfff4e2, 5, 3, 12, -12, 2, 4);
    panel(0xb6aeee, 9, 3, 12, 12, 0, -3);
    panel(0xffffff, 2.2, 14, 6, 0, 1, 14);
    panel(0x715ebb, 4, 12, 3, 0, -10, 2);
    const generator = new THREE.PMREMGenerator(this.renderer);
    const { texture } = generator.fromScene(room, 0.03);
    generator.dispose();
    return texture;
  }

  add(view: View) {
    view.scene.environment = this.environment;
    this.views.set(view.host, view);
    this.watcher.observe(view.host);
    this.sizes.observe(view.host);
  }

  private readonly watcher = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      const view = this.views.get(entry.target)!;
      if (entry.isIntersecting) this.visible.add(view);
      else this.visible.delete(view);
    }
    const next = [...this.visible].at(-1);
    if (next && next !== this.active) this.show(next);
    this.wake();
  });

  private readonly sizes = new ResizeObserver((entries) => {
    if (entries.some((e) => e.target === this.active?.host)) this.fit();
  });

  private show(view: View) {
    this.active = view;
    view.host.prepend(this.renderer.domElement);
    this.fit();
  }

  private fit() {
    const view = this.active!;
    const { clientWidth: w, clientHeight: h } = view.host;
    if (!w || !h) return;
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, w < 700 ? 1.75 : 2));
    this.renderer.setSize(w, h, false);
    view.camera.aspect = w / h;
    view.resize?.(w, h);
    view.camera.updateProjectionMatrix();
    this.draw(0);
  }

  /** The smoothed pointer, from -1 to 1. */
  get drift() {
    return this.smooth;
  }

  private draw(dt: number) {
    const view = this.active;
    if (!view) return;
    this.smooth.lerp(this.pointer, 1 - Math.exp(-dt * 4));
    view.tick(dt, performance.now() / 1000);
    this.renderer.render(view.scene, view.camera);
  }

  private readonly loop = (now: number) => {
    this.frame = 0;
    const dt = Math.min((now - this.last) / 1000, 0.05);
    this.last = now;
    this.draw(dt);
    this.wake();
  };

  /** Restarts the loop if there is something to see. With reduced motion, one frame is enough. */
  wake() {
    if (this.frame || document.hidden || !this.visible.size) return;
    if (this.still.matches) this.draw(0);
    else this.frame = requestAnimationFrame(this.loop);
  }
}

let stage: Stage | null | undefined;

/** The renderer, or null without WebGL 2: the page then reads without 3D. */
export function getStage(): Stage | null {
  if (stage === undefined) {
    try {
      stage = new Stage();
    } catch {
      stage = null;
      document.documentElement.classList.add('no-3d');
    }
  }
  return stage;
}
