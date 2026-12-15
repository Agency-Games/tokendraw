# Models you run yourself

tokendraw's shipped data describes models served from data centres. For a
model that runs on your own machine, you measure the machine and describe
it in a data override: a provider, a model record and a parameter set.
This page says what to measure, how to turn it into the parameters, and
what the result covers, with one machine as the example.

## What tokendraw reads

The client has to log each call's usage, with its cached tokens, provider
and model. Checked on 2026-12-09:

- pi 1.7.0 with llama-server (llama.cpp build b13097) as an
  `openai-completions` provider: pi logs the provider name from its
  `models.json` (here `llama-cpp`), the model id (here the llama-server
  alias `qwen3.5-9b`) and the cached tokens, and tokendraw reads them.
- llama-server reports cached tokens on chat completions
  (`prompt_tokens_details.cached_tokens`) and on Responses
  (`input_tokens_details.cached_tokens`).
- Codex 0.174 with llama-server and Qwen3.5 9B did not run: the model's
  chat template refuses Codex's second system message.

Not checked: Ollama and LM Studio. Claude Code pointed at a local server
logs its provider as `anthropic`, so tokendraw would use Anthropic's data
for those calls.

A provider that no record names uses the `unknown` provider, and a model
that no record matches uses the `frontier` parameter set. Both describe a
data centre, and the report names them as unmatched. A model that only a
family record such as `gpt-*` matches uses that record's set.

## The override

