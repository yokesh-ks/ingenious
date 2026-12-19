# Waypoints

A waypoint (PRD 2.0 §7) is a personal space in Chat: a place you come back
to for one part of your life or work, such as a training plan or a garden.

## What a waypoint holds

- **Instruction:** how chats started from it should answer.
- **Context:** notes about you or the subject. A chat reads it after the
  instruction, under the heading "Context:".
- **Model and reference files:** the same as a chat project's.

A chat started from a waypoint keeps the instruction and context it started
with. Editing the waypoint changes only chats started afterwards.

## Scheduled tasks

A scheduled task whose chat project is a waypoint belongs to it. Each run
delivers into a chat started from the waypoint, so the run reads its
instruction and context. Choose the waypoint in the task's **Chat project or
waypoint** field.

A waypoint can't be deleted while it owns tasks that haven't ended. End or
delete them first. Deleting the waypoint keeps its chats; they move to
Recent chats.

## API

A waypoint is a chat folder of kind `waypoint`, made with the chat folder
routes:

| Request | What it does |
| :--- | :--- |
| `POST /api/chat-folders` with `"kind": "waypoint"` and `context` | Creates a waypoint |
| `PATCH /api/chat-folders/{id}` with `context` | Changes its context (refused for a project) |
| `DELETE /api/chat-folders/{id}` | Deletes it; `409` with code `waypoint_owns_tasks` and param `count` while it owns tasks that haven't ended |
| `POST /api/chats` with `folder_id` | Starts a chat from it |
| `POST /api/schedules` with `folder_id` | Makes a task it owns |
