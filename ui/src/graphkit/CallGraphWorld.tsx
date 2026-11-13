/**
 * CallGraphWorld — the system call graphs as a REGION of the 3D engine world (rendered inside GraphWorld3D's canvas as children).
 *
 *   - the walk / loops / routes planes (stage → function → call site, loop → site, route → guardrail) and one SITE pad per modality holding
 *     that modality's pipelines (graphkit/callGraphLayout.ts);
 *   - what the selected run (or every live run, in "global") actually did lights the nodes it touched: a node that ran is brighter, one that
 *     failed is red, one that fired in the last few seconds pulses; a node nothing was observed on stays dim — absence is not a verdict;
 *   - the traversal of the run is drawn as an animated path through the nodes in the order the events happened, with a travelling head;
 *   - click a node to select it: what it leads to (teal) and what reaches it (amber) light along the real edges, everything else dims.
 * It owns no data: layout, lighting and the path come in as props from the pure modules; selection intent goes back up.
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { useFrame } from "@react-three/fiber";
import type { ThreeEvent } from "@react-three/fiber";
import { Html, Line } from "@react-three/drei";
import * as THREE from "three";
import { reachable, type CGLit, type CGNode, type CGScene, type CGShape } from "./callGraphLayout";

const ACTIVE_SECONDS = 4;

export interface CallGraphRegionProps {
  scene: CGScene;
  /** where the region's local origin sits in world space */
  offset: [number, number, number];
  lit: CGLit;
  /** node indices in the order the run traversed them */
  path: number[];
  /** the META (background-loop) traversal, drawn as its own path in a second colour (meta calls belong to no task trace) */
  metaPath?: number[];
  selected: number | null;
  onSelect: (index: number | null) => void;
  /** click on a modality pad: the host view solos that modality's graph in the project world */
  onPad?: (modality: string) => void;
  showLabels: boolean;
}

const GEOMETRY: Record<CGShape, () => THREE.BufferGeometry> = {
  box: () => new THREE.BoxGeometry(1.5, 1.05, 1.05),
  octa: () => new THREE.OctahedronGeometry(0.95, 0),
  ico: () => new THREE.IcosahedronGeometry(0.9, 0),
  sphere: () => new THREE.SphereGeometry(0.8, 16, 12),
};

const COL = {
  ran: new THREE.Color("#ffffff"),
  failed: new THREE.Color("#ef4444"),
  up: new THREE.Color("#e0a15c"),
  down: new THREE.Color("#4fc3f7"),
  sel: new THREE.Color("#ffffff"),
};

const Group: React.FC<{
  shape: CGShape;
  items: CGNode[];
  lit: CGLit;
  selected: number | null;
  up: Set<number>;
  down: Set<number>;
  hovered: number | null;
  onSelect: (i: number | null) => void;
  onHover: (i: number | null) => void;
}> = ({ shape, items, lit, selected, up, down, hovered, onSelect, onHover }) => {
  const ref = useRef<THREE.InstancedMesh>(null);
  const dummy = useMemo(() => new THREE.Object3D(), []);
  const tint = useMemo(() => new THREE.Color(), []);
  const geometry = useMemo(() => GEOMETRY[shape](), [shape]);
  useEffect(() => () => geometry.dispose(), [geometry]);
  // is any run overlaid at all? (then unobserved nodes recede)
  const observed = useMemo(() => lit.lastTs.some((t) => t > 0), [lit]);

  const apply = React.useCallback(
    (nowMs: number) => {
      const mesh = ref.current;
      if (!mesh) return;
      for (let i = 0; i < items.length; i++) {
        const it = items[i];
        const idx = it.index;
        const ran = lit.runs[idx] > 0;
        const bad = lit.failed[idx] > 0;
        const isSel = idx === selected;
        const related = selected !== null && (up.has(idx) || down.has(idx));
        const dim = selected !== null && !isSel && !related;
        let scale = it.radius * (isSel ? 1.4 : idx === hovered ? 1.2 : 1) * (dim ? 0.7 : 1);
        tint.set(it.color);
        if (ran) tint.lerp(COL.ran, 0.32);
        if (bad) tint.lerp(COL.failed, 0.65);
        if (selected !== null && up.has(idx)) tint.lerp(COL.up, 0.55);
        else if (selected !== null && down.has(idx)) tint.lerp(COL.down, 0.55);
        if (isSel) tint.lerp(COL.sel, 0.6);
        if (dim) tint.multiplyScalar(0.25);
        else if (!ran && selected === null && observed) tint.multiplyScalar(0.62); // a run is overlaid: unobserved nodes recede
        if (lit.running[idx] > 0) {
          // IN FLIGHT (a start marker with no finished row yet): a steady pulse until the call finishes
          scale *= 1.12 + 0.18 * Math.sin(nowMs / 160);
          tint.lerp(COL.ran, 0.5);
        }
        const last = lit.lastTs[idx];
        if (last > 0) {
          const age = (nowMs - last) / 1000;
          if (age >= 0 && age < ACTIVE_SECONDS) {
            const k = 1 - age / ACTIVE_SECONDS;
            scale *= 1 + 0.7 * k * (0.55 + 0.45 * Math.sin(age * 10));
            tint.lerp(COL.ran, 0.6 * k);
          }
        }
        dummy.position.set(it.pos[0], it.pos[1], it.pos[2]);
        dummy.scale.setScalar(scale);
        dummy.updateMatrix();
        mesh.setMatrixAt(i, dummy.matrix);
        mesh.setColorAt(i, tint);
      }
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    },
    [items, lit, selected, up, down, hovered, dummy, tint, observed],
  );
  useEffect(() => {
    apply(Date.now());
  }, [apply]);

  // animate only while something fired recently
  const wasActive = useRef(false);
  useFrame(() => {
    const now = Date.now();
    let active = false;
    for (const it of items) {
      const t = lit.lastTs[it.index];
      if ((t > 0 && (now - t) / 1000 < ACTIVE_SECONDS) || lit.running[it.index] > 0) {
        active = true;
        break;
      }
    }
    if (active || wasActive.current) apply(now);
    wasActive.current = active;
  });

  const slotOf = (e: ThreeEvent<MouseEvent | PointerEvent>): number | null =>
    typeof e.instanceId === "number" && e.instanceId < items.length ? items[e.instanceId].index : null;
  if (items.length === 0) return null;
  return (
    <instancedMesh
      key={`${shape}:${items.length}`}
      ref={ref}
      args={[geometry, undefined as unknown as THREE.Material, items.length]}
      frustumCulled={false}
      onClick={(e) => {
        e.stopPropagation();
        const i = slotOf(e);
        if (i !== null) onSelect(i);
      }}
      onPointerMove={(e) => {
        e.stopPropagation();
        const i = slotOf(e);
        if (i !== hovered) onHover(i);
        document.body.style.cursor = i === null ? "default" : "pointer";
      }}
      onPointerOut={() => {
        onHover(null);
        document.body.style.cursor = "default";
      }}
    >
      <meshLambertMaterial />
    </instancedMesh>
  );
};

