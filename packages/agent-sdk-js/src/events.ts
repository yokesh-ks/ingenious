// Generated from docs/protocol/agent-events.schema.json by
// scripts/generate.mjs. Do not edit; run `npm run generate`.

/** The protocol version these types follow. */
export const PROTOCOL_VERSION = "1.0";

export type NullableString = string | null;

export type ApprovalKind = "edit" | "command" | "skill" | "browser_tab" | "web_fetch";

export type ApprovalDecision = "approve" | "deny" | "always_allow";

export type RunEndReason = {
  kind: "completed";
} | {
  kind: "interrupted";
} | {
  kind: "error";
  code: string;
  message: string;
};

/** What every event carries. Clients check the major version of `v`. */
export interface Envelope {
  /** Protocol version, `major.minor` */
  v: string;
  session_id: string;
  /** The session's event number; also the SSE id */
  seq: number;
  /** Milliseconds since the Unix epoch */
  ts: number;
}

export type RunStartedEvent = {
  type: "run_started";
  turn: number;
  message?: NullableString;
};

export type TextDeltaEvent = {
  type: "text_delta";
  text: string;
};

export type ReasoningDeltaEvent = {
  type: "reasoning_delta";
  turn: number;
  step: number;
  text: string;
};

export type MessageCompletedEvent = {
  type: "message_completed";
  turn: number;
  step: number;
  text: string;
};

export type ToolCallEvent = {
  type: "tool_call";
  call_id: string;
  name: string;
  args: unknown;
};

export type ToolResultEvent = {
  type: "tool_result";
  call_id: string;
  output: string;
  is_error: boolean;
};

export type ApprovalRequestedEvent = {
  type: "approval_requested";
  call_id: string;
  kind: ApprovalKind;
  command?: NullableString;
  path?: NullableString;
  diff?: NullableString;
};

export type ApprovalResolvedEvent = {
  type: "approval_resolved";
  call_id: string;
  decision: ApprovalDecision;
};

export type RunFinishedEvent = {
  type: "run_finished";
  turn: number;
  reason: RunEndReason;
};

export type ErrorEvent = {
  type: "error";
  message: string;
};

/** One event of an agent run, without its envelope. */
export type AgentEvent =
  | RunStartedEvent
  | TextDeltaEvent
  | ReasoningDeltaEvent
  | MessageCompletedEvent
  | ToolCallEvent
  | ToolResultEvent
  | ApprovalRequestedEvent
  | ApprovalResolvedEvent
  | RunFinishedEvent
  | ErrorEvent;

/** One event of an agent run, as the stream sends it. */
export type AgentEventEnvelope = Envelope & AgentEvent;

/** Every event type this version knows. */
export const EVENT_TYPES = ["run_started","text_delta","reasoning_delta","message_completed","tool_call","tool_result","approval_requested","approval_resolved","run_finished","error"] as const;

export type AgentEventType = (typeof EVENT_TYPES)[number];

