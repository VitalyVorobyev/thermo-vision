import { Channel, startWorker } from "./channel";
import type { Answer } from "./protocol";

/** Asks the library once, in a worker of its own. It gets the text of the files: a field that is there twice is gone once the text is parsed. */
export function check(device: string, scenario?: string): Promise<Answer> {
  return new Promise((resolve) => {
    const channel = new Channel(startWorker, (_, answer) => {
      channel.stop();
      resolve(answer);
    });
    channel.ask({
      kind: "check",
      device,
      ...(scenario === undefined ? {} : { scenario }),
    });
  });
}
