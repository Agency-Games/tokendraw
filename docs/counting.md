# How tokendraw counts

## The ledger

The ledger is an SQLite database, `tokendraw/ledger.sqlite` in
`$XDG_STATE_HOME` (default `~/.local/state`) on Linux,
`~/Library/Application Support` on macOS and `%LOCALAPPDATA%` on Windows.
It holds numbers, identifiers and the paths of working directories and log
files, never the content of a conversation. Calls stay in it after the
client deletes its logs, so running tokendraw regularly keeps a history
the logs alone would lose. Deleting the file deletes that history and
your labels; the next run reads the logs that remain.

## What the logs do not show

Some calls never reach the logs tokendraw reads, or reach them without
their final usage, so tokendraw counts fewer tokens than these clients
used:

- Claude Code writes each part of a response on its own line, and only
  the last line, which records why the response stopped, carries the final
  usage. For some subagent calls that line is never written. `tokens`
  counts their output as an earlier line records it, often a few tokens,
  and prints how many calls lack the line and an estimate of the output
  they miss. `report` adds that estimate to energy and emissions (see
  [Estimated tokens](#estimated-tokens)).
- Claude Code records the usage of some calls only in a session's running
  totals and never as a message, among them its calls to a small model
  beside the conversation. Tokendraw does not read those totals yet.
- Codex rollouts written before Codex logged each response's usage
  (before September 2026) are counted from the increases of the session's
  totals, which leave out the calls that compact the conversation.
  Tokendraw counts each compaction such a rollout records as a call
  without tokens, and `tokens` and `report` print how many there are and
  an estimate of their tokens, which `report` adds to energy and
  emissions.

## Estimated tokens

A call without its final usage line gets an estimated output: the output
its first line records plus the mean growth from first line to final line
of the complete calls of the same client, role and model that stopped to
use a tool, across the whole ledger. A call keeps its logged output when
that is higher, and gets no estimate when fewer than 30 comparable calls
exist. `report`'s usage table counts the logged output; its energy and
emissions use the estimate, a note says how many calls and tokens it
adds, and those estimates carry the activity label `E` instead of `P` in
the JSON.

A Codex compaction without a usage record gets an estimated input and
output from the compactions Codex did record, across the whole ledger:

- input: the input of the session's call before it, split into uncached
  input and cache read as the recorded compactions of the same model split
  theirs, or all recorded compactions when that model has fewer than 30;
  none when the compaction has no earlier call
- output: the mean output of the recorded compactions of the same model;
  none when the model has fewer than 30

`report` uses these estimates the same way, with their own note.

## The fixed context

The `fixed-context` finding counts the context each call carries from the
start of its thread. A thread is a session, or one Claude Code subagent,
whose transcript carries its parent's session ID and its own agent ID. A
call's fixed context is the input (uncached input, cache writes and cache
reads) of the first call of its thread in the ledger, up to the call's
own input. That first input holds the system prompt, the tool
definitions, the instruction files and the first prompt, for a subagent
its brief, which the logs do not separate, so the finding's share is an
upper estimate of what removing tools and shortening instruction files
can change.

Its energy is the energy of the calls less that of the same calls with
that many fewer tokens, taken from the cache-read tokens first. Findings
can count the same energy, such as the fixed context of a long-context
call, so their shares do not add up.

Tokendraw 0.2.0 and earlier did not record agent IDs. The first run of a
later version reads Claude Code's logs again to add them; the subagents
of logs deleted since count as one thread per session.

## The model choice

The `model-choice` finding counts the subagent and headless calls of the
clients whose data names a model to compare them with: for Claude Code
`claude-haiku-5-5`, for Codex `gpt-6-luna`, the lowest-priced model each
client's docs list. `tokendraw data` names the roles and the models. A
call counts when its model is pricier: it has a list price in the data,
and at list prices its reference call costs more than the compared
model's, with the reference call of the compared model's calibration
(`data/README.md`, "Prices"). A model without a price is left out.

Its energy is the difference of the per-token terms (`b_in` per new
input token, `b_out` per output token) from the compared model's, with
the same tokens and the call's own attention, reload and idle terms, at
the tokens the report sums by client, provider, model, role and whether
the cache reads pass the long-context threshold. For a closed model the
per-token terms are the energy of its weights, taken from its list price,
and its attention terms are the same as every other closed model's, since
no provider publishes them. So the finding leaves attention out. It is
what the data's per-token terms give if every counted call had run on the
compared model with the same tokens; another model may need more turns or
tokens.

With the shipped data every price uses one calibration, so a pricier
model has larger per-token terms, and its calls have a positive
difference wherever they hold new input or output; calls with neither,
such as a compaction without usage, count with none. A price override
with its own calibration can give a pricier model smaller terms and so a
negative difference. The report states the lower total only when the
difference over all counted calls is positive; otherwise the finding's
`share_of_base_case` in the JSON is 0.

## JSON

Every `--json` output has a `schema_version`, which changes only when a
field is removed or changed; within a version fields are only added.
Values are unrounded, energy in Wh and emissions in g CO2e. An estimate's
`activity_quality` is `P` when its token counts come from the logs and `E`
when they include [estimated tokens](#estimated-tokens).
