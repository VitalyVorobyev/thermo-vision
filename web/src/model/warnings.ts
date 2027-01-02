import type { OpticsWarning, Warning } from "../kernel/types/budget-report";
import { ZERO_CELSIUS } from "./format";

const celsius = (kelvin: number) => `${Number((kelvin - ZERO_CELSIUS).toFixed(1))} °C`;
const between = ([low, high]: [number, number]) => `${celsius(low)} to ${celsius(high)}`;

/** A warning in words. A kind that is missing here does not compile. */
export function inWords(warning: Warning | OpticsWarning): string {
  switch (warning.kind) {
    case "thick_node":
      return `Node ${warning.node}: the temperature varies across the part (Biot number ${warning.biot.toFixed(2)}). Divide it across its thickness.`;
    case "long_node":
      return `Node ${warning.node}: the temperature varies along the part ((m l)² = ${warning.ratio.toFixed(2)}). Divide it into more nodes, whose surfaces in a cavity need a common wall.`;
    case "not_checked":
      return `Node ${warning.node}: it was not checked if one temperature is enough, because material ${warning.material} has no conductivity.`;
    case "outside_validity":
      return `Coupling ${warning.coupling}: its ${warning.quantity} is meant for ${between(warning.valid)}, but is used at ${celsius(warning.temperature)}.`;
    case "node_outside_validity":
      return `Node ${warning.node} has ${celsius(warning.temperature)}. Not every heat capacity, expansion coefficient or elastic modulus that depends on it is meant for that; ${warning.valid[0] <= warning.valid[1] ? `all of them are meant for ${between(warning.valid)}` : "no temperature suits all of them"}.`;
    case "part_outside_validity":
      return `Part ${warning.part}: the ${warning.quantity} of its material is meant for ${between(warning.valid)}, but a place of it has ${celsius(warning.temperature)}.`;
    case "unusual_air":
      return `Coupling ${warning.coupling}: the air has ${celsius(warning.temperature)}, but the data on air are meant for ${between([200, 400])}.`;
    case "turbulent_air":
      return `Coupling ${warning.coupling}: the formula for natural convection holds up to a Rayleigh number of 1e9, here it is ${warning.rayleigh.toExponential(1)}.`;
    case "part_without_node":
      return `Part ${warning.part} has no node, so the heat that it stores is missing${warning.capacity === null ? "" : ` (${warning.capacity.toFixed(1)} J/K)`}.`;
    case "heat_not_in_mesh":
      return `${warning.element === "part" ? "Part" : "Node"} ${warning.id} is not in the mesh, so the heat that it stores is missing${warning.capacity === null ? "" : ` (${warning.capacity.toFixed(1)} J/K)`}.`;
    case "hold_not_used":
      return `Coupling ${warning.coupling}: how this joint holds its parts is not taken into account. Here no joint forces a part.`;
    case "heated_lens":
      return `Camera ${warning.camera}: source ${warning.source} heats the lens on one side or at its edge, which is not in the model.`;
  }
}
