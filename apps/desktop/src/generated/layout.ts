export type Geometry =
  | {
      dimension: "2d";
      scene: Scene;
    }
  | {
      dimension: "3d";
      scene: Scene2;
    };
export type Version = "0.1-draft";

export interface ResolvedLayout {
  geometry: Geometry;
  spec: DiagramSpec;
  version: Version;
}
export interface Scene {
  nodes: {
    [k: string]: Placement;
  };
  routes: [number, number][][];
}
export interface Placement {
  max: [number, number];
  min: [number, number];
  ports: {
    [k: string]: [number, number];
  };
}
export interface Scene2 {
  nodes: {
    [k: string]: Placement2;
  };
  routes: [number, number, number][][];
}
export interface Placement2 {
  max: [number, number, number];
  min: [number, number, number];
  ports: {
    [k: string]: [number, number, number];
  };
}
export interface DiagramSpec {
  domain: string;
  edges?: Edge[];
  nodes: Node[];
  title?: string | null;
  version?: "0.1-draft";
}
export interface Edge {
  from: string;
  label?: string | null;
  to: string;
}
export interface Node {
  id: string;
  label?: string | null;
  props?: {
    [k: string]: unknown;
  };
  type: string;
}
