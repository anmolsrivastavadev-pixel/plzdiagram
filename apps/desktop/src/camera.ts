export interface Size {
  width: number;
  height: number;
}

export interface Box extends Size {
  x: number;
  y: number;
}

/** The drawing point at the middle of the view, and CSS pixels per drawing unit. */
export interface Camera {
  x: number;
  y: number;
  scale: number;
}

const MARGIN = 24;

/** Show the whole sheet, centered, with an even margin. */
export function fit(sheet: Box, view: Size): Camera {
  const room = (side: number) => Math.max(side - 2 * MARGIN, 1);
  return {
    x: sheet.x + sheet.width / 2,
    y: sheet.y + sheet.height / 2,
    scale: Math.min(room(view.width) / sheet.width, room(view.height) / sheet.height),
  };
}

/** The part of the drawing the view shows. */
export function visible(camera: Camera, view: Size): Box {
  const width = view.width / camera.scale;
  const height = view.height / camera.scale;
  return { x: camera.x - width / 2, y: camera.y - height / 2, width, height };
}

/** Center on a point, keeping the middle of the view on the sheet so it can't be lost. */
export function lookAt(camera: Camera, sheet: Box, x: number, y: number): Camera {
  const clamp = (value: number, start: number, length: number) =>
    Math.min(Math.max(value, start), start + length);
  return {
    x: clamp(x, sheet.x, sheet.width),
    y: clamp(y, sheet.y, sheet.height),
    scale: camera.scale,
  };
}

/** Change scale while the drawing point `dx`, `dy` pixels from the middle stays put. */
export function zoom(camera: Camera, sheet: Box, scale: number, dx = 0, dy = 0): Camera {
  const shift = 1 / camera.scale - 1 / scale;
  return lookAt({ ...camera, scale }, sheet, camera.x + dx * shift, camera.y + dy * shift);
}

export function contains(outer: Box, inner: Box): boolean {
  return (
    inner.x >= outer.x &&
    inner.y >= outer.y &&
    inner.x + inner.width <= outer.x + outer.width &&
    inner.y + inner.height <= outer.y + outer.height
  );
}
