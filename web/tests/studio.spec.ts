import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

import AxeBuilder from "@axe-core/playwright";
import { type Locator, type Page, expect, test } from "@playwright/test";

import type { BudgetReport } from "../src/kernel/types/budget-report";
import type { CompensationStudy } from "../src/kernel/types/compensation-study";
import type { Manifest } from "../src/kernel/types/device-manifest";
import type { Scenario } from "../src/kernel/types/scenario";
import type { WarmUpReport } from "../src/kernel/types/warm-up-report";

const ROOT = resolve(import.meta.dirname, "../..");
const PROGRAM = process.env.PROGRAM ?? join(ROOT, "target/debug/thermo-vision");
const example = (name: string) => join(ROOT, "examples", name);

/** The result of the program for the two documents that the page saves. */
async function program<T>(page: Page, ...command: string[]): Promise<T> {
  const folder = mkdtempSync(join(tmpdir(), "studio-"));
  const files: string[] = [];
  for (const name of ["device", "scenario"]) {
    const download = page.waitForEvent("download");
    await page.getByRole("button", { name: `Save ${name}` }).click();
    const file = join(folder, `${name}.json`);
    await (await download).saveAs(file);
    files.push(file);
  }
  const [name = "", ...options] = command;
  const text = execFileSync(PROGRAM, [name, ...files, ...options, "--json"], { encoding: "utf8", maxBuffer: 1 << 28 });
  return JSON.parse(text) as T;
}

/** As on the page: micrometres with a sign. */
function um(metres: number): string {
  const text = Math.abs(metres * 1e6).toFixed(1);
  return text === "0.0" ? text : `${metres < 0 ? "−" : "+"}${text}`;
}

const open = (page: Page, name: string, content: unknown) =>
  page
    .locator("input[type=file]")
    .first()
    .setInputFiles({
      name,
      mimeType: "application/json",
      buffer: Buffer.from(typeof content === "string" ? content : JSON.stringify(content)),
    });
const manifest = () => JSON.parse(readFileSync(example("stereo-rig.json"), "utf8")) as Manifest;

const settled = (page: Page) => expect(page.getByTestId("interval")).toContainText("95 % of the devices");
const field = (page: Page, name: string) => page.getByRole("spinbutton", { name: `${name}, value` });

async function compare(page: Page) {
  await settled(page);
  const { budget, uncertainty } = await program<BudgetReport>(page, "budget");
  const at = budget.full.worst_point;
  for (const [index, axis] of ["x", "y", "z"].entries()) {
    await page.getByRole("radio", { name: axis, exact: true }).check({ force: true });
    await expect(page.getByTestId("error")).toHaveText(`${um(budget.full.bias[at]!.position[index]!)} µm`);
    const [low, high] = uncertainty!.full.position[index]!.interval;
    await expect(page.getByTestId("interval")).toContainText(`${um(low)} to ${um(high)} µm`);
    const rows = page.getByRole("table", { name: "Error by cause" }).getByRole("row");
    for (const [place, { load, bias }] of budget.loads.entries()) {
      const row = rows.filter({
        has: page.getByRole("rowheader", { name: load === "ambient" ? /^room/ : new RegExp(`^${load}`) }),
      });
      await expect(row).toContainText(um(bias.total.bias[at]!.position[index]!));
      const ends = uncertainty!.loads[place]!.bias.position[index]!.interval;
      for (const end of ends) await expect(row).toContainText(um(end));
      for (const part of [bias.rotation, bias.translation, bias.focal_length, bias.principal_point, bias.tilt]) {
        const value = um(part.bias[at]!.position[index]!);
        if (value !== "0.0") await expect(row).toContainText(value);
      }
    }
    const sum = budget.loads.reduce((total, { bias }) => total + bias.total.bias[at]!.position[index]!, 0);
    const together = rows.filter({ has: page.getByRole("rowheader", { name: /^all together/ }) });
    await expect(together).toContainText(um(sum));
    const difference = budget.full.bias[at]!.position[index]! - sum;
    await expect(page.getByText("The full calculation differs")).toContainText(`their sum by ${um(difference)} µm`);
    const first = uncertainty!.full.position[index]!.inputs[0]!;
    const share = page.getByRole("region", { name: "What to measure first" }).getByRole("listitem").first();
    if (first.share < 0.01) await expect(share).toHaveCount(0);
    else await expect(share).toContainText(`${(first.share * 100).toFixed(0)} %`);
  }
  const limits = page.getByRole("region", { name: "Limits" });
  const assumed = budget.assumed;
  const summary = limits.getByText(`${assumed.length} assumed values of the description can change this result.`);
  const first = limits.getByTitle(assumed[0]!.place, { exact: true });
  await expect(summary).toBeVisible();
  // It stays open when the result changes.
  if (!(await first.isVisible())) await summary.click();
  await expect(first).toBeVisible();
  await expect(limits.getByTitle(assumed.at(-1)!.place, { exact: true })).toBeVisible();
  const rms = budget.full.rms.map((value) => (value * 1e6).toFixed(1)).join(", ");
  await expect(limits).toContainText(`${rms} µm along x, y, z, from ${budget.points.length} points`);
  await expect(limits).toContainText(`${Math.abs(budget.full.largest_epipolar_error).toFixed(3)} px`);
}

