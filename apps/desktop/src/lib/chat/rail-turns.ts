import type { ChatMessage } from "../types";

/** Content seeds decoration; occurrence from the end keeps repeated turns distinct when prepending. */
export function buildRailTurns(messages: ChatMessage[]) {
  const turns = messages.reduce<{ index: number; question: string; answer: string }[]>(
    (turns, message, index) => {
      if (message.role === "user") {
        turns.push({ index, question: message.content, answer: "" });
      } else {
        const turn = turns.at(-1);
        if (turn) turn.answer = turn.answer ? `${turn.answer}\n${message.content}` : message.content;
        else turns.push({ index, question: "", answer: message.content });
      }
      return turns;
    }, [],
  );
  const occurrences = new Map<string, number>();
  return turns.toReversed().map(turn => {
    const content = JSON.stringify([turn.question, turn.answer]);
    const occurrence = occurrences.get(content) ?? 0;
    occurrences.set(content, occurrence + 1);
    return { ...turn, key: JSON.stringify([content, occurrence]) };
  }).reverse();
}
