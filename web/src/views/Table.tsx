import { cn } from "@vitavision/ui";

const HEAD = "px-2 py-1 text-right font-normal whitespace-nowrap text-fg-muted first:pl-0 first:text-left";
const CELL = "px-2 py-1 text-right font-mono tabular-nums first:pl-0 first:text-left";

/** Numbers in rows with a name. */
export function Table({ label, head, rows }: { label: string; head: string[]; rows: string[][] }) {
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
              <th scope="row" className={cn(CELL, "font-normal whitespace-nowrap")}>
                {name}
              </th>
              {cells.map((cell, index) => (
                <td key={head[index + 1]} className={cn(CELL, "whitespace-nowrap")}>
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