test("the page shows the numbers of the program, and follows a change without a button", async ({ page }) => {
  await page.goto("./");
  await compare(page);
  const first = await page.getByTestId("error").textContent();
  await field(page, "Room").fill("27.5");
  await expect(page.getByTestId("error")).not.toHaveText(first!);
  await field(page, "board").fill("7.3");
  await field(page, "camera_right").fill("1.9");
  await compare(page);
});

test("the error over time is that of the program", async ({ page }) => {
  await page.goto("./");
  await field(page, "Room").fill("29");
  await page.getByRole("combobox", { name: "Before that, the device" }).click();
  await page.getByRole("option", { name: "Was switched off" }).click();
  const time = page.getByRole("region", { name: "Error over time" });
  await expect(time).toHaveAttribute("aria-busy", "false");
  const { warm_up: warmUp } = await program<WarmUpReport>(page, "warm-up", "--samples", "0");
  // Heat capacities only matter here.
  const capacity = warmUp.assumed.find(({ place }) => place.endsWith(".capacity"))!;
  await page.getByText(`${warmUp.assumed.length} assumed values of the description can change this result.`).click();
  await expect(page.getByTitle(capacity.place, { exact: true })).toBeVisible();
  const at = warmUp.worst_point;
  await expect(time).toContainText(`It settles at ${um(warmUp.settled.bias[at]!.position[2])} µm`);
  // The line itself: its first point against its last one gives the scale, all others must fit.
  const errors = warmUp.steps.map((step) => step.bias.bias[at]!.position[2]);
  const path = await time
    .locator("svg path[d^='M']")
    .evaluateAll((paths) => paths.map((found) => found.getAttribute("d")!));
  const points = path
    .map((d) => [...d.matchAll(/[ML]\s*(-?[\d.]+)[ ,](-?[\d.]+)/g)].map(([, , y]) => Number(y)))
    .find((found) => found.length === errors.length)!;
  const scale = (points.at(-1)! - points[0]!) / (errors.at(-1)! - errors[0]!);
  // Up is more.
  expect(scale).toBeLessThan(0);
  for (const [index, error] of errors.entries()) {
    expect(Math.abs(points[index]! - points[0]! - scale * (error - errors[0]!))).toBeLessThan(0.3);
  }
});

