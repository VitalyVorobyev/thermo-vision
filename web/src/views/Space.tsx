import { ColormapLegend, colormapRgb } from "@vitavision/charts";
import { CameraFrustum, FrameAxes, PointCloud, SceneCanvas, useSceneColors } from "@vitavision/three-react";
import { Select, cn } from "@vitavision/ui";
import type {} from "@react-three/fiber";
import { type ReactNode, useMemo, useState } from "react";
import { BufferGeometry, Color, Float32BufferAttribute, Line, LineBasicMaterial, SRGBColorSpace } from "three";

import type { Budget, Pose } from "../kernel/types/budget-report";
import type { Manifest } from "../kernel/types/device-manifest";
import { type Axis, AXES } from "../model/answer";
import { signed } from "../model/format";
import { Boundary } from "./Boundary";
import { useWide } from "./useWide";
import { distance, exaggeration, extent, moved, placed, turned } from "../model/space";

const MAP = "blueOrange";
const FACTORS = [1, 10, 100, 1000, 10_000, 100_000];
const inWords = (factor: number) => (factor === 1 ? "as they are" : `${factor.toLocaleString("en")} times larger`);

/** The device and the error in space. `current` is false while a budget for newer inputs is on its way. */
export default function Space({
  budget,
  device,
  axis,
  current,
}: {
  budget: Budget;
  device: Manifest;
  axis: Axis;
  current: boolean;
}) {
  const { state, points, full } = budget;
  const wide = useWide();
  const { middle, radius } = useMemo(() => extent(state, points), [state, points]);
  const fitting = useMemo(() => exaggeration(state, radius), [state, radius]);
  const [chosen, setChosen] = useState<number | null>(null);
  const factor = chosen ?? fitting;

  const errors = useMemo(() => full.bias.map((bias) => bias.position[AXES.indexOf(axis)]! * 1e6), [full, axis]);
  const largest = Math.max(1e-3, ...errors.map(Math.abs));
  const cloud = useMemo(() => {
    const positions = points.flatMap((point) => placed(state.points_pose, point));
    const colors = errors.flatMap((error) => {
      const [red, green, blue] = colormapRgb(MAP, 0.5 + error / (2 * largest));
      return new Color().setRGB(red / 255, green / 255, blue / 255, SRGBColorSpace).toArray();
    });
    return { positions, colors };
  }, [state, points, errors, largest]);

  // The image of the first camera is upright.
  const first = state.cameras[0];
  const up = first ? turned(first.pose.rotation, [0, -1, 0]) : ([0, 0, 1] as const);
  const forward = first ? turned(first.pose.rotation, [0, 0, 1]) : ([1, 0, 0] as const);
  const side = first ? turned(first.pose.rotation, [1, 0, 0]) : ([0, 1, 0] as const);
  const eye = ([0, 1, 2] as const).map(
    (i) => middle[i] + radius * (0.8 * up[i] - 0.9 * forward[i] + 1.4 * side[i]),
  ) as [number, number, number];
  const scale = radius * 0.08;
  const links = (device.mechanics?.links ?? []).map(({ id, a, b }) => ({ id, ends: [a, b] }));

  const at = (now: boolean) => {
    const of = (pose: Pose, motion: readonly number[]) => (now ? moved(pose, motion, factor) : pose);
    const frames = new Map(state.frames.map(({ frame, pose, motion }) => [frame, of(pose, motion)]));
    return (
      <>
        {links.map(({ id, ends }) => {
          const [from, to] = ends.map((end) => frames.get(end)?.translation);
          return from && to && <Segment key={id} from={from} to={to} now={now} />;
        })}
        {now &&
          [...frames].map(([id, pose]) => (
            <At key={id} pose={pose}>
              <FrameAxes size={scale * 0.6} />
            </At>
          ))}
        {state.cameras.map(({ camera, pose, corners, drift }) => (
          <At key={camera} pose={of(pose, drift.motion)}>
            <CameraFrustum borderRays={corners.flat()} depth={scale * 2.5} active={now} />
          </At>
        ))}
      </>
    );
  };

  return (
    <section
      aria-label="In space"
      aria-busy={!current}
      className={cn("flex flex-col gap-4 transition-opacity", !current && "opacity-50")}
    >
      <div className="flex flex-wrap items-end justify-between gap-4">
        <p className="max-w-[60ch] text-sm text-fg-muted">
          The pale lines are the device as it was calibrated, the strong ones the device now. Seen from{" "}
          <span className="font-mono">{state.datum}</span>, which therefore does not move.
        </p>
        <div className="flex items-center gap-2 text-sm">
          <span aria-hidden className="whitespace-nowrap">
            Movements drawn
          </span>
          <Select
            aria-label="Movements drawn larger"
            value={chosen === null ? "fitting" : String(chosen)}
            onValueChange={(value) => setChosen(value === "fitting" ? null : Number(value))}
            options={[
              { value: "fitting", label: `${inWords(fitting)} (fits)` },
              ...FACTORS.map((value) => ({ value: String(value), label: inWords(value) })),
            ]}
          />
        </div>
      </div>
      <Boundary of={[budget]}>
        <SceneCanvas
          key={`${state.datum} ${radius.toPrecision(2)}`}
          className="aspect-video max-h-[32rem] w-full rounded-control border border-line"
          label="The device and the points of the volume"
          up={up}
          target={middle}
          eye={eye}
          grid={0}
          clip={[radius / 100, radius * 100]}
          toneMapping="none"
        >
          {at(false)}
          {at(true)}
          <PointCloud positions={cloud.positions} colors={cloud.colors} size={wide ? 9 : 5} sizeAttenuation={false} />
        </SceneCanvas>
      </Boundary>
      <ColormapLegend
        map={MAP}
        domain={[-largest, largest]}
        symmetric
        unit="µm"
        label={`Error along ${axis}`}
        ticks={[-largest, 0, largest]}
      />
      <Numbers budget={budget} />
    </section>
  );
}