const Edges: React.FC<{ scene: CGScene; lit: CGLit; selected: number | null; up: Set<number>; down: Set<number> }> = ({ scene, lit, selected, up, down }) => {
  const objects = useMemo(() => {
    const base: number[] = [];
    const ran: number[] = [];
    const upL: number[] = [];
    const downL: number[] = [];
    const dim: number[] = [];
    for (const e of scene.edges) {
      const a = scene.nodes[e.a].pos;
      const b = scene.nodes[e.b].pos;
      const seg = [a[0], a[1], a[2], b[0], b[1], b[2]];
      if (selected !== null) {
        const inUp = (e.a === selected || up.has(e.a)) && (e.b === selected || up.has(e.b));
        const inDown = (e.a === selected || down.has(e.a)) && (e.b === selected || down.has(e.b));
        if (inUp) upL.push(...seg);
        else if (inDown) downL.push(...seg);
        else dim.push(...seg);
        continue;
      }
      if (lit.runs[e.a] > 0 && lit.runs[e.b] > 0) ran.push(...seg);
      else base.push(...seg);
    }
    const out: THREE.LineSegments[] = [];
    const build = (verts: number[], color: string, opacity: number) => {
      if (verts.length === 0) return;
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute(verts, 3));
      const s = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color, transparent: true, opacity, depthWrite: false }));
      s.frustumCulled = false;
      out.push(s);
    };
    build(base, "#6b8aa8", 0.38);
    build(ran, "#4fc3f7", 0.95);
    build(upL, "#e0a15c", 1);
    build(downL, "#4fc3f7", 1);
    build(dim, "#6b8aa8", 0.07);
    return out;
  }, [scene, lit, selected, up, down]);
  useEffect(
    () => () => {
      for (const o of objects) {
        o.geometry.dispose();
        (o.material as THREE.Material).dispose();
      }
    },
    [objects],
  );
  return (
    <>
      {objects.map((o, i) => (
        <primitive key={i} object={o} />
      ))}
    </>
  );
};

/** The traversal path with a travelling head: the order the run's events touched nodes, drawn as one polyline. */
const Trail: React.FC<{ scene: CGScene; path: number[]; color?: string; headColor?: string }> = ({ scene, path, color = "#fbbf24", headColor = "#fde68a" }) => {
  const head = useRef<THREE.Mesh>(null);
  const u = useRef(0);
  const points = useMemo(() => path.map((i) => new THREE.Vector3(...scene.nodes[i].pos)), [scene, path]);
  useEffect(() => {
    // a NEW run's path restarts the replay; a path that only grew keeps its head
    if (u.current > points.length - 1) u.current = 0;
  }, [points.length]);
  useFrame((_, dt) => {
    const m = head.current;
    if (!m || points.length === 0) return;
    const last = points.length - 1;
    u.current = Math.min(last, u.current + dt * 3.2);
    const i = Math.min(last - 1, Math.floor(u.current));
    if (last === 0) {
      m.position.copy(points[0]);
      return;
    }
    const f = u.current - i;
    m.position.lerpVectors(points[i], points[i + 1], Math.min(1, f));
  });
  if (points.length === 0) return null;
  return (
    <>
      {points.length > 1 && <Line points={points} color={color} lineWidth={2.2} transparent opacity={0.9} depthTest={false} />}
      <mesh ref={head} position={points[0]} renderOrder={6}>
        <sphereGeometry args={[0.55, 16, 12]} />
        <meshBasicMaterial color={headColor} depthTest={false} />
      </mesh>
    </>
  );
};