test("the band over time is that of the program, and nothing waits for it", async ({ page }) => {
  await page.goto("./");
  await page.getByRole("combobox", { name: "Before that, the device" }).click();
  await page.getByRole("option", { name: "Was switched off" }).click();
  const time = page.getByRole("region", { name: "Error over time" });
  const band = time.locator("[data-series-band=error]");
  const words = time.getByTestId("band");
  await expect(time).toHaveAttribute("aria-busy", "false");
  await expect(words).toContainText("follows");
  const before = await time.textContent();
  // While the old band is on its way, the new curve is there. Its band starts at once, and not after the old one.
  await field(page, "Room").fill("29");
  await expect(time).toHaveAttribute("aria-busy", "false");
  await expect.poll(() => time.textContent()).not.toBe(before);
  await expect(words).toContainText("follows");
  await expect(band).toHaveCount(0);
  await expect(words).toContainText("95 % of them", { timeout: 45_000 });

  const { warm_up: warmUp, uncertainty } = await program<WarmUpReport>(page, "warm-up");
  const along = <T>(bias: { position: T[] }) => bias.position[2]!;
  const plain = (metres: number) => (metres * 1e6).toFixed(1);
  const largest = along(uncertainty!.largest);
  await expect(words).toContainText(`is ${plain(largest.nominal)} µm here`);
  await expect(words).toContainText(
    `${plain(largest.interval[0])} to ${plain(largest.interval[1])} µm for 95 % of them`,
  );

  // The upper edge from left to right, then the lower one back.
  const edges = [...(await band.getAttribute("d"))!.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map(([, , y]) => Number(y));
  const intervals = uncertainty!.steps.map(({ bias }) => along(bias).interval);
  const ends = [...intervals.map(([, high]) => high), ...intervals.map(([low]) => low).reverse()];
  expect(edges).toHaveLength(ends.length);
  const [top, bottom] = [ends.indexOf(Math.max(...ends)), ends.indexOf(Math.min(...ends))];
  const scale = (edges[bottom]! - edges[top]!) / (ends[bottom]! - ends[top]!);
  expect(scale).toBeLessThan(0);
  for (const [index, end] of ends.entries()) {
    expect(Math.abs(edges[index]! - edges[top]! - scale * (end - ends[top]!))).toBeLessThan(0.3);
  }

  await time.getByText("Some of these times as numbers").click();
  const rows = page.getByRole("table", { name: "Error over time in numbers" }).getByRole("row");
  const shown = (bias: NonNullable<typeof uncertainty>["settled"]) => {
    const [low, high] = along(bias).interval;
    return [
      um(along(bias).nominal),
      `${um(low)} to ${um(high)}`,
      `${(along(bias).inputs[0]!.share * 100).toFixed(0)} %`,
    ];
  };
  await expect(rows).toHaveCount(11);
  for (const text of shown(uncertainty!.steps[0]!.bias)) await expect(rows.nth(1)).toContainText(text);
  for (const text of shown(uncertainty!.steps[24]!.bias)) await expect(rows.nth(5)).toContainText(text);
  await expect(rows.nth(5)).toContainText(um(warmUp.steps[24]!.to_come.bias[warmUp.worst_point]!.position[2]));
  for (const text of shown(uncertainty!.settled)) await expect(rows.last()).toContainText(text);
  const { violations } = await new AxeBuilder({ page }).include("section[aria-label='Error over time']").analyze();
  expect(violations).toEqual([]);
});

test("a contradiction stands at its field, and the old result is dimmed", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  await page.getByRole("button", { name: /aluminium_6061_t6: expansion/ }).click();
  const value = page.locator('[data-field="expansion"]').getByLabel("value");
  const before = await value.inputValue();
  await value.fill("0.00005");
  await expect(page.locator('[data-field="expansion"]').getByRole("alert")).toContainText("inside its range");
  await expect(page.getByRole("treeitem", { name: /aluminium_6061_t6/ })).toContainText("1 fault");
  await expect(page.getByRole("region", { name: "Error", exact: true })).toHaveAttribute("aria-busy", "true");
  await expect(page.getByTestId("interval")).toHaveText("");
  await value.fill(before);
  await compare(page);
});

test("files", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  const error = await page.getByTestId("error").textContent();

  await open(page, "broken.json", "{");
  await expect(page.getByText(/broken\.json was not opened: it is not JSON/)).toBeVisible();
  const device = JSON.parse(readFileSync(example("stereo-rig.json"), "utf8")) as Record<string, unknown>;
  await open(page, "more.json", JSON.stringify({ ...device, more: 1 }));
  await expect(page.getByText(/more\.json was not opened: .*more/)).toBeVisible();
  await expect(page.getByTestId("error")).toHaveText(error!);

  await open(page, "on.json", readFileSync(example("stereo-rig-switched-on.json"), "utf8"));
  await expect(page.getByRole("region", { name: "Error over time" })).toBeVisible();
  await expect(page.getByTestId("error")).toHaveText("0.0 µm");

  // Another device, to which the loads do not belong.
  const other = JSON.stringify(device).replaceAll('"board"', '"lamp"');
  await open(page, "other.json", other);
  await page.getByRole("button", { name: "Start with the loads of the calibration" }).click();
  await settled(page);
  await expect(field(page, "lamp")).toBeVisible();
  await compare(page);
});