/** The schema the parser checks events against. */
export const SCHEMA = {
  "required": [
    "v",
    "session_id",
    "seq",
    "ts",
    "type"
  ],
  "properties": {
    "v": {
      "const": "1.0",
      "description": "Protocol version"
    },
    "session_id": {
      "type": "string"
    },
    "seq": {
      "type": "integer",
      "minimum": 1,
      "description": "The session's event number; also the SSE id"
    },
    "ts": {
      "type": "integer",
      "minimum": 0,
      "description": "Milliseconds since the Unix epoch"
    },
    "type": {
      "type": "string"
    }
  },
  "$defs": {
    "nullableString": {
      "type": [
        "string",
        "null"
      ]
    },
    "approvalKind": {
      "enum": [
        "edit",
        "command",
        "skill",
        "browser_tab",
        "web_fetch"
      ]
    },
    "approvalDecision": {
      "enum": [
        "approve",
        "deny",
        "always_allow"
      ]
    },
    "runEndReason": {
      "oneOf": [
        {
          "type": "object",
          "required": [
            "kind"
          ],
          "properties": {
            "kind": {
              "const": "completed"
            }
          }
        },
        {
          "type": "object",
          "required": [
            "kind"
          ],
          "properties": {
            "kind": {
              "const": "interrupted"
            }
          }
        },
        {
          "type": "object",
          "required": [
            "kind",
            "code",
            "message"
          ],
          "properties": {
            "kind": {
              "const": "error"
            },
            "code": {
              "type": "string"
            },
            "message": {
              "type": "string"
            }
          }
        }
      ]
    }
  },
  "oneOf": [
    {
      "title": "run_started",
      "required": [
        "turn"
      ],
      "properties": {
        "type": {
          "const": "run_started"
        },
        "turn": {
          "type": "integer",
          "minimum": 0
        },
        "message": {
          "$ref": "#/$defs/nullableString"
        }
      }
    },
    {
      "title": "text_delta",
      "required": [
        "text"
      ],
      "properties": {
        "type": {
          "const": "text_delta"
        },
        "text": {
          "type": "string"
        }
      }
    },
    {
      "title": "reasoning_delta",
      "required": [
        "turn",
        "step",
        "text"
      ],
      "properties": {
        "type": {
          "const": "reasoning_delta"
        },
        "turn": {
          "type": "integer",
          "minimum": 0
        },
        "step": {
          "type": "integer",
          "minimum": 0
        },
        "text": {
          "type": "string"
        }
      }
    },
    {
      "title": "message_completed",
      "required": [
        "turn",
        "step",
        "text"
      ],
      "properties": {
        "type": {
          "const": "message_completed"
        },
        "turn": {
          "type": "integer",
          "minimum": 0
        },
        "step": {
          "type": "integer",
          "minimum": 0
        },
        "text": {
          "type": "string"
        }
      }
    },
    {
      "title": "tool_call",
      "required": [
        "call_id",
        "name",
        "args"
      ],
      "properties": {
        "type": {
          "const": "tool_call"
        },
        "call_id": {
          "type": "string"
        },
        "name": {
          "type": "string"
        },
        "args": {}
      }
    },
    {
      "title": "tool_result",
      "required": [
        "call_id",
        "output",
        "is_error"
      ],
      "properties": {
        "type": {
          "const": "tool_result"
        },
        "call_id": {
          "type": "string"
        },
        "output": {
          "type": "string"
        },
        "is_error": {
          "type": "boolean"
        }
      }
    },
    {
      "title": "approval_requested",
      "required": [
        "call_id",
        "kind"
      ],
      "properties": {
        "type": {
          "const": "approval_requested"
        },
        "call_id": {
          "type": "string"
        },
        "kind": {
          "$ref": "#/$defs/approvalKind"
        },
        "command": {
          "$ref": "#/$defs/nullableString"
        },
        "path": {
          "$ref": "#/$defs/nullableString"
        },
        "diff": {
          "$ref": "#/$defs/nullableString"
        }
      }
    },
    {
      "title": "approval_resolved",
      "required": [
        "call_id",
        "decision"
      ],
      "properties": {
        "type": {
          "const": "approval_resolved"
        },
        "call_id": {
          "type": "string"
        },
        "decision": {
          "$ref": "#/$defs/approvalDecision"
        }
      }
    },
    {
      "title": "run_finished",
      "required": [
        "turn",
        "reason"
      ],
      "properties": {
        "type": {
          "const": "run_finished"
        },
        "turn": {
          "type": "integer",
          "minimum": 0
        },
        "reason": {
          "$ref": "#/$defs/runEndReason"
        }
      }
    },
    {
      "title": "error",
      "required": [
        "message"
      ],
      "properties": {
        "type": {
          "const": "error"
        },
        "message": {
          "type": "string"
        }
      }
    }
  ]
} as const;
