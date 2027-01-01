import type { Answer, Question } from "./protocol";

// The part of a `Worker` that is used here.
export interface Port {
  postMessage(question: Question): void;
  terminate(): void;
  onmessage: ((event: MessageEvent<Answer>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
}

type Listener = (question: Question, answer: Answer) => void;

// A worker that answers one question at a time. Of the questions that arrive meanwhile, only the newest is kept: the others are about inputs that
// nobody looks at any more.
export class Channel {
  #start: () => Port;
  #listener: Listener;
  #port: Port | null = null;
  #current: Question | null = null;
  #waiting: Question | null = null;

  constructor(start: () => Port, listener: Listener) {
    this.#start = start;
    this.#listener = listener;
  }

  ask(question: Question): void {
    if (this.#current) this.#waiting = question;
    else this.#send(question);
  }

  // Gives up what is being calculated and what waits. The next question starts a new worker.
  stop(): void {
    this.#port?.terminate();
    this.#port = null;
    this.#current = null;
    this.#waiting = null;
  }

  #send(question: Question): void {
    const port = this.#port ?? this.#open();
    this.#current = question;
    port.postMessage(question);
  }

  #open(): Port {
    const port = this.#start();
    port.onmessage = ({ data }) => this.#finish(data);
    port.onerror = (event) => this.#finish({ kind: "broken", reason: event.message || "the worker did not start" });
    this.#port = port;
    return port;
  }

  #finish(answer: Answer): void {
    const question = this.#current;
    if (!question) return;
    this.#current = null;
    if (answer.kind === "broken") {
      this.#port?.terminate();
      this.#port = null;
    }
    const next = this.#waiting;
    this.#waiting = null;
    if (next) this.#send(next);
    this.#listener(question, answer);
  }
}

export const startWorker = (): Port => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