test("nothing leaves the page, and it is accessible in both themes", async ({ page, baseURL }) => {
  const others: string[] = [];
  const faults: string[] = [];
  page.on("request", (request) => {
    if (![baseURL!, "blob:", "data:"].some((start) => request.url().startsWith(start))) others.push(request.url());
  });
  page.on("pageerror", (error) => faults.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") faults.push(message.text());
  });
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.goto("./");
    await settled(page);
    await page.getByRole("button", { name: /left, lens: focal length slope/ }).click();
    // The dividers between the panels have no content that a landmark should hold.
    const { violations } = await new AxeBuilder({ page }).exclude("[role=separator]").analyze();
    expect(violations.map(({ id, nodes }) => [id, nodes.map((node) => node.html)])).toEqual([]);
  }
  expect([others, faults]).toEqual([[], []]);
});

test("the bars can be seen", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  const chart = page.getByRole("table", { name: "Error by cause" }).locator("xpath=..");
  const widths = await chart.locator("[data-segment] > div").evaluateAll((bars) =>
    bars.map((bar) => {
      const { width, height } = bar.getBoundingClientRect();
      return getComputedStyle(bar).backgroundColor === "rgba(0, 0, 0, 0)" || height < 4 ? 0 : width;
    }),
  );
  expect(Math.max(...widths)).toBeGreaterThan(50);
});

test("a scenario that was never checked does not get onto the page", async ({ page }) => {
  await page.goto("./");
  const device = manifest();
  device.materials![0]!.expansion!.value = 1;
  await open(page, "bad.json", device);
  await expect(page.getByText("The description of the device contradicts itself")).toBeVisible();
  for (const loads of [null, { sources: 5 }, { ambient_temperature: "hot" }]) {
    await open(page, "loads.json", { loads });
    await expect(page.getByText(/loads\.json was not opened/).first()).toBeVisible();
  }
  // Parsing would silently take the last of the two.
  await open(page, "good.json", manifest());
  const text = JSON.stringify(JSON.parse(readFileSync(example("stereo-rig-warm-room.json"), "utf8")));
  await open(page, "again.json", text.replace('"loads":{', '"loads":{"ambient_temperature":290,'));
  await expect(page.getByText(/again\.json was not opened: .*ambient_temperature/)).toBeVisible();
  await expect(field(page, "Room")).toHaveValue("33");
});

test("another kind of a coupling keeps its name, and an optional value can be removed", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  const element = async (group: string, name: string) => {
    const row = page.getByRole("treeitem", { name, exact: true });
    // A click on the group opens it.
    if (!(await row.isVisible())) await page.getByRole("treeitem", { name: group, exact: true }).click();
    await row.click();
  };
  await element("Couplings", "board_screws");
  const form = page.getByRole("complementary", { name: "Device" });
  const kind = async (name: string) => {
    await form.getByRole("combobox").first().click();
    await page.getByRole("option", { name, exact: true }).click();
  };
  await kind("contact");
  await expect(page.getByRole("treeitem", { name: /board_screws/ })).toContainText("fault");
  await expect(form.getByText(/^assumed/).first()).toBeVisible();
  await kind("conductance");
  const quantity = page.locator('[data-field="conductance"]');
  await quantity.getByLabel("value").fill("1");
  await quantity.getByLabel("95 % from").fill("0.5");
  await quantity.getByLabel("to", { exact: true }).fill("2");
  await quantity
    .getByText(/^assumed/)
    .first()
    .click();
  await quantity.getByRole("textbox", { name: /source/ }).fill("a guess");
  await settled(page);

  await element("Materials", "silicon");
  await form.getByRole("switch", { name: /elastic modulus/i }).click();
  await expect(page.getByTestId("interval")).toHaveText("");
  await page
    .locator('[data-field="elastic_modulus"]')
    .getByText(/^assumed/)
    .first()
    .click();
  await page.getByRole("button", { name: /^Remove/ }).click();
  await compare(page);
});

