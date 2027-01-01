import { Matrix4, Quaternion, Vector3 } from "three";
import { expect, test } from "vitest";

import type { DeviceState, Pose } from "../kernel/types/budget-report";
import { exaggeration, extent, moved, placed } from "./space";

const turn = new Quaternion().setFromAxisAngle(new Vector3(1, 2, -2).normalize(), 0.7);
const pose: Pose = { rotation: turn.toArray(), translation: [0.1, -0.2, 0.3] };
const matrix = ({ rotation, translation }: Pose) =>
  new Matrix4().compose(new Vector3(...translation), new Quaternion(...rotation), new Vector3(1, 1, 1));

test("a motion is in the axes of the frame, and is drawn larger", () => {
  const motion = [1e-5, -2e-5, 3e-5, 4e-6, 5e-6, -6e-6];
  const [rx, ry, rz, tx, ty, tz] = motion.map((value) => value * 1000) as [
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const rotation = new Vector3(rx, ry, rz);
  const step = new Matrix4().compose(
    new Vector3(tx, ty, tz),
    new Quaternion().setFromAxisAngle(rotation.clone().normalize(), rotation.length()),
    new Vector3(1, 1, 1),
  );
  const expected = matrix(pose).multiply(step);
  matrix(moved(pose, motion, 1000)).elements.forEach((value, index) => {
    expect(value).toBeCloseTo(expected.elements[index]!, 12);
  });
  expect(moved(pose, [0, 0, 0, 0, 0, 0], 1000)).toEqual(pose);
  const point = new Vector3(1, 2, 3).applyMatrix4(matrix(pose));
  placed(pose, [1, 2, 3]).forEach((value, axis) => expect(value).toBeCloseTo(point.getComponent(axis), 12));
});

test("what the view shows, and how much larger", () => {
  const none = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };
  const state = (shift: number, rotation = 0) =>
    ({
      points_pose: { rotation: [0, 0, 0, 1], translation: [0, 0, 1] },
      frames: [{ frame: "a", pose: none, motion: [0, 0, 0, 0, 0, 0] }],
      cameras: [{ camera: "b", pose: none, drift: { motion: [rotation, 0, 0, shift, 0, 0] } }],
    }) as unknown as DeviceState;
  // From 0 to 2 m along z.
  expect(extent(state(0), [[0, 0, 1]])).toEqual({ middle: [0, 0, 1], radius: 1 });
  // 8 cm are wanted.
  expect(
    [state(0), state(1e-5), state(3e-5), state(0.07), state(0.5), state(0, 1e-5)].map((of) => exaggeration(of, 1)),
  ).toEqual([1, 5000, 2000, 1, 1, 5000]);
});