function At({ pose, children }: { pose: Pose; children: ReactNode }) {
  return (
    <group position={pose.translation} quaternion={pose.rotation}>
      {children}
    </group>
  );
}

function Segment({ from, to, now }: { from: number[]; to: number[]; now: boolean }) {
  const colors = useSceneColors();
  const color = now ? colors.fg : colors.muted;
  const line = useMemo(() => {
    const geometry = new BufferGeometry();
    geometry.setAttribute("position", new Float32BufferAttribute([...from, ...to], 3));
    return new Line(geometry, new LineBasicMaterial({ color }));
  }, [from, to, color]);
  return <primitive object={line} />;
}

const HEAD = "px-2 py-1 text-right font-normal text-fg-muted first:pl-0 first:text-left";
const CELL = "px-2 py-1 text-right font-mono tabular-nums first:pl-0 first:text-left";

function Table({ label, head, rows }: { label: string; head: string[]; rows: string[][] }) {
  return (
    <div className="overflow-x-auto">
      <table aria-label={label} className="text-sm">
        <thead>
          <tr>
            {head.map((name) => (
              <th key={name} scope="col" className={HEAD}>
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(([name, ...cells]) => (
            <tr key={name} className="border-t border-line">
              <th scope="row" className={cn(CELL, "font-normal")}>
                {name}
              </th>
              {cells.map((cell, index) => (
                <td key={head[index + 1]} className={CELL}>
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Numbers({ budget: { state } }: { budget: Budget }) {
  const motion = (name: string, values: readonly number[]) => [
    name,
    ...values.slice(3).map((value) => signed(value * 1e6, 2)),
    (distance(values) * 1e6).toFixed(2),
    ...values.slice(0, 3).map((value) => signed(value * 1e6, 2)),
  ];
  return (
    <div className="flex flex-wrap gap-x-12 gap-y-6">
      <div className="flex min-w-0 flex-col gap-2">
        <h2 className="text-base font-semibold">How the frames have moved</h2>
        <p className="text-sm text-fg-muted">In the axes of each frame: shift in µm, rotation in µrad.</p>
        <Table
          label="How the frames have moved"
          head={["frame", "x", "y", "z", "distance", "about x", "about y", "about z"]}
          rows={[
            ...state.frames.map((frame) => motion(frame.frame, frame.motion)),
            ...state.cameras.map((camera) => motion(`camera ${camera.camera}`, camera.drift.motion)),
          ]}
        />
      </div>
      <div className="flex min-w-0 flex-col gap-2">
        <h2 className="text-base font-semibold">Temperatures</h2>
        <p className="text-sm text-fg-muted">In °C, when everything has settled.</p>
        <Table
          label="Temperatures"
          head={["node", "calibration", "now", "change"]}
          rows={state.nodes.map(({ node, reference_temperature: then, temperature }) => [
            node,
            (then - 273.15).toFixed(2),
            (temperature - 273.15).toFixed(2),
            signed(temperature - then, 2),
          ])}
        />
      </div>
    </div>
  );
}