test("how a joint holds can be said, and the page says that it does not use it", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  const before = await page.getByTestId("error").innerText();
  await page.getByRole("treeitem", { name: "Couplings", exact: true }).click();
  await page.getByRole("treeitem", { name: "mount_left", exact: true }).click();
  const form = page.getByRole("complementary", { name: "Device" });
  const ignored = page.getByText("Coupling mount_left: how this joint holds its parts is not taken into account.");
  await expect(ignored).toHaveCount(0);

  const holds = form.getByRole("switch", { name: /holds/i });
  await holds.click();
  await expect(ignored).toBeVisible();
  await compare(page);

  await form.getByText("layer", { exact: true }).click();
  await expect(page.getByRole("treeitem", { name: /mount_left/ })).toContainText("fault");
  for (const [name, value] of [
    ["normal", 2e13],
    ["tangential", 3e12],
  ] as const) {
    const quantity = page.locator(`[data-field="holds.${name}"]`);
    await quantity.getByLabel("value").fill(String(value));
    await quantity.getByLabel("95 % from").fill(String(value / 2));
    await quantity.getByLabel("to", { exact: true }).fill(String(value * 2));
    await expect(quantity.getByText(/^assumed/).first()).toBeVisible();
  }
  await compare(page);
  await page.getByRole("radio", { name: "z", exact: true }).check({ force: true });
  await expect(page.getByTestId("error")).toHaveText(before);

  await holds.click();
  await expect(ignored).toHaveCount(0);
  await compare(page);
});

test("a cavity is computed and edited", async ({ page }) => {
  await page.goto("./");
  const device = manifest();
  device.version = 3;
  const surface = (id: string) => {
    const found = device.thermal.couplings.find((coupling) => coupling.id === id);
    if (found?.kind !== "surface") throw new Error(id);
    return found;
  };
  device.thermal.nodes.push({ id: "gap", body: { kind: "cavity", volume: 5e-5 } });
  surface("board_air").to = "gap";
  surface("bar_left_back_air").to = "gap";
  await open(page, "cavity.json", device);
  await compare(page);
  const error = await page.getByTestId("error").textContent();

  const element = async (group: string, name: string) => {
    const row = page.getByRole("treeitem", { name, exact: true });
    if (!(await row.isVisible())) await page.getByRole("treeitem", { name: group, exact: true }).click();
    await row.click();
  };
  const form = page.getByRole("complementary", { name: "Device" });
  // One more surface faces the cavity.
  await element("Couplings", "bar_right_back_air");
  const to = form.getByRole("textbox", { name: "To", exact: true });
  await to.fill("gap");
  await expect(page.getByTestId("error")).not.toHaveText(error!);
  await compare(page);
  // An empty field is no cavity, so the surface faces the room again.
  await to.fill("");
  await expect(page.getByTestId("error")).toHaveText(error!);
  await to.fill("gap");
  await expect(page.getByTestId("error")).not.toHaveText(error!);
  await compare(page);
  // With the other back, it is one wall. This changes the error by less than the page shows, so look at what it saves.
  await form.getByRole("textbox", { name: "Wall", exact: true }).fill("back");
  await element("Couplings", "bar_left_back_air");
  await form.getByRole("textbox", { name: "Wall", exact: true }).fill("back");
  await compare(page);
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Save device" }).click();
  const saved = JSON.parse(readFileSync(await (await download).path(), "utf8")) as Manifest;
  const walls = saved.thermal.couplings.flatMap((coupling) =>
    coupling.kind === "surface" && coupling.wall ? [`${coupling.id} ${coupling.wall}`] : [],
  );
  expect(walls.sort()).toEqual(["bar_left_back_air back", "bar_right_back_air back"]);

  await element("Nodes", "gap");
  const volume = form.getByRole("spinbutton", { name: /volume/i });
  await volume.fill("-1");
  await expect(page.getByRole("treeitem", { name: /^gap/ })).toContainText("fault");
  await volume.fill("0.00006");
  await compare(page);
});

