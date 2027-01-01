// The library in a worker of its own, so that the page never waits for it.

import init, { budget, check, compensate, warmUp } from "../../pkg/thermo_vision_wasm.js";
import type { Answer, Question } from "./protocol";
import type { Refusal } from "./types/refusal";

const loaded = init();

function ask(question: Question): string {
  switch (question.kind) {
    case "check":
      check(question.device, question.scenario);
      return "null";
    case "budget":
      return budget(question.device, question.scenario, question.sampling);
    case "warmUp":
      return warmUp(question.device, question.scenario, question.sampling);
    case "compensate":
      return compensate(question.device, question.scenario, question.plan);
  }
}

async function answer(question: Question): Promise<Answer> {
  try {
    await loaded;
  } catch (error) {
    return { kind: "broken", reason: String(error) };
  }
  try {
    return { kind: "result", text: ask(question) };
  } catch (error) {
    // The library itself throws an error with these properties. Anything else has left it in an unknown state.
    if (error instanceof Error && "argument" in error && "malformed" in error && "violations" in error) {
      const { message, argument, malformed, violations } = error as Error & Refusal;
      return { kind: "refused", refusal: { message, argument, malformed, violations } };
    }
    return { kind: "broken", reason: String(error) };
  }
}

self.onmessage = async ({ data }: MessageEvent<Question>) => {
  self.postMessage(await answer(data));
};
