// Numbers as the program prints them, so that both can be compared.

/** A number with a sign. What rounds to zero has none. */
export function signed(value: number, digits: number): string {
  const text = Math.abs(value).toFixed(digits);
  if (!/[1-9]/.test(text)) return text;
  return (value < 0 ? "−" : "+") + text;
}

/** Metres as micrometres. */
export const micrometres = (metres: number): string => signed(metres * 1e6, 1);

/** A time in the largest unit that needs no decimals. */
export function time(seconds: number): string {
  for (const [unit, name] of [
    [3600, "h"],
    [60, "min"],
  ] as const) {
    if (seconds !== 0 && seconds % unit === 0) return `${seconds / unit} ${name}`;
  }
  return `${seconds} s`;
}

export const ZERO_CELSIUS = 273.15;

/** Without the digits that the conversion of a unit leaves over. */
export const rounded = (value: number): number => Number(value.toPrecision(12));