test("a fault in a list is said at the list, and a click leads to it", async ({ page }) => {
  await page.goto("./");
  const device = manifest();
  const at = device.mechanics!.links.findIndex(({ body }) => body.kind === "solid" && body.mean.length > 1);
  const { body } = device.mechanics!.links[at]!;
  if (body.kind === "solid") body.mean[1]!.node = "nowhere";
  device.cameras![0]!.sensor.image_size[0] = 0;
  await open(page, "bad.json", device);
  for (const path of [`mechanics.links[${at}].body.mean[1].node`, "cameras[0].sensor.image_size[0]"]) {
    await page.getByRole("button", { name: path }).click();
    const message = page.getByRole("complementary", { name: "Device" }).getByRole("alert").first();
    await expect(message).toContainText("entry");
    await expect(message).toBeInViewport();
  }
});

test("time counts from the change, and the warnings on the way are said", async ({ page }) => {
  await page.goto("./");
  const scenario = JSON.parse(readFileSync(example("stereo-rig-switched-on.json"), "utf8")) as Scenario;
  const loads = { ...scenario.history!.before[0]!.loads, ambient_temperature: 360 };
  scenario.history = { before: [0, 1800].map((time) => ({ time, loads })), times: [600, 1800, 3600, 9000] };
  await open(page, "history.json", scenario);
  const time = page.getByRole("region", { name: "Error over time" });
  await expect(time).toHaveAttribute("aria-busy", "false");
  await expect(page.getByLabel("Watched for")).toHaveValue("2");
  // The second of the four looks is at the change.
  const zero = Number(await time.locator("svg text", { hasText: /^0 s$/ }).getAttribute("x"));
  const lines = await time.locator("svg path[d^='M']").evaluateAll((paths) => paths.map((d) => d.getAttribute("d")!));
  const places = lines
    .map((d) => [...d.matchAll(/[ML]\s*(-?[\d.]+)[ ,]/g)].map(([, x]) => Number(x)))
    .find((found) => found.length === 4)!;
  expect(Math.abs(places[1]! - zero)).toBeLessThan(0.5);
  expect(places[3]! - zero).toBeGreaterThan(100);
  const { warm_up: warmUp } = await program<WarmUpReport>(page, "warm-up", "--samples", "0");
  const { budget } = await program<BudgetReport>(page, "budget");
  expect(warmUp.thermal_warnings.length).toBeGreaterThan(budget.thermal_warnings.length);
  await expect(time).toContainText(/Node bar_left_back has 86\.9 °C/);
});

test("refused typing is said, with the value that the result has", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  await field(page, "Room").fill("2000");
  const room = page.getByRole("group", { name: "Room", exact: true });
  await expect(room.getByRole("alert")).toContainText("The value stays at 33 °C");
  await expect(field(page, "Room")).toHaveAttribute("aria-invalid", "true");
  await field(page, "Room").fill("30");
  await expect(room.getByRole("alert")).toHaveCount(0);
  await compare(page);
});

test("a refused time is forgotten with its field", async ({ page }) => {
  await page.goto("./");
  const before = async (name: string) => {
    await page.getByRole("combobox", { name: "Before that, the device" }).click();
    await page.getByRole("option", { name }).click();
  };
  await before("Was switched off");
  await page.getByLabel("Watched for").fill("5000");
  await expect(page.getByText("A number from 0.1 to 1000 h is needed.")).toBeVisible();
  await before("Only the settled error");
  await before("Was as calibrated");
  await expect(page.getByLabel("Watched for")).toHaveValue("4");
  await expect(page.getByText("A number from 0.1 to 1000 h is needed.")).toHaveCount(0);

  // Looks that are all before the change.
  const scenario = JSON.parse(readFileSync(example("stereo-rig-switched-on.json"), "utf8")) as Scenario;
  const { loads } = scenario.history!.before[0]!;
  scenario.history = { before: [0, 7200].map((time) => ({ time, loads })), times: [600, 3600] };
  await open(page, "early.json", scenario);
  await expect(page.getByText("The file has no look after the change")).toBeVisible();
  await expect(page.getByLabel("Watched for")).toHaveValue("");
});

test("the result comes first in a narrow window", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto("./");
  await settled(page);
  await expect(page.getByTestId("error")).toBeInViewport();
  const { scroll, width } = await page.evaluate(() => ({
    scroll: window.document.documentElement.scrollWidth,
    width: window.innerWidth,
  }));
  expect(scroll).toBeLessThanOrEqual(width);
  await field(page, "Room").fill("29");
  await compare(page);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.map(({ id, nodes }) => [id, nodes.map((node) => node.html)])).toEqual([]);
});

