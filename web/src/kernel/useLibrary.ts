import { useEffect, useRef, useState } from "react";

import { Channel, startWorker } from "./channel";
import type { Answer, Question } from "./protocol";

export interface Shown<T> {
  /** The newest result, which may belong to an older question. */
  value: T | null;
  /** The question to which `value` is the answer. */
  question: Question | null;
  /** Whether `value` answers the present question. */
  current: boolean;
  /** Why the present question has no result. */
  problem: Exclude<Answer, { kind: "result" }> | null;
}

/**
 * The answer of the library to a question, calculated in a worker. Keep the object of a question as long as it does not change. Without a question,
 * what is being calculated is given up.
 */
export function useLibrary<T>(question: Question | null): Shown<T> {
  const [result, setResult] = useState<{ question: Question; value: T } | null>(null);
  const [last, setLast] = useState<{ question: Question; answer: Answer } | null>(null);
  const channel = useRef<Channel | null>(null);

  useEffect(() => {
    const opened = new Channel(startWorker, (asked, answer) => {
      if (answer.kind === "result") setResult({ question: asked, value: JSON.parse(answer.text) as T });
      setLast({ question: asked, answer });
    });
    channel.current = opened;
    return () => opened.stop();
  }, []);

  useEffect(() => {
    if (question) channel.current?.ask(question);
    else channel.current?.stop();
  }, [question]);

  const answer = question && last?.question === question ? last.answer : null;
  return {
    value: result?.value ?? null,
    question: result?.question ?? null,
    current: question !== null && result?.question === question,
    problem: answer && answer.kind !== "result" ? answer : null,
  };
}
