# The studio

One page in the browser. It answers, for a device and a scenario: how large is the error, what causes it, what should be measured first, and how
long does one have to wait. It runs the library itself (`thermo-vision-wasm`) and sends nothing anywhere.

```text
┌ thermo-vision   device name            [Open…] [Save device] [Save scenario] [theme] ┐
│ Loads            │ Error along z at the worst point: +472 µm, 95 %: 330 to 610 │ Device         │
│ room   33.0 °C   │ [x|y|z]                                                     │ ▸ materials    │
│ ──────●────      │  ambient        ▓▓▓▓▓▒▒▒░│                                  │ ▾ nodes        │
│ board   5.0 W    │  board               ▒▒▓▓│▓▓▓▓▓▓                            │     board      │
│ ───●───────      │  sum, full model …                                          │ ────────────── │
│ …                │ What to measure first:  input, share                        │ form of the    │
│ before, volume   │ Error over time · limits and warnings                       │ chosen element │
└──────────────────┴─────────────────────────────────────────────────────────────┴────────────────┘
```

## Decisions

- **The page calculates nothing.** It picks numbers out of the JSON of the library and changes the unit. A test compares the picked numbers with the program.
- **No button**, except for a correction: it takes seconds, so it is started and can be stopped. Any other change of a load or of the device starts the calculation. One worker per kind of result (budget, uncertainty, warm-up, its band), so the
  fast one does not wait for the slow one. A worker has one request at a time and keeps only the newest of those that wait. The band takes seconds, so a new question ends its worker instead of waiting for it.
- **An interval never stands beside a budget of other inputs.** Every result carries the documents from which it was made. While a new one is on its way, the
  old one stays, dimmed; the interval disappears.
- **The state of the page is the two documents**, device and scenario, as in the files. Saving gives files that the program reads, if the page shows no fault.
- **Faults stand where they are made.** A path such as `thermal.couplings[3].emissivity` marks the element in the tree and its field in the form. The last valid result
  stays dimmed. A fault of the whole document, such as a missing base, stands only in the message above the result.
- **Only a file that the library could read is opened.** It checks the text of the file. The document may contradict itself, then its faults are shown. One that is malformed, or that was not
  looked at because the other one is refused, is not opened.
- **A change in a form loses nothing.** Another kind of an element keeps the fields that both kinds have, and a new quantity has the source `assumed`.
- **Times count from the change**, not from the first entry of a history.
- **Below 64 rem** the panels stand under the result.
- **Movements in 3D are drawn larger by a stated factor**, which starts at the one that makes the largest of them visible. The poses and motions come from the library (`budget.state`);
  the page only applies the factor. The numbers stand in tables beside it, also where the browser has no 3D. The view is loaded when it is opened: three is larger than the rest of the page.
- **A trap in wasm** makes the instance useless: the page starts a new worker and says so.
- Types of documents and results are generated from `schemas/`, which come from the Rust types.

## Parts from elsewhere

`@vitavision/workbench` (frame, tree, file drop), `forms` (form of an element), `charts` (signed bars, lines, colour scale), `three-react` (scene, frusta, points), `ui`. Arrays of objects are a JSON box in
`forms`; the tree chooses the element, so each form has one object.

Nodes have no place in the description, only a part. So the thermometers are a list in order, not marks in the 3D view: a place there would be invented.

## Publication

`pages.yml` builds book and page, tests the page in the folder in which it is published (`scripts/site.sh`), and deploys both: the page is `studio/` on the site of the book. `PAGE=<url> bun run test:browser` runs the same
tests against any served page, also the public one.