test("the device in space has the movements and temperatures of the program", async ({ page }) => {
  await page.goto("./");
  await field(page, "board").fill("7.3");
  await settled(page);
  await page.getByRole("tab", { name: "In space" }).click();
  const moved = page.getByRole("table", { name: "How the frames have moved" });
  await expect(moved).toBeVisible();
  const { state } = (await program<BudgetReport>(page, "budget")).budget;
  const sized = (value: number) => {
    const text = Math.abs(value).toFixed(2);
    return text === "0.00" ? text : `${value < 0 ? "−" : "+"}${text}`;
  };
  const cells = (table: Locator, name: string) =>
    table
      .getByRole("row")
      .filter({ has: page.getByRole("rowheader", { name, exact: true }) })
      .getByRole("cell")
      .allTextContents();
  const motions = [
    ...state.frames.map(({ frame, motion }) => [frame, motion] as const),
    ...state.cameras.map(({ camera, drift }) => [`camera ${camera}`, drift.motion] as const),
  ];
  expect(motions.length).toBeGreaterThan(5);
  for (const [name, motion] of motions) {
    const [rx, ry, rz, tx, ty, tz] = motion.map((value) => value * 1e6) as [
      number,
      number,
      number,
      number,
      number,
      number,
    ];
    expect(await cells(moved, name)).toEqual([
      ...[tx, ty, tz].map(sized),
      Math.hypot(tx, ty, tz).toFixed(2),
      ...[rx, ry, rz].map(sized),
    ]);
  }
  for (const { node, reference_temperature, temperature } of state.nodes) {
    expect(await cells(page.getByRole("table", { name: "Temperatures" }), node)).toEqual([
      (reference_temperature - 273.15).toFixed(2),
      (temperature - 273.15).toFixed(2),
      sized(temperature - reference_temperature),
    ]);
  }
  const { violations } = await new AxeBuilder({ page }).exclude("[role=separator]").analyze();
  expect(violations.map(({ id, nodes }) => [id, nodes.map((node) => node.html)])).toEqual([]);
});

test("the points in space have the colours of the legend", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  await page.getByRole("tab", { name: "In space" }).click();
  const scene = page.locator("canvas").first();
  // All errors along z are negative here, and the largest one has the colour at the end of the legend.
  const blue = async () => {
    const picture = (await scene.screenshot()).toString("base64");
    return page.evaluate(async (data) => {
      const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
      const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d")!;
      context.drawImage(bitmap, 0, 0);
      const { data: pixels } = context.getImageData(0, 0, bitmap.width, bitmap.height);
      let count = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const [red, green, blue] = [pixels[i]!, pixels[i + 1]!, pixels[i + 2]!];
        if (blue > 130 && blue < 165 && red < 20 && green > 50 && green < 90) count += 1;
      }
      return count;
    }, picture);
  };
  // Without a graphics card, the first picture takes seconds.
  await expect.poll(blue, { timeout: 20_000 }).toBeGreaterThan(100);
});

test("without 3D in the browser, the numbers stay", async ({ page }) => {
  await page.addInitScript(() => {
    const ask = Reflect.get(HTMLCanvasElement.prototype, "getContext") as (...options: unknown[]) => unknown;
    Reflect.set(HTMLCanvasElement.prototype, "getContext", function (this: HTMLCanvasElement, ...options: unknown[]) {
      return String(options[0]).startsWith("webgl") ? null : Reflect.apply(ask, this, options);
    });
  });
  await page.goto("./");
  await settled(page);
  await page.getByRole("tab", { name: "In space" }).click();
  await expect(page.getByRole("table", { name: "How the frames have moved" })).toBeVisible();
  await expect(page.getByText("This part of the page cannot be drawn")).toBeVisible();
  await expect(page.getByTestId("error")).toBeVisible();
});

const calculate = (page: Page) => page.getByRole("button", { name: "Calculate the correction" });

