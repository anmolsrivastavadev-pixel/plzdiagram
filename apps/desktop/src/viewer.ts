import type { DiagramSpec } from "./generated/spec";
import type { Geometry, ResolvedLayout } from "./generated/layout";

export type DiagramDocument =
  | { kind: "spec"; spec: DiagramSpec }
  | { kind: "layout"; layout: ResolvedLayout };

export interface Processor {
  resolve(spec: DiagramSpec): Promise<ResolvedLayout>;
}

export interface Viewport<Dimension extends Geometry["dimension"]> {
  show(geometry: Extract<Geometry, { dimension: Dimension }>): void;
  dispose(): void;
}

export interface Viewer {
  open(document: DiagramDocument): Promise<void>;
  export(format: "svg" | "png"): Promise<Uint8Array>;
}
