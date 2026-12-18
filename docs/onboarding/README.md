# Onboarding and playbooks

How Ingenious gets a new user productive (PRD 2.0, epic #419). Each part is
documented here as it lands.

## First-run checklist (#608)

The home page (`/`) shows a **Getting started** checklist with four items:
add a model provider, open a project, start a chat and start a session in
a project. Each item ticks by itself as it happens; the page reads
`GET /api/onboarding/checklist` every 10 seconds while the checklist shows.
An item that isn't done links to where it is done.

The host works the items out from what exists: a provider counts once the
model catalogue has a default model, and chats and sessions count even if
archived. The checklist goes away once every item is done, or when the user
presses **Hide checklist**, which this device remembers
(`ingenious.checklist-dismissed`). It sits above the first-run guide, which
can be put away on its own.