/** The two tables of a study, for the axis z. */
async function compareStudy(page: Page, study: CompensationStudy) {
  const first = study.plan.known_loads ? 0 : 1;
  const errors = [study.scenario, ...study.events.map(({ error }) => error), study.all_events];
  for (const [label, fit] of [
    ["With a correction fitted to runs of the device itself", "own_runs"],
    ["With a correction from the description", "nominal_model"],
  ] as const) {
    const rows = page.getByRole("table", { name: label }).getByRole("row");
    await expect(rows).toHaveCount(errors.length + 1);
    for (const [index, error] of errors.entries()) {
      const spreads = [error.before, ...error[fit].slice(first)];
      expect(
        await rows
          .nth(index + 1)
          .getByRole("cell")
          .allTextContents(),
      ).toEqual(
        spreads.map(
          ({ median, one_in_ten }) => `${(median[2] * 1e6).toFixed(1)} (${(one_in_ten[2] * 1e6).toFixed(1)})`,
        ),
      );
    }
  }
  const sets = page.getByRole("list", { name: "Best places for each number of thermometers" }).getByRole("listitem");
  const expected = study.thermometers.slice(1).map((set, index) => {
    const again = study.repeated_choice[index + 1]!.join(", ");
    const places = set.join(", ");
    return again === places ? places : `${places} or, from another draw of the runs, ${again}`;
  });
  await expect(sets).toHaveText(expected);
}

test("the study of corrections is that of the program", async ({ page }) => {
  await page.goto("./");
  await field(page, "board").fill("7.3");
  await page.getByRole("tab", { name: "Correction" }).click();
  await page.getByLabel("Random devices", { exact: true }).fill("12");
  await page.getByLabel("Room in use, to").fill("30");
  await calculate(page).click();
  const found = page.getByTestId("study");
  await expect(found).toHaveAttribute("aria-busy", "false", { timeout: 30_000 });
  const use = ["--power-percent", "50,120", "--hours", "4", "--noise-kelvin", "0.1", "--devices", "12"];
  await compareStudy(page, await program(page, "compensate", "--room-celsius", "15,30", ...use));
  // The example has 33 °C in the room.
  await expect(found).toContainText("The room has 33 °C in this scenario, but from");
  const { violations } = await new AxeBuilder({ page }).exclude("[role=separator]").analyze();
  expect(violations.map(({ id, nodes }) => [id, nodes.map((node) => node.html)])).toEqual([]);

  // Other inputs: the old result says so, until it is calculated again.
  await page.getByText(/^Thermometers can sit at/).click();
  await page.getByRole("checkbox", { name: "bar_right_front" }).click();
  await page.getByRole("switch", { name: /^The device knows/ }).click();
  await expect(found).toContainText("These numbers belong to earlier inputs");
  await expect(found).toHaveAttribute("aria-busy", "true");
  await calculate(page).click();
  await expect(found).toHaveAttribute("aria-busy", "false", { timeout: 30_000 });
  const nodes = manifest().thermal.nodes.map(({ id }) => id);
  const places = ["--nodes", nodes.filter((id) => id !== "bar_right_front").join(",")];
  const known = ["--room-noise-kelvin", "0.3", "--power-noise-watts", "0.1"];
  await compareStudy(page, await program(page, "compensate", "--room-celsius", "15,30", ...use, ...places, ...known));
});

test("a study can be stopped, and says what is wrong with its inputs", async ({ page }) => {
  await page.goto("./");
  await settled(page);
  await page.getByRole("tab", { name: "Correction" }).click();
  await page.getByLabel("Random devices", { exact: true }).fill("10000");
  await calculate(page).click();
  await page.getByRole("button", { name: "Stop" }).click();
  await expect(calculate(page)).toBeVisible();
  await expect(page.getByTestId("study")).toHaveCount(0);
  await page.getByLabel("Random devices", { exact: true }).fill("2");
  await calculate(page).click();
  const message = page.getByText(/^devices: /);
  await expect(message).toBeVisible();
  // The stopped study is not in the way of the next one.
  await page.getByLabel("Random devices", { exact: true }).fill("10");
  await expect(message).toHaveCount(0);
  await calculate(page).click();
  await expect(page.getByTestId("study")).toHaveAttribute("aria-busy", "false", { timeout: 20_000 });
});
