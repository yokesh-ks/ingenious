# Local model queue

Most machines keep one local model in memory at a time. When two sessions
ask two different Ollama models at once, running them side by side makes
Ollama unload one model and load the other over and over, and both replies
get slow. Ingenious puts requests to local models in one line instead
(issue #478).

## How the line works

- Requests for the model that is already running go ahead together.
- A request for another model waits until the running requests finish.
- Models take turns in the order their first request arrived. When a model's
  turn comes, every request already waiting for it starts together, and a
  model that keeps getting new requests can't hold the line forever.
- A session that is stopped while it waits leaves the line.
- Remote providers (Anthropic, OpenAI and the rest) never wait in it.

## What you see

While a turn waits, the line under it reads "Waiting for the local model,
number 2 in line" in place of "Deep diving". It switches back as soon as the
model starts. Time to first token in the usage statistics counts from when
the model started, not from when the request joined the line.

## Limits

- The line covers Ollama, the one local provider Ingenious knows today. A
  custom OpenAI-compatible provider that happens to run on your machine is
  treated as remote.
- The line lives in the running host. Two hosts on one machine don't share
  it.