Put a TOML file in tokendraw's `data` directory
([data/README.md](../data/README.md#overriding-and-extending-the-data)).
[local-models/data.toml](local-models/data.toml) is the example's file,
complete:

- a source for your measurement;
- a provider whose `id` is the provider name your client logs, with one
  site, the country or US state your machine draws its electricity from,
  and a PUE of 1, since there is no data centre;
- a model whose `pattern` is the model id your client logs, pointing to
  your parameter set;
- the parameter set, with the values below, `c0` of 0 and `idle` of 1.

`tokendraw data` lists the records and names the file. The report calls
the label `M` "disclosed by the provider": here, the provider is you.

## What to measure

tokendraw estimates each call's energy from its tokens:

```
E = idle * PUE * [ a_p * n_new * (L + n_new/2)
                 + a_d * n_out * (L + n_new + n_out/2)
                 + b_in * n_new + b_out * n_out + c0 * L ]
```

with `L` the cached tokens, `n_new` the new input tokens and `n_out` the
output tokens. `a_p` and `a_d` are the attention over earlier tokens,
`b_in` and `b_out` the rest of the work per token, and `c0` reloading a
cached token. Four measurements fix the four terms that matter on one
machine:

- the energy per prompt token of fresh prompts of two lengths (here 4,096
  and 16,384 tokens), which gives `b_in` and `a_p`;
- the energy per generated token after two context lengths (here 1,024
  tokens after 1 and after 16,384), which gives `b_out` and `a_d`.

llama-server keeps a conversation's cache in GPU memory and reuses it in
place, so a cached token costs nothing to reload: `c0` is 0. A machine
that serves only you holds no capacity in reserve for others: `idle` is
1. A call with a cached context is measured as a check of the result.

[local-models/run.sh](local-models/run.sh) runs the measurement for one
model on an NVIDIA GPU: GPU board power from `nvidia-smi` every 100 ms,
60 s idle with no model loaded, then
[local-models/measure.py](local-models/measure.py) against llama-server:
60 s idle with the model loaded, each test once unmeasured and 5 times
measured, the cached call, and 60 s idle again. Prompts are windows of
tokens cut from a text file, with the prompt cache off, so each is
processed fresh. A prompt test is a block of back-to-back prompts filling
at least 5 s.
[local-models/analyze.py](local-models/analyze.py) integrates the power
over each test, interpolated at its start and end, takes the median of
the 5, and fits the parameters. On Linux with `llama-server`, `curl` and
`python3`, give your model file, its name and a text file of at least
100,000 tokens:

```
cd docs/local-models
sh run.sh Qwen3.5-9B-Q4_K_M.gguf qwen3.5-9b corpus.txt my-measurement
python3 -I analyze.py my-measurement
```

`nvidia-smi`'s `power.draw` is averaged over about a second and lags a
request that lasts a few seconds, so the analysis integrates
`power.draw.instant`, and the prompt tests run in blocks. In a first run
with single prompts of 2,048 tokens (0.57 s each) and `power.draw`, the
raw energy per prompt token came out at a third of the figure for 16,384
tokens; in blocks the two differ by 6 percent.

## The band

Each parameter carries two figures:

- net, the energy the work adds: everything the board drew less its idle
  draw with the model loaded over the same time. This is the lower bound,
  the low case and the base case.
- raw, everything the board drew while it computed. This is the high case
  and the upper bound.

The difference is the board's idle draw during the calls, which the
machine draws whether or not you use the model.

## The example

One NVIDIA GeForce RTX 4070 (12 GB, driver 620.85.02), llama.cpp build
b13097 with CUDA 13.5, every layer on the GPU, flash attention on, one
slot of 32,768 tokens. The model is Qwen3.5 9B (`Qwen/Qwen3.5-9B`,
Apache 2.0), `unsloth/Qwen3.5-9B-GGUF` file `Qwen3.5-9B-Q4_K_M.gguf`,
5,680,522,464 bytes, SHA-256
`03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8`. The
prompts are cut from tokendraw's own Rust source (`src/`). Other programs
used the GPU throughout and kept the board at about 41 W idle; the idle
draw with the model loaded was 41.1 W before the tests and 39.3 W after
them.

Measured, medians of 5 ([local-models/results.json](local-models/results.json),
from [local-models/measurement/](local-models/measurement/)):

| Test | J per token, net | J per token, raw |
| --- | --- | --- |
| Prompts of 4,096 tokens, per prompt token | 0.03451 | 0.04508 |
| Prompts of 16,384 tokens, per prompt token | 0.03674 | 0.04759 |
| 1,024 tokens generated after 1 token, per token | 1.991 | 2.515 |
| 1,024 tokens generated after 16,384 tokens, per token | 2.244 | 2.829 |

Fitted:

| Parameter | Net (lower bound to base case) | Raw (high case, upper bound) | Arithmetic, net |
| --- | --- | --- | --- |
| `a_p`, uJ per pair | 0.364 | 0.409 | (0.03674 - 0.03451) / ((16,384 - 4,096) / 2) |
| `a_d`, uJ per pair | 15.5 | 19.1 | (2.244 - 1.991) / 16,383 |
| `b_in`, J per token | 0.0338 | 0.0442 | 0.03451 - a_p x 2,048 |
| `b_out`, J per token | 1.98 | 2.51 | 1.991 - a_d x 513 |

A prompt token attends on average to half the prompt before it, hence
the halves; a generated token attends to the context and half the
generated tokens before it, hence 513 and 16,384 + 512. `data.toml` holds the fit
of the unrounded medians in `results.json`, to three figures.

Checks:

- The cached call, 16,384 cached tokens, 1,024 new and 256 out: the
  formula gives 618 J net and 780 J raw, measured 586 J and 752 J. The
  formula is 4 to 5 percent high.
- pi doing a small coding task (implement a Roman numeral function until
  its tests pass) took 4 calls in 12 s, with 1,801 new input tokens, 6,456
  cached and 773 output (`task/calls.jsonl`). With the example's data,
  `tokendraw report` gives 0.449 Wh in the base case and 0.570 Wh in the
  high case. The board drew 0.476 Wh net, 6 percent more than the base
  case, and 0.666 Wh raw, from pi's start until 5 s after it exited, by
  when the board had finished the last call and settled to idle
  ([local-models/task/](local-models/task/), `agent_task` in
  `results.json`). Between calls, while pi ran the tests, the board sat
  at its idle draw, which net subtracts, so the net figures are the ones
  to compare; the raw figure also counts that idle time.

These figures are one machine, one model and one build. Another GPU,
quantization, context setting or llama.cpp build changes them; measure
your own.

## What the figure leaves out

- Everything but the GPU board: the CPU, memory, disks, fans, the power
  supply's losses and the screen. A wall-socket meter covers the whole
  machine; its readings go into the same arithmetic.
- The machine's draw between calls, while you read or tools run; the net
  cases leave it out and the raw cases count it only while a call is
  computed.
- Making the hardware.

A data-centre estimate includes the servers' host CPU and memory, idle
capacity and the building's overhead, so a figure from the GPU board
alone is the lower of the two to compare.

## Comparing on a task

To compare a local model with a hosted one on the same task, report each
run on its own, with `--since` and `--until` at the run's start and end
(RFC 3339 times) or `--project` for a checkout used by one run. Use the
same client for both where you can: clients differ in how much they send.
On the task above, Codex sent 15,400 new input tokens to its hosted model
and pi 1,801 to the local one. Whether each run passed the task is yours
to record; tokendraw does not know.
