// The device in space, as it was calibrated and as it is now. The movements are too small to see, so they are drawn larger by a factor.

import type { DeviceState, Pose } from "../kernel/types/budget-report";

type Vector = [number, number, number];

const add = (a: Vector, b: Vector): Vector => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const times = (a: Vector, factor: number): Vector => [a[0] * factor, a[1] * factor, a[2] * factor];
const cross = (a: Vector, b: Vector): Vector => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

export function turned([x, y, z, w]: Pose["rotation"], vector: Vector): Vector {
  const axis: Vector = [x, y, z];
  const twice = times(cross(axis, vector), 2);
  return add(add(vector, times(twice, w)), cross(axis, twice));
}

/** A place in the datum for a point in a frame with this pose. */
export const placed = (pose: Pose, point: Vector): Vector => add(pose.translation, turned(pose.rotation, point));

/** The pose after `factor` times a small motion `[rx, ry, rz, tx, ty, tz]`, which is in the axes of the frame. */
export function moved(pose: Pose, motion: readonly number[], factor: number): Pose {
  const [rx = 0, ry = 0, rz = 0, tx = 0, ty = 0, tz = 0] = motion;
  const angle = Math.hypot(rx, ry, rz) * factor;
  const half = angle === 0 ? 0 : (Math.sin(angle / 2) / angle) * factor;
  const [x, y, z, w] = pose.rotation;
  const [a, b, c, d] = [rx * half, ry * half, rz * half, Math.cos(angle / 2)];
  return {
    rotation: [
      w * a + x * d + y * c - z * b,
      w * b - x * c + y * d + z * a,
      w * c + x * b - y * a + z * d,
      w * d - x * a - y * b - z * c,
    ],
    translation: add(pose.translation, turned(pose.rotation, times([tx, ty, tz], factor))),
  };
}

/** What the view has to show: the middle of it, and the largest distance from there. */
export function extent(state: DeviceState, points: readonly Vector[]) {
  const places = [
    ...[...state.frames, ...state.cameras].map(({ pose }) => pose.translation),
    ...points.map((point) => placed(state.points_pose, point)),
  ];
  const ends = ([0, 1, 2] as const).map((axis) => {
    const values = places.map((place) => place[axis]);
    return [Math.min(...values), Math.max(...values)] as const;
  });
  const middle = ends.map(([low, high]) => (low + high) / 2) as Vector;
  return { middle, radius: Math.max(1e-3, Math.hypot(...ends.map(([low, high]) => (high - low) / 2))) };
}

/** How far something has moved, in metres. */
export const distance = (motion: readonly number[]) => Math.hypot(...motion.slice(3));

/** A round factor, 1, 2 or 5 times a power of ten, with which the largest movement is clearly seen. It is 1 if nothing has moved. */
export function exaggeration(state: DeviceState, radius: number): number {
  const motions = [...state.frames.map((frame) => frame.motion), ...state.cameras.map((camera) => camera.drift.motion)];
  // A rotation counts by what it does at the distance of the points.
  const size = Math.max(0, ...motions.map((motion) => distance(motion) + radius * Math.hypot(...motion.slice(0, 3))));
  const wanted = (0.08 * radius) / size;
  if (!Number.isFinite(wanted) || wanted <= 1) return 1;
  const power = 10 ** Math.floor(Math.log10(wanted));
  return power * (wanted >= 5 * power ? 5 : wanted >= 2 * power ? 2 : 1);
}
