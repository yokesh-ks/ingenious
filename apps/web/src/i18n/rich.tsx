import { Fragment, type ReactNode } from "react";
import { type MessageKey, type MessageVars, t } from ".";

/**
 * A message with marked parts, such as `Run <code>{command}</code> first`,
 * rendered with an element for each part, so a translation can move it.
 */
export function tRich(
  key: MessageKey,
  parts: Record<string, (chunk: string) => ReactNode>,
  vars?: MessageVars,
): ReactNode {
  const text = t(key, vars);
  const out: ReactNode[] = [];
  const tag = /<(\w+)>([\s\S]*?)<\/\1>/g;
  let last = 0;
  for (let match = tag.exec(text); match; match = tag.exec(text)) {
    if (match.index > last) out.push(text.slice(last, match.index));
    const render = parts[match[1] ?? ""];
    const chunk = match[2] ?? "";
    out.push(<Fragment key={match.index}>{render ? render(chunk) : chunk}</Fragment>);
    last = match.index + match[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}
