import { useEffect, useRef } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import type { Solid } from '../../lib/api';

const COLOURS: Record<string, number> = {
  concrete: 0x94a3b8,
  gabion: 0xa8a29e,
  soil: 0xc9b37e,
  aggregate: 0x93c5fd,
  asphalt: 0x475569,
};

function toShape(solid: Solid): THREE.Shape {
  const shape = new THREE.Shape(solid.profile.map(([x, y]) => new THREE.Vector2(x, y)));
  for (const hole of solid.holes ?? []) {
    shape.holes.push(new THREE.Path(hole.map(([x, y]) => new THREE.Vector2(x, y))));
  }
  return shape;
}

interface Props {
  solids: Solid[];
  /** Accessible name for the canvas, e.g. "3D model of the retaining wall". */
  title: string;
}

/** Orbitable 3D view of a generated design. Drag to rotate, scroll to zoom, right-drag to pan. */
export function ModelView({ solids, title }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const container = ref.current;
    if (!container) return;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0xf1f5f9);

    const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000);
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(window.devicePixelRatio);
    container.appendChild(renderer.domElement);

    scene.add(new THREE.AmbientLight(0xffffff, 0.7));
    const sun = new THREE.DirectionalLight(0xffffff, 0.9);
    sun.position.set(20, 40, 30);
    scene.add(sun);

    const group = new THREE.Group();
    const disposables: { dispose: () => void }[] = [];
    for (const solid of solids) {
      const geometry = new THREE.ExtrudeGeometry(toShape(solid), {
        depth: solid.length,
        bevelEnabled: false,
      });
      geometry.translate(0, 0, solid.z0);
      const material = new THREE.MeshStandardMaterial({
        color: COLOURS[solid.material] ?? 0x94a3b8,
        transparent: solid.opacity < 1,
        opacity: solid.opacity,
        depthWrite: solid.opacity >= 1,
      });
      group.add(new THREE.Mesh(geometry, material));
      disposables.push(geometry, material);
      if (solid.opacity >= 1) {
        const edges = new THREE.EdgesGeometry(geometry, 30);
        const lines = new THREE.LineSegments(edges, new THREE.LineBasicMaterial({ color: 0x1e293b }));
        group.add(lines);
        disposables.push(edges, lines.material as THREE.Material);
      }
    }
    scene.add(group);

    // Frame the whole model.
    const box = new THREE.Box3().setFromObject(group);
    const size = box.getSize(new THREE.Vector3());
    const centre = box.getCenter(new THREE.Vector3());
    const radius = Math.max(size.x, size.y, size.z, 1);
    const grid = new THREE.GridHelper(radius * 3, 30, 0x94a3b8, 0xe2e8f0);
    grid.position.set(centre.x, box.min.y, centre.z);
    scene.add(grid);
    disposables.push(grid.geometry);

    camera.position.set(centre.x + radius * 1.1, centre.y + radius * 0.9, centre.z + radius * 1.4);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.copy(centre);
    controls.enableDamping = true;
    controls.update();

    const resize = () => {
      const w = container.clientWidth || 600;
      const h = container.clientHeight || 400;
      renderer.setSize(w, h);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(container);

    let frame = 0;
    const tick = () => {
      controls.update();
      renderer.render(scene, camera);
      frame = requestAnimationFrame(tick);
    };
    tick();

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      controls.dispose();
      disposables.forEach((d) => d.dispose());
      renderer.dispose();
      renderer.domElement.remove();
    };
  }, [solids]);

  return (
    <div
      ref={ref}
      role="img"
      aria-label={`${title}. Drag to rotate, scroll to zoom.`}
      className="w-full h-[420px] border border-gray-200 rounded-lg overflow-hidden"
    />
  );
}
