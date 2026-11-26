/**
 * Viewer registry — which NATIVE viewer opens which file type / modality. Additive: a new viewer is one entry. Components are lazy so three.js is only loaded when a 3D
 * viewer is actually opened. Every viewer takes `{ file: File }` (a dropped / chosen file, or text fetched through the Electron files bridge) and reads the RAW data itself.
 */
import React from "react";

export interface ViewerEntry {
  id: string;
  label: string;
  modality: string;
  extensions: string[];
  component: React.LazyExoticComponent<React.ComponentType<{ file: File }>>;
  /** honest state of the viewer */
  status: "built" | "proposed";
  note?: string;
}

export const VIEWERS: ViewerEntry[] = [
  { id: "mesh", label: "3D mesh", modality: "3D", extensions: ["obj", "stl", "ply", "gltf", "glb"], component: React.lazy(() => import("./components/MeshFileViewer")), status: "built" },
  { id: "pcb", label: "PCB board", modality: "electronics", extensions: ["kicad_pcb", "gbr", "gtl", "gbl", "gto", "gbo", "gts", "gbs", "gtp", "gbp", "gko", "gm1", "drl", "xln"], component: React.lazy(() => import("./components/PcbFileViewer")), status: "built" },
  { id: "image", label: "Image", modality: "image", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"], component: React.lazy(() => import("./components/ImageViewer")), status: "built" },
  { id: "audio", label: "Audio", modality: "audio", extensions: ["wav", "mp3", "flac", "ogg", "m4a", "aac", "opus"], component: React.lazy(() => import("./components/AudioViewer")), status: "built" },
  { id: "schematic", label: "Schematic", modality: "electronics", extensions: ["kicad_sch"], component: React.lazy(() => import("./components/SchematicFileViewer")), status: "built" },
  { id: "cad", label: "CAD part (B-rep)", modality: "CAD", extensions: ["step", "stp", "iges", "igs", "brep", "brp", "fcstd"], component: React.lazy(() => import("./components/CadFileViewer")), status: "proposed", note: "needs the proposed cad_tessellate tool; says so instead of faking a render" },
];

export function viewerForFile(name: string): ViewerEntry | null {
  const e = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
  return VIEWERS.find((v) => v.extensions.includes(e)) ?? null;
}
