/**
 * WorldTrail — the traversal of the watched run through the PROJECT world (rendered inside GraphWorld3D's canvas as a child).
 *
 * Each modality pipeline reports the nodes/edges it constructs as node events (WebSocket `node_event`); in arrival order they are the real
 * traversal of the modality graphs. This draws that order as one polyline through the world's nodes, with a travelling head, so a prompt that
 * is working on a modality is visible AT that modality's graph (its hub cluster), next to the construction pulses the world already shows.
 * Events whose node is not in the drawn layout (a graph not loaded yet, or trimmed from the drawn set) are counted and reported by the caller,
 * never silently dropped from the count.
 */
import React, { useMemo, useRef } from "react";
import { useFrame } from "@react-three/fiber";
import { Line } from "@react-three/drei";
import * as THREE from "three";
import type { WorldLayout } from "./layout3d";

export const WorldTrail: React.FC<{ layout: WorldLayout; path: number[] }> = ({ layout, path }) => {
  const head = useRef<THREE.Mesh>(null);
  const u = useRef(0);
  const points = useMemo(() => path.map((i) => new THREE.Vector3(...layout.nodes[i].pos)), [layout, path]);
  useFrame((_, dt) => {
    const m = head.current;
    if (!m || points.length === 0) return;
    const last = points.length - 1;
    if (u.current > last) u.current = 0;
    // faster for long trails so a big construction replays in a few seconds instead of minutes
    u.current = Math.min(last, u.current + dt * Math.max(3.2, last / 8));
    if (last === 0) {
      m.position.copy(points[0]);
      return;
    }
    const i = Math.min(last - 1, Math.floor(u.current));
    m.position.lerpVectors(points[i], points[i + 1], Math.min(1, u.current - i));
  });
  if (points.length === 0) return null;
  return (
    <>
      {points.length > 1 && <Line points={points} color="#22d3ee" lineWidth={1.8} transparent opacity={0.75} depthTest={false} />}
      <mesh ref={head} position={points[0]} renderOrder={6}>
        <sphereGeometry args={[0.5, 16, 12]} />
        <meshBasicMaterial color="#a5f3fc" depthTest={false} />
      </mesh>
    </>
  );
};

export default WorldTrail;
