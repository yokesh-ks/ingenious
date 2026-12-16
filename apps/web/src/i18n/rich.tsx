import { Fragment, type ReactNode } from "react";
import { type MessageKey, type MessageVars, t } from ".";

/** Renders a part of a message: the text between `<name>` and `</name>`. */
export type RichPart = (chunk: string) => ReactNode;

/**
 * A message with marked parts, such as `Run <code>{command}</code> first`,
 * rendered with an element for each part, so a translation can move the
 * part within the sentence. Placeholders are filled first.
 */
export function tRich(
  key: MessageKey,
  parts: Record<string, RichPart>,
  vars?: MessageVars,
): ReactNode {
  const text = t(key, vars);
  const out: ReactNode[] = [];
  const tag = /<(\w+)>([\s\S]*?)<\/\1>/g;
  let last = 0;
  for (let match = tag.exec(text); match; match = tag.exec(text)) {
    if (match.index > last) out.push(text.slice(last, match.index));
    const render = parts[match[1]];
    out.push(<Fragment key={match.index}>{render ? render(match[2]) : match[2]}</Fragment>);
    last = match.index + match[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}
