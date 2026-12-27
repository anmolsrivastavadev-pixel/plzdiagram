import { type Box, type Camera, contains, fit, lookAt, visible, zoom } from "./camera";

const SVG = "http://www.w3.org/2000/svg";
/** Pointer travel, in pixels, that turns a click into a drag. */
const DRAG = 4;

export interface Viewer {
  /** Draw SVG from the Rust exporter. The stage must be on screen to be measured. */
  show(svg: string): void;
  fit(): void;
  zoomBy(factor: number): void;
  panBy(dx: number, dy: number): void;
  /** Mark a part and bring it into view. */
  select(id: string | null): void;
}

/** Shows a drawing by moving its viewBox, so lines, labels and highlights stay sharp and aligned. */
export function createViewer(
  stage: HTMLElement,
  onPick: (id: string | null) => void,
  onZoom: (percent: number) => void,
): Viewer {
  let svg: SVGSVGElement | undefined;
  let sheet: Box;
  let camera: Camera;
  let exportScale: number;
  let fitted = true;
  let parts = new Map<string, { group: SVGGElement; box: Box }>();

  const size = () => ({ width: stage.clientWidth, height: stage.clientHeight });

  function apply(): void {
    const view = size();
    if (!svg || !view.width || !view.height) return;
    if (fitted) camera = fit(sheet, view);
    const { x, y, width, height } = visible(camera, view);
    svg.setAttribute("viewBox", `${x} ${y} ${width} ${height}`);
    onZoom(Math.round((camera.scale / exportScale) * 100));
  }

  function move(next: Camera): void {
    camera = next;
    fitted = false;
    apply();
  }

  function zoomTo(factor: number, dx = 0, dy = 0): void {
    if (!svg) return;
    const whole = fit(sheet, size()).scale;
    const lowest = Math.min(whole, exportScale / 10);
    const highest = Math.max(whole, exportScale * 8);
    const scale = Math.min(Math.max(camera.scale * factor, lowest), highest);
    move(zoom(camera, sheet, scale, dx, dy));
  }

  function panBy(dx: number, dy: number): void {
    if (!svg) return;
    move(lookAt(camera, sheet, camera.x - dx / camera.scale, camera.y - dy / camera.scale));
  }

  function select(id: string | null): void {
    for (const [key, { group }] of parts) group.classList.toggle("selected", key === id);
    const box = id === null ? undefined : parts.get(id)?.box;
    if (!box) return;
    if (contains(visible(camera, size()), box)) return;
    move(lookAt(camera, sheet, box.x + box.width / 2, box.y + box.height / 2));
  }

  let drag: { id: number; x: number; y: number; part: string | null; moved: boolean } | undefined;
  stage.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || drag) return;
    const group = (event.target as Element).closest<SVGGElement>("[data-node]");
    const part = group?.dataset.node ?? null;
    drag = { id: event.pointerId, x: event.clientX, y: event.clientY, part, moved: false };
    stage.setPointerCapture(event.pointerId);
  });
  stage.addEventListener("pointermove", (event) => {
    if (event.pointerId !== drag?.id) return;
    const [dx, dy] = [event.clientX - drag.x, event.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < DRAG) return;
    stage.classList.add("dragging");
    drag = { ...drag, x: event.clientX, y: event.clientY, moved: true };
    panBy(dx, dy);
  });
  const release = (event: PointerEvent) => {
    if (event.pointerId !== drag?.id) return;
    const { part, moved } = drag;
    drag = undefined;
    stage.classList.remove("dragging");
    if (event.type === "pointerup" && !moved) onPick(part);
  };
  stage.addEventListener("pointerup", release);
  stage.addEventListener("pointercancel", release);

  stage.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      if (!event.ctrlKey && !event.metaKey) return panBy(-event.deltaX, -event.deltaY);
      const area = stage.getBoundingClientRect();
      // A mouse wheel notch is many times a trackpad pinch step, so cap it.
      const step = Math.min(Math.max(event.deltaY, -25), 25);
      zoomTo(
        Math.exp(-step / 100),
        event.clientX - area.x - area.width / 2,
        event.clientY - area.y - area.height / 2,
      );
    },
    { passive: false },
  );
  new ResizeObserver(apply).observe(stage);

  return {
    show(text) {
      const parsed = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
      svg = document.importNode(parsed, true) as Element as SVGSVGElement;
      const { x, y, width, height } = svg.viewBox.baseVal;
      sheet = { x, y, width, height };
      exportScale = svg.width.baseVal.value / width;
      // The accessible name moves to an attribute, because <title> is also a hover tooltip.
      const title = svg.querySelector("title");
      svg.setAttribute("aria-label", title?.textContent ?? "");
      title?.remove();
      svg.setAttribute("width", "100%");
      svg.setAttribute("height", "100%");
      fitted = true;
      stage.replaceChildren(svg);
      apply();

      parts = new Map();
      for (const group of svg.querySelectorAll<SVGGElement>("[data-node]")) {
        const box = group.getBBox();
        const halo = document.createElementNS(SVG, "rect");
        halo.setAttribute("class", "halo");
        halo.setAttribute("x", String(box.x - 4));
        halo.setAttribute("y", String(box.y - 4));
        halo.setAttribute("width", String(box.width + 8));
        halo.setAttribute("height", String(box.height + 8));
        halo.setAttribute("rx", "3");
        group.prepend(halo);
        parts.set(group.dataset.node ?? "", { group, box });
      }
    },
    fit() {
      fitted = true;
      apply();
    },
    zoomBy: (factor) => zoomTo(factor),
    panBy,
    select,
  };
}
