import { type MessageKey, t } from "@/i18n";
import type { CreateScratchpadRequest } from "@/protocol";

export type Template = { id: string; name: MessageKey; body?: MessageKey };

/** The templates a scratchpad starts from, blank first. */
export const TEMPLATES: Template[] = [
  { id: "blank", name: "scratchpad.templates.blank" },
  { id: "meeting", name: "scratchpad.templates.meeting", body: "scratchpad.templates.meetingBody" },
  {
    id: "research",
    name: "scratchpad.templates.research",
    body: "scratchpad.templates.researchBody",
  },
  {
    id: "decision",
    name: "scratchpad.templates.decision",
    body: "scratchpad.templates.decisionBody",
  },
  { id: "daily", name: "scratchpad.templates.daily", body: "scratchpad.templates.dailyBody" },
];

/** What creating from a template sends: its name as the title and its text, in the reader's language. */
export function createRequest(template: Template): CreateScratchpadRequest {
  return template.body
    ? { title: t(template.name), body: t(template.body), template: template.id }
    : { template: template.id };
}
