# Uncertainty and error budget

**Question.** Which cause deserves attention, and how far can the result be trusted?

## Three kinds of contribution

| Kind | Example | What helps |
|---|---|---|
| **Repeatable drift**, with a sign | the bar bends by 1 K difference | redesign, compensation |
| **Uncertainty of that drift** | the joint conducts 0.2 or 1.5 W/K | better data, a measurement |
| **Drift that does not repeat** | the sensor board slips under its screws | another mount; no calculation |

They must not be merged into one number. A total of 100 µm that is all repeatable calls for a compensation. The same total from slipping joints cannot be compensated
at all. In the study of [Adamczyk & Nimura (2024)](references.md#adamczyk-2024), the horizontal drift of the unmodified camera was 2.72 pixels at most, and the spread at one and the same
temperature was 1.95 pixels.

The library computes the first kind [for a scenario](scenario.md) and passes on the third. The second is not in it yet.

The third kind is an input that the user provides, ideally from a test: return to the same temperature several times and measure the spread. If it is missing, the
report says so and does not assume zero.

## Adding contributions

Drifts with a common cause add **with their signs**. If the room gets warmer, the baseline grows and the principal distance grows at the same time. These effects
are not independent, and taking the root of the sum of squares would be wrong. They can also cancel, which a list of magnitudes hides. Only *independent* uncertainties are combined by the root of the
sum of squares, the rule of the [GUM](references.md#jcgm-100).

For design budgets, [Hale (1999)](references.md#hale-1999) calls the plain sum too conservative and the root of squares "somewhat optimistic", and proposes a value in between. We plan to show both.

## Propagating uncertain inputs

| Method | For | Against |
|---|---|---|
| Linear propagation | instant; one share per input | wrong for large ranges |
| **Monte Carlo** ([JCGM 101](references.md#jcgm-101)) | any distribution, any model | many evaluations |
| Changing one input at a time | easy to explain | misses interactions; valid only for linear models |

[Saltelli et al. (2019)](references.md#saltelli-2019) criticise the last method, which is common in practice. With ten inputs, the points it visits lie in a sphere with a quarter of a percent of the volume
of the cube of all combinations.

**An example** (*computed here*). A camera releases 2.5 W. It loses 0.10 W/K to the air, and through a joint of 0.5 W/K into a bracket that passes on 0.15 W/K. It gets
11.6 K warmer. Let the power and the bracket be uncertain by 10 % and the air path by 25 % (standard uncertainties, lognormal). For the joint, take a range (95 %) of a factor of 3, and
then of a factor of 10:

| Method | Joint within a factor of 3 | Joint within a factor of 10 |
|---|---|---|
| Linear propagation | 7.7 to 15.5 K | 6.7 to 16.5 K |
| Monte Carlo | 8.3 to 16.5 K | 8.1 to 20.1 K |

With a badly known joint, the linear method misses the hot end, the one that matters. A joint can get arbitrarily bad, but not better than perfect.

**Our choice.** Linear shares for the ranking, since they are instant and easy to read. Monte Carlo for the interval, with a fixed seed so that results can be repeated. The
two are compared, and a clear difference is reported.

## Reading a budget

The ranking has two lists: the largest *contributions* and the largest *uncertainties*. The first says what to change in the design. The second says what to measure. A
value that contributes much but is well known needs no measurement, and an unknown value that contributes nothing needs no attention.

## Limits

- The intervals describe the uncertainty of the **inputs**. An effect that the model does not contain is not in them.
- Ranges are often judgement. The result is then a judgement too, only a consistent one.
