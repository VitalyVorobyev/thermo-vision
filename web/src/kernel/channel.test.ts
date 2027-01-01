import { expect, test } from "vitest";

import { Channel, type Port } from "./channel";
import type { Answer, Question } from "./protocol";

const question = (scenario: string): Question => ({ kind: "budget", device: "{}", scenario });
const result: Answer = { kind: "result", text: "1" };

function setUp() {
  const ports: (Port & { asked: Question[]; ended: boolean })[] = [];
  const heard: [Question, Answer][] = [];
  const channel = new Channel(
    () => {
      const port: (typeof ports)[number] = {
        asked: [],
        ended: false,
        onmessage: null,
        onerror: null,
        postMessage: (asked) => port.asked.push(asked),
        terminate: () => {
          port.ended = true;
        },
      };
      ports.push(port);
      return port;
    },
    (asked, answer) => heard.push([asked, answer]),
  );
  const reply = (port: number, answer: Answer) => ports[port]!.onmessage!({ data: answer } as MessageEvent<Answer>);
  return { channel, ports, heard, reply };
}

test("one question at a time, and only the newest of those that wait", () => {
  const { channel, ports, heard, reply } = setUp();
  const [a, b, c] = [question("a"), question("b"), question("c")];
  for (const asked of [a, b, c]) channel.ask(asked);
  expect(ports[0]!.asked).toEqual([a]);
  reply(0, result);
  expect(ports[0]!.asked).toEqual([a, c]);
  reply(0, result);
  expect(heard.map(([asked]) => asked)).toEqual([a, c]);
  expect(ports).toHaveLength(1);
});

test("a broken worker is replaced, and what waited is asked again", () => {
  const { channel, ports, heard, reply } = setUp();
  const [a, b] = [question("a"), question("b")];
  channel.ask(a);
  channel.ask(b);
  reply(0, { kind: "broken", reason: "unreachable" });
  expect(ports[0]!.ended).toBe(true);
  expect(ports[1]!.asked).toEqual([b]);
  ports[1]!.onerror!({ message: "" } as ErrorEvent);
  expect(heard[1]![1].kind).toBe("broken");
});

test("nothing is heard after a stop", () => {
  const { channel, ports, heard, reply } = setUp();
  channel.ask(question("a"));
  channel.ask(question("b"));
  channel.stop();
  reply(0, result);
  expect([ports.length, ports[0]!.ended, ports[0]!.asked.length, heard.length]).toEqual([1, true, 1, 0]);
  channel.ask(question("c"));
  expect(ports).toHaveLength(2);
});
