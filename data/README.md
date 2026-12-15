# Data

The values tokendraw's estimates come from, each with its sources. The
files are built into the binary byte for byte; `tokendraw data` names each
file and its SHA-256, and `tokendraw data export <dir>` writes them out.
You can [override or extend](#overriding-and-extending-the-data) any record
with your own files.

| File | Holds |
| --- | --- |
| `data.toml` | The data version, the review interval and the sources the other files cite |
| `energy/parameter-sets.toml` | The `frontier` parameter set of the per-call energy model, whose attention terms `cargo xtask open-weight-sets` writes |
| `energy/open-weight-sets.toml` | Parameter sets of open-weight models from their published configurations, written by `cargo xtask open-weight-sets` |
| `energy/price-calibration.toml` | The weight energy per USD at open-weight hosts' prices and the markup band, written by `cargo xtask price-calibration` |
| `energy/prices.toml` | Closed models' list prices, with their long-context prices |
| `energy/models.toml` | Model-name patterns, each with a parameter set, optionally a price, and whether its weights are open, closed or unknown |
| `providers.toml` | Per provider: the grid geographies it serves from, and its PUE |
| `grid/ember.toml` | Grid intensity per country and US state, from Ember (CC BY 4.0, see `grid/README.md`) |
| `discovery.toml` | Where agents without an adapter keep their logs, so a report can say it found them but did not read them |
| `findings.toml` | The parameters of the report's findings, such as the cache-read tokens above which a call is long-context, and the steps a user of each client can take |

The `cargo xtask` commands take the arguments under "Updating the shipped
data".

## Overriding and extending the data

To replace or add a record, put TOML files in the `data` directory of the
configuration directory: `$XDG_CONFIG_HOME/tokendraw/data` (default
`~/.config/tokendraw/data`) on Linux,
`~/Library/Application Support/tokendraw/data` on macOS and
`%APPDATA%\tokendraw\data` on Windows. They use the schema of the shipped
files and are read in file name order. A record with a shipped id replaces
that record whole; a record with a new id adds one. Each record you write
carries its own sources and review date. The same id in two of your files
and an unknown key are errors that name the file.

For example, to say that the calls to a model you run yourself are made
in France:

```toml
[sources.my-setup]
title = "Our inference server"
publisher = "Example studio"
accessed = 2026-10-01

[[provider]]
id = "ollama"
sites = ["ember:FRA"]
label = "M"
sources = ["my-setup"]
basis = "One workstation in Paris"
reviewed = 2026-10-01

[provider.pue]
lower_bound = 1
low_case = 1
base_case = 1
high_case = 1
upper_bound = 1
label = "M"
sources = ["my-setup"]
basis = "No data centre, so no facility overhead"
```

That sets where the calls run and their PUE. Their energy still comes
from the `frontier` set, which describes a data centre;
[docs/local-models.md](../docs/local-models.md) measures your machine and
adds the model and its parameter set, with a complete file.

`tokendraw data` shows the result and names every override with its
file's SHA-256. `report --json` names the data version: the date of the
last change to the shipped data (with a suffix for same-day changes), a SHA-256 of the shipped files and the
SHA-256 of each of your files. `report --verbose` shows the date, the
first 12 characters of the shipped files' hash and your files.

## Records

Every record has an `id` (an action has none, see below), its values, a
quality label, the ids of its sources, a review date (`reviewed`) and,
where a value is derived, its `basis` in words. Labels: `M` disclosed by
the provider for this model, `C` published by a company and not
verified, `I` independent research, `D` the tool's default with a range.
`S`, spend-based, is refused: such figures are a cross-check only and
never enter an estimate. A report labels each estimate with the weakest
label among the records it uses.

A parameter or a PUE has five values in energy case order: `lower_bound`,
`low_case`, `base_case`, `high_case`, `upper_bound`. The bounds are what
non-disclosure leaves open; the low and high case are the spread across
documented designs and hardware. Reports give cases, not confidence intervals.
For markup the low energy case takes the high value
and vice versa. `tokendraw data` prints the markup divisors in energy
order. TOML and JSON keep markup in ascending order.

A source (`[sources.<id>]`) has a `title`, `publisher` and `accessed`
date, and where they exist a `url`, a `published` date (a year, month or
day), the `licence` of data taken from it and the `sha256` of a downloaded
file.

## Models

A model's `pattern` is an exact model name or a prefix followed by `*`; an
exact match wins, then the longest prefix. Where your `name` or `name*`
and a shipped `name` or `name*` both match, yours wins. A model that no
pattern matches uses the `frontier` parameter set and is reported as
unmatched.

A record with a prefix pattern and no price says what it covers:
`family = true` for a family of models such as `gpt-*`, or `family =
false` for the dated or aliased ids of one model such as `kimi-k2.6*`.
The report lists every model that only a family record matches, with its
calls, so a new model id shows up in the first report that has its calls.
A record of the model's own, with an exact pattern, takes it off the
list. A price is one model's, so a priced prefix such as
`claude-haiku-4-5*` takes no `family`, and neither does an exact pattern.
Loading refuses a record that breaks these rules.

## Providers

A provider's `id` is its name as the logs record it; a provider that no
record names uses `unknown`. Its grid intensity is computed from its
`sites`: the base case is their mean, the low and high case are the
lowest and the highest, and the bounds also cover `bounds_sites`,
which is a list, `"listed"` (every geography a shipped provider lists) or
`"all"` (every geography in the shipped grid data). `unknown`'s `sites =
"named"` is every shipped provider's sites. These come from the shipped
data only, so a provider or geography you add changes no other record;
a shipped geography you replace reaches every provider that uses it.

Grid intensity is location-based: the emissions of the electricity
generated where a provider's sites are, from Ember (`grid/README.md`).
Renewable energy certificates and power purchase agreements, which
market-based accounting subtracts, are not used: they do not change the
electricity a call drew from the grid where it ran, and one physical
basis keeps every provider's figures comparable. The standards
disagree. SCI for AI does not let market-based instruments reduce its
score (https://github.com/Green-Software-Foundation/sci-ai), ITU-T
L.1801 prefers market-based figures
(https://www.itu.int/rec/T-REC-L.1801), and the GHG Protocol's ICT
Sector Guidance calls reporting both best practice
(https://ghgprotocol.org/guidance-0). The difference can be large:
Google reports Gemini's emissions market-based only, at 94 g CO2e per
kWh against 345 location-based (https://arxiv.org/abs/2508.15734). A
market-based figure would be a separate column, from a factor a
provider publishes with how it is allocated, never subtracted from the
location-based one. The shipped data has none.

## Locations

A `[[location]]` record names a client without an adapter (`id`, as the
report shows it) and the `paths` where its logs with per-call usage may
be, each with the OSes it applies to (`linux`, `macos`, `windows`). A
path starts with `~` for the home directory, or with `$NAME` or `%NAME%`
for an environment variable, and is skipped when the variable is unset,
empty or relative; `/` separates components on every OS. The first
existing path for the OS is the location the report shows. A record with
the id of a user adapter's client is ignored, since that adapter reports
its own location.

A `[[finding]]` record holds the parameters of one finding of the report,
by its `id`. `long-context` has `cached_tokens`: a call whose cache-read
tokens exceed it is long-context, which the report's "Where the energy
goes" counts. `fixed-context` has no parameters. `model-choice` has
`roles`, the roles whose calls it counts (`interactive`, `subagent`,
`headless`).

An `[[action]]` record holds the `steps` a user of one `client` can take
about one `finding`, each naming the client's command or setting. It has
no `id`: the finding and the client identify it, so a record for a shipped
pair replaces that record, and a record for another client adds its
steps. A finding counts only the calls of clients it has steps for. A
`model-choice` record also names the `model` record the client's calls
are compared with, which must have a price. For example, for a user
adapter's client:

```toml
[sources.my-agent-docs]
title = "My agent's commands"
publisher = "Example studio"
accessed = 2026-10-15

[[action]]
finding = "long-context"
client = "my-agent"
steps = ["/summarize during a task", "/reset between tasks"]
label = "C"
sources = ["my-agent-docs"]
basis = "The agent's command list"
reviewed = 2026-10-15
```

## Open-weight models

A model with a published layout in `xtask/open-weight-sets.toml` has
its own parameter set in `energy/open-weight-sets.toml`, derived from the attention
layout in `xtask/open-weight-sets.toml` and its active parameters.
Attention that grows with every earlier token (full attention, compressed
attention without a top-k cap, lightning indexers) sets `a_p` and `a_d`;
attention capped at a sliding window, a top-k selection or a linear
layer's fixed state costs the same per token beyond its cap and is added
to `b_in` and `b_out` at the cap, so below the cap the set counts slightly
more than the model does. The weight terms scale the `frontier` anchor by
the model's active parameters, `c0` reloads the key-value bytes a cached
token holds, and `idle` is `frontier`'s. Since the design is published and
only the serving hardware is not, the base case is a B200 node, and
the low and high case and the bounds all run from a GB200-class node with
FP8 attention to an H100 node.

A long context also holds accelerator memory. `a_m` and `l_m` charge for
that: each output token whose context (cached, new and half the output
tokens) exceeds `l_m` tokens costs `a_m` per token beyond it. The key-value
bytes held per context token, after compression, and the replica's weight
bytes give the number of sequences that fit in 90% of the node's memory;
fewer sequences share each weight read and the node's fixed power, so
each output token costs more. `l_m` is the context at which the memory
holds DeepSeek's fleet batch of 88.1 sequences per GPU, which `b_out`
already includes, so the term only adds the cost of smaller batches. The
replica is the fewest 8-GPU nodes that keep the weights within half of
each GPU's memory, and the fixed work per step is the weight bytes plus
an equivalent of 20 GB on a B200 or GB200 and 12 GB on an H100, from
ML.ENERGY's batch sweeps. Weight bytes are the published checkpoints'
file sizes.

## The frontier set

`frontier` is the set for a closed model, whose attention design no lab
discloses. Its attention, reload and memory terms, `a_p`, `a_d`, `c0`,
`a_m` and `l_m`, come from the open-weight sets, so they assume a closed model's attention is no
less efficient than that of the documented large open-weight models:

- the low case, base case and high case are the lowest, the median and
  the highest base case of the sets of models with at least 40 billion
  active parameters;
- the lower bound is the lowest lower bound of every open-weight set;
- the upper bound is the highest upper bound of those large sets and of
  Llama 3.1 405B, a dense model with full attention, on an H100 node.

`a_m` and `l_m` follow the same rule, taking each case's `l_m` from the
set that gives its `a_m`, so a higher `a_m` comes with a lower `l_m`.

`cargo xtask open-weight-sets --reviewed <date>` ("Updating the shipped
data" below) writes these five terms into `energy/parameter-sets.toml`
and keeps the set's other values, which are edited there. `b_in` and
`b_out` scale DeepSeek's fleet statistics per input and output token to
about 100 billion active parameters on a B200 node; the input figure
includes some attention over the context, which `a_p` counts again, and
the set's low case covers that overlap.

## Prices

No lab discloses the energy of its closed models, but each lists a price,
and across open-weight models price tracks the energy of the model's
weights. A model record that names a `price` uses its parameter set with
`b_in` and `b_out` taken from that price; its attention, reload and memory
terms and `idle` stay the set's.

- The reference call, 1,000 new input and 500 output tokens without cache,
  costs `p` USD at the list price.
- Its weight energy is `p` times the calibration's `wh_per_usd` divided by
  its `markup`; the low values divide by the high markup, so the bands stay
  in order.
- `b_in` and `b_out` split that energy in the ratio `anchor_in_j` :
  `anchor_out_j`.

A price's `tier` records a listed long-context price: above
`above_prompt_tokens` prompt tokens (uncached input, cache writes and
cache reads), the lab charges the whole call at the tier's prices. Tiers
do not change the estimate. The labs do not say what the surcharge pays
for, and the attention terms already grow with the context.

The derived sets are named `<set>@<price>`; `tokendraw data` lists them. They are computed when the
data loads, so overriding a price, the calibration or the base set changes
every set derived from it. Parameter set and price ids may hold only
ASCII letters, digits, `.`, `-` and `_`.

The calibration, `wh_per_usd`, estimates the weight energy a dollar
buys at open-weight hosts. Each host and model counts once, at the
median of that host's endpoint prices for the reference call. The
numerator is weight energy at load estimated from active parameters.
The base case is the median across 167 such pairs on OpenRouter, 38.7
Wh per USD on the assumed B200 hardware. The calculation and sources
are in [the calibration](energy/price-calibration.toml).

The 25 models include older, smaller and dense models alongside recent
large mixture-of-experts models. This lets both groups inform the
estimate while giving more weight to widely hosted models. We do not
know which group has prices more like a closed model's. Models marked
`price_only` in the calibration inputs supply prices and active counts
without changing the attention and memory estimates.

`markup` divides the lab's list price by what open hosts would charge
for the same serving cost. The base case assumes parity. A positive
value below 1 means a relative subsidy and increases the energy
estimate. A value above 1 means a premium and lowers it. Relative
subsidy need not mean a loss if hosts also make a margin.

The bounds of 0.5 and 3.33 use Anthropic's revenue relative to cost of
revenue in 2024 and OpenAI's reported compute margin for paying users
in October 2025 as examples of scale, assuming hosts charge cost.
These figures mix products. Neither identifies a particular model's
API margin. The low and high cases are geometric midpoints between
parity and each bound. Both the markup and the host calibration are
defaults (D), with no known probabilities. At the highest list prices
the high case combines a large amount of work per dollar with a lab
discount. This can imply much more work than any model in the sample
does. A price may also reflect speed or quality, so the estimate does
not tell you the model's size.

The calibration can be rerun but not reproduced exactly: OpenRouter's
terms keep its prices out of this repository, and its endpoints list only
the prices in force, so a rerun gives the value of its day. The URL and
SHA-256 of each file used are in `energy/price-calibration.toml`.

## Updating the shipped data

- Change a value together with its sources, `basis` and `reviewed` date in
  one commit, and set `id` in `data.toml` to the date of the change.
  Append `.2` for the second change on a date, `.3` for the third and so on.
- Review every record within the review interval in `data.toml`, and every
  price within `price_review_interval_days`, since labs change prices
  within weeks; `tokendraw data` lists the records that are overdue.
- Refresh the grid data from Ember's latest CSV files at the review:
  download the yearly global file and the US yearly file from
  https://ember-energy.org/data/, then run

  ```
  cargo xtask ember global.csv us.csv --global-url <url> --us-url <url> --accessed <date>
  ```

  which rewrites `grid/ember.toml` with the files' URLs and SHA-256. Do
  not commit the CSV files.
- Regenerate the price calibration when its models, their prices, the
  anchor or the reference call change, since every host cell uses them. A
  change to the markup alone, which no cell uses, can be copied from
  `xtask/price-calibration.toml` into `energy/price-calibration.toml` by
  hand; a test fails while the fields the two share differ. To
  regenerate:
  download `https://openrouter.ai/api/v1/models/<slug>/endpoints` for every
  slug in `xtask/price-calibration.toml`, one file each, then run

  ```
  cargo xtask price-calibration <files> --accessed <date>
  ```

  which rewrites `energy/price-calibration.toml` with only the five values
  and each file's URL and SHA-256. OpenRouter's terms do not allow copying
  its data, so do not commit the files or any price from them.
- Regenerate the open-weight sets when a model's configuration, its active
  parameters, the `anchor` or the `hardware` factors in
  `xtask/price-calibration.toml`, the hardware scenarios or the `frontier`
  rule in `xtask/open-weight-sets.toml` or the `frontier` set's `idle`
  change:

  ```
  cargo xtask open-weight-sets --reviewed <date>
  ```

  which rewrites `energy/open-weight-sets.toml` and the `frontier` set's
  attention terms in `energy/parameter-sets.toml`. A test fails while
  either shipped file differs from what the command writes.
