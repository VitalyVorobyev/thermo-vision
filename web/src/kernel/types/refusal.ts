/** Generated from schemas/refusal.json by `bun run types`. Do not edit. */

/**
 * An argument.
 */
export type Argument = ("device" | "scenario" | "sampling" | "plan" | "datum" | "times")

/**
 * Why a call has no result.
 */
export interface Refusal {
/**
 * The argument that is wrong. `None` if all are valid, but there is no result.
 */
argument: (Argument | null)
/**
 * The argument does not have the form that its schema describes: a field is missing, unknown or of another type, or the text is not JSON. Otherwise
 * it breaks other rules, at the places in `violations`.
 */
malformed: boolean
/**
 * The whole reason as a text.
 */
message: string
/**
 * The broken rules, each with its place in the document.
 */
violations: Violation[]
}
/**
 * A broken rule.
 */
export interface Violation {
/**
 * Id of the element at this place, if it has one.
 */
id: (string | null)
/**
 * The rule.
 */
message: string
/**
 * Place in the document, for example `thermal.couplings[3].emissivity`.
 */
path: string
}
