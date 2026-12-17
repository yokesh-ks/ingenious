// Follows a session and approves every edit the agent asks to make. The
// README's examples come from this file, which the build compiles.
//
//   INGENIOUS_TOKEN=… node dist/examples/follow.js http://127.0.0.1:3001 SESSION_ID

import { answerApproval, connect } from "../src/index.js";

const [host = "http://127.0.0.1:3001", session = ""] = process.argv.slice(2);
// A paired device's token that may chat.
const token = process.env.INGENIOUS_TOKEN;

const connection = connect({
  host,
  session,
  token,
  onEvent(event) {
    switch (event.type) {
      case "text_delta":
        process.stdout.write(event.text);
        break;
      case "approval_requested":
        if (event.kind === "edit") {
          void answerApproval({ host, session, token, callId: event.call_id, decision: "approve" });
        }
        break;
      case "run_finished":
        console.log(`\nrun ${event.turn} ended: ${event.reason.kind}`);
        break;
    }
  },
  onState(state) {
    if (state.state === "stopped") console.error(`stopped: ${state.reason}`);
  },
});

await connection.done;
