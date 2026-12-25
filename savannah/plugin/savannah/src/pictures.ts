/** The pictures on the settings' choices, as canvas commands. */
import { onWindows } from "./platform.ts";

export const PICTURE = { width: 246, height: 40 };

type Point = [number, number];

/** The top of the sidebar at its real size: the lights, its own button, back, forward and reload. */
export const sidebarButtons = (size: number, ardias: boolean) => (ink: string): object[] => {
  const middle = PICTURE.height / 2;
  const width = ardias ? 2 : 1.3;
  const [toggle, reload, step] = ardias ? [104, 224, 36] : [108, 220.75, 38];
  const stroke = (points: Point[]) => ({ type: "polyline" as const, points, stroke: ink, width });
  const arrow = (x: number, way: 1 | -1) =>
    stroke([[x + way * size * 0.2, middle - size * 0.4], [x - way * size * 0.2, middle], [x + way * size * 0.2, middle + size * 0.4]]);
  const side = { w: size * 1.15, h: size * 0.88 };
  const left = toggle - side.w / 2;
  const top = middle - side.h / 2;
  const round = size * 0.43;
  const turn = Array.from({ length: 25 }, (_, at): Point => {
    const angle = -0.9 + (at / 24) * 5.1;
    return [reload + round * Math.cos(angle), middle + round * Math.sin(angle)];
  });
  const [x, y] = turn[0];
  return [
    ...(onWindows ? [] : ["#ff5f57", "#febc2e", "#28c840"]).map((fill, at) => ({ type: "circle" as const, cx: 20 + at * 23, cy: middle, r: 6.5, fill })),
    { type: "roundedRect" as const, x: left, y: top, ...side, radius: size * 0.18, stroke: ink, width },
    { type: "line" as const, x1: left + side.w * 0.36, y1: top, x2: left + side.w * 0.36, y2: top + side.h, stroke: ink, width },
    arrow(reload - 2 * step, 1),
    arrow(reload - step, -1),
    stroke(turn),
    stroke([[x + size * 0.04, y - size * 0.32], [x, y], [x - size * 0.32, y + size * 0.02]]),
  ];
};