const Label: React.FC<{ pos: [number, number, number]; text: string; strong?: boolean }> = ({ pos, text, strong }) => (
  <Html position={pos} center zIndexRange={[20, 0]} style={{ pointerEvents: "none" }}>
    <div className={strong ? "gnw3d-label gnw3d-label-strong" : "gnw3d-label"}>{text}</div>
  </Html>
);

export const CallGraphRegion: React.FC<CallGraphRegionProps> = ({ scene, offset, lit, path, metaPath, selected, onSelect, onPad, showLabels }) => {
  const [hovered, setHovered] = useState<number | null>(null);
  const up = useMemo(() => (selected === null ? new Set<number>() : reachable(scene, selected, "up")), [scene, selected]);
  const down = useMemo(() => (selected === null ? new Set<number>() : reachable(scene, selected, "down")), [scene, selected]);
  const groups = useMemo(() => {
    const by: Record<CGShape, CGNode[]> = { box: [], octa: [], sphere: [], ico: [] };
    for (const n of scene.nodes) by[n.shape].push(n);
    return by;
  }, [scene]);
  const labelled = useMemo(() => {
    const s = new Set<number>();
    for (const n of scene.nodes) {
      if (n.kind === "stage" || n.kind === "loop" || n.kind === "route") s.add(n.index);
      else if (lit.runs[n.index] > 0 || n.index === selected) s.add(n.index);
    }
    return s;
  }, [scene, lit, selected]);
  const sel = selected !== null ? scene.nodes[selected] : null;
  const hov = hovered !== null ? scene.nodes[hovered] : null;

  return (
    <group position={offset}>
      {/* plane titles + faint plane outlines */}
      {scene.planes.map((p) => (
        <React.Fragment key={p.key}>
          <Line
            points={[
              [-3, p.height / 2 + 2, p.origin[2]],
              [p.width + 3, p.height / 2 + 2, p.origin[2]],
              [p.width + 3, -p.height / 2 - 1, p.origin[2]],
              [-3, -p.height / 2 - 1, p.origin[2]],
              [-3, p.height / 2 + 2, p.origin[2]],
            ]}
            color="#3b4a5c"
            lineWidth={1}
            transparent
            opacity={0.55}
          />
          <Label pos={[p.width / 2, p.height / 2 + 3.6, p.origin[2]]} text={`${p.key} — ${p.title}`} strong />
        </React.Fragment>
      ))}

      {/* modality site pads */}
      {scene.pads.map((p) => (
        <group key={p.key} position={p.center}>
          <mesh
            rotation={[-Math.PI / 2, 0, 0]}
            onClick={(e) => {
              e.stopPropagation();
              if (onPad && p.modality !== "general") onPad(p.modality);
            }}
          >
            <circleGeometry args={[p.radius, 48]} />
            <meshBasicMaterial color={p.color} transparent opacity={0.13} side={THREE.DoubleSide} depthWrite={false} />
          </mesh>
          <Line
            points={Array.from({ length: 49 }, (_, k) => [Math.cos((k / 48) * Math.PI * 2) * p.radius, 0.02, Math.sin((k / 48) * Math.PI * 2) * p.radius] as [number, number, number])}
            color={p.color}
            lineWidth={1}
            transparent
            opacity={0.6}
          />
          <Label pos={[0, 2.6, 0]} text={`${p.label} · ${p.count}`} />
        </group>
      ))}

      <Edges scene={scene} lit={lit} selected={selected} up={up} down={down} />
      {(Object.keys(groups) as CGShape[]).map((shape) => (
        <Group key={shape} shape={shape} items={groups[shape]} lit={lit} selected={selected} up={up} down={down} hovered={hovered} onSelect={onSelect} onHover={setHovered} />
      ))}
      <Trail scene={scene} path={path} />
      {metaPath && metaPath.length > 0 && <Trail scene={scene} path={metaPath} color="#e879f9" headColor="#f5d0fe" />}

      {showLabels &&
        Array.from(labelled).map((i) =>
          i === selected || i === hovered ? null : <Label key={`cl${i}`} pos={[scene.nodes[i].pos[0], scene.nodes[i].pos[1] + 1.5, scene.nodes[i].pos[2]]} text={scene.nodes[i].label} />,
        )}
      {sel && <Label pos={[sel.pos[0], sel.pos[1] + 1.9, sel.pos[2]]} text={sel.label} strong />}
      {hov && hov.index !== selected && <Label pos={[hov.pos[0], hov.pos[1] - 1.6, hov.pos[2]]} text={`${hov.label}${hov.node.file ? ` — ${hov.node.file}:${hov.node.line ?? ""}` : ""}`} strong />}
    </group>
  );
};

export default CallGraphRegion;
