//! Layer L1, inference electricity.
//!
//! Node energy at load is
//! `a_p * prefill_pairs + a_d * decode_pairs + b_in * n_new + b_out * n_out + c0 * L`,
//! plus `a_m * memory_pairs` for a set with the memory term;
//! IT energy is node energy times `idle`, facility energy IT energy times
//! (PUE - 1), and emissions energy times the provider's grid intensity.
//! Every product pairs like bands: lower bound with lower bound, and so on.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Add;

use crate::data::{Data, Factor, Five, Label, ParameterSet, ResolvedProvider};
use crate::ledger::{Usage, WithoutFixed};
use crate::quantity::{GramsCo2e, Tokens, WattHours};

const JOULES_PER_WATT_HOUR: f64 = 3600.0;
const JOULES_PER_MICROJOULE: f64 = 1e-6;
const JOULES_PER_MILLIJOULE: f64 = 1e-3;
const WATT_HOURS_PER_KILOWATT_HOUR: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub provider: String,
    /// The id of the provider record that applied, possibly the fallback.
    pub record: String,
    pub calls: u64,
    pub it: Five<WattHours>,
    pub facility: Five<WattHours>,
    pub energy: Five<WattHours>,
    pub emissions: Five<GramsCo2e>,
    /// The weakest label of the parameters and PUE used.
    pub energy_quality: Label,
    /// The weakest label of the provider record and its geographies.
    pub grid_quality: Label,
    pub emissions_quality: Label,
}

/// Parts of the base case L1 energy, by what the calls did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breakdown {
    /// The terms that grow with the context: `a_p`, `a_d` and `c0`.
    pub context_terms: WattHours,
    /// The memory term `a_m`: decode steps a long context displaces.
    pub memory_terms: WattHours,
    /// The calls whose cache-read tokens exceed the threshold the usage was
    /// split by.
    pub cached_above: WattHours,
    /// The same calls by client, for the findings, which count only the
    /// clients they have an action for.
    pub cached_above_by_client: BTreeMap<String, Calls>,
    /// By client, every call and the energy of the fixed context of the
    /// calls: their energy less that of the same calls without it.
    pub fixed_by_client: BTreeMap<String, Fixed>,
    /// By client, the calls in the roles of `model-choice` whose per-token
    /// terms exceed those of the model the data compares them with.
    pub larger_model_by_client: BTreeMap<String, LargerModel>,
    pub by_client: BTreeMap<String, WattHours>,
    pub by_role: BTreeMap<String, WattHours>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Calls {
    pub calls: u64,
    /// Base case.
    pub energy: WattHours,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fixed {
    pub calls: u64,
    /// The sum over calls.
    pub tokens: Tokens,
    /// Base case.
    pub energy: WattHours,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LargerModel {
    pub calls: u64,
    /// Base case.
    pub energy: WattHours,
    /// The base case energy of the per-token terms (`b_in`, `b_out`) above
    /// those of the compared model, with the same tokens; negative where
    /// the data gives a pricier model smaller terms.
    pub difference: WattHours,
}

/// Excludes the cache residency term `R`, which the data does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct L1 {
    /// By provider name.
    pub groups: Vec<Group>,
    pub energy: Five<WattHours>,
    pub facility: Five<WattHours>,
    pub emissions: Five<GramsCo2e>,
    /// The weakest label of the parameters and PUE used; `None` without
    /// calls.
    pub energy_quality: Option<Label>,
    /// The weakest label of those, the provider records and the
    /// geographies of their sites and bounds sites; `None` without calls.
    pub emissions_quality: Option<Label>,
    pub parameter_sets: Vec<String>,
    /// Model names no pattern matched, with their calls.
    pub unmatched_models: Vec<(String, u64)>,
    /// Model names only a family record matched, with that record's id and
    /// their calls.
    pub family_models: Vec<(String, String, u64)>,
    /// Provider names no record named, with their calls.
    pub unmatched_providers: Vec<(String, u64)>,
    pub breakdown: Breakdown,
    pub calls: u64,
}

#[must_use]
pub fn l1(data: &Data, usage: &[Usage]) -> L1 {
    let zero = Five::same(WattHours(0.0));
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut uncovered = Uncovered::default();
    let mut total = L1 {
        groups: Vec::new(),
        energy: zero,
        facility: zero,
        emissions: Five::same(GramsCo2e(0.0)),
        energy_quality: None,
        emissions_quality: None,
        parameter_sets: Vec::new(),
        unmatched_models: Vec::new(),
        family_models: Vec::new(),
        unmatched_providers: Vec::new(),
        breakdown: Breakdown::default(),
        calls: 0,
    };
    let mut sets = BTreeSet::new();
    for row in usage {
        uncovered.add(data, row);
        let set = data.parameter_set(&row.model);
        let provider = data.provider(&row.provider);
        let (set, provider) = (set.record, provider.record);
        sets.insert(set.id.clone());
        let energy_label = parameter_label(set).max(provider.provider.pue.label);
        let grid_quality = grid_label(data, provider);
        total.energy_quality = total.energy_quality.max(Some(energy_label));
        total.emissions_quality = total
            .emissions_quality
            .max(Some(energy_label.max(grid_quality)));
        let pue = provider.provider.pue.five();
        let (node, context, memory) = node(set, &Load::of(row));
        let it = node.zip(&set.idle.five(), |node, idle| node * idle);
        let facility = it.zip(&pue, |it, pue| WattHours(it * (pue - 1.0)));
        let energy = it.zip(&pue, |it, pue| it * pue);
        let emissions = energy.zip(&provider.grid, |energy, grid| {
            GramsCo2e(energy / WATT_HOURS_PER_KILOWATT_HOUR * grid.0)
        });
        let (it, energy) = (it.map(WattHours), energy.map(WattHours));
        let group = groups.entry(row.provider.clone()).or_insert_with(|| Group {
            provider: row.provider.clone(),
            record: provider.provider.id.clone(),
            calls: 0,
            it: zero,
            facility: zero,
            energy: zero,
            emissions: Five::same(GramsCo2e(0.0)),
            energy_quality: energy_label,
            grid_quality,
            emissions_quality: energy_label.max(grid_quality),
        });
        group.energy_quality = group.energy_quality.max(energy_label);
        group.emissions_quality = group.emissions_quality.max(energy_label.max(grid_quality));
        group.calls += row.calls;
        group.it = add(&group.it, &it);
        group.facility = add(&group.facility, &facility);
        group.energy = add(&group.energy, &energy);
        group.emissions = add(&group.emissions, &emissions);
        let breakdown = &mut total.breakdown;
        let base_case = WattHours(energy.base_case.0);
        breakdown.context_terms =
            breakdown.context_terms + WattHours(context * set.idle.base_case * pue.base_case);
        breakdown.memory_terms =
            breakdown.memory_terms + WattHours(memory * set.idle.base_case * pue.base_case);
        if row.cached_above {
            breakdown.cached_above = breakdown.cached_above + base_case;
            let client = breakdown
                .cached_above_by_client
                .entry(row.client.clone())
                .or_default();
            client.calls += row.calls;
            client.energy = client.energy + base_case;
        }
        add_fixed(row, set, base_case, pue.base_case, breakdown);
        add_larger_model(data, row, set, base_case, pue.base_case, breakdown);
        total.calls += row.calls;
        for (part, key) in [
            (&mut breakdown.by_client, &row.client),
            (&mut breakdown.by_role, &row.role),
        ] {
            let sum = part.entry(key.clone()).or_insert(WattHours(0.0));
            *sum = *sum + base_case;
        }
        total.facility = add(&total.facility, &facility);
        total.energy = add(&total.energy, &energy);
        total.emissions = add(&total.emissions, &emissions);
    }
    total.groups = groups.into_values().collect();
    total.parameter_sets = sets.into_iter().collect();
    total.unmatched_models = uncovered.models.into_iter().collect();
    total.family_models = uncovered
        .family_models
        .into_iter()
        .map(|((name, record), calls)| (name, record, calls))
        .collect();
    total.unmatched_providers = uncovered.providers.into_iter().collect();
    total
}

/// The calls of models and providers without a data record of their own.
#[derive(Default)]
struct Uncovered {
    models: BTreeMap<String, u64>,
    /// Keyed by model name and family record id.
    family_models: BTreeMap<(String, String), u64>,
    providers: BTreeMap<String, u64>,
}

impl Uncovered {
    fn add(&mut self, data: &Data, row: &Usage) {
        match data.model(&row.model) {
            None => *self.models.entry(row.model.clone()).or_default() += row.calls,
            Some(model) if model.is_family() => {
                *self
                    .family_models
                    .entry((row.model.clone(), model.id.clone()))
                    .or_default() += row.calls;
            }
            Some(_) => {}
        }
        if !data.provider(&row.provider).matched {
            *self.providers.entry(row.provider.clone()).or_default() += row.calls;
        }
    }
}

/// Adds the calls of `row`, also those without fixed context, so the mean
/// does not depend on how calls are grouped, and the energy of their fixed
/// context: `energy`, their base case energy, less that of the calls
/// without it at the same parameter set.
fn add_fixed(
    row: &Usage,
    set: &ParameterSet,
    energy: WattHours,
    pue: f64,
    breakdown: &mut Breakdown,
) {
    let without: &WithoutFixed = &row.without_fixed;
    let fixed = breakdown
        .fixed_by_client
        .entry(row.client.clone())
        .or_default();
    fixed.calls += row.calls;
    if without.fixed.0 == 0 {
        return;
    }
    let (node, _, _) = node(set, &Load::without_fixed(row));
    fixed.tokens = Tokens(fixed.tokens.0 + without.fixed.0);
    fixed.energy = fixed.energy + WattHours(energy.0 - node.base_case * set.idle.base_case * pue);
}

/// Adds the calls of `row` when its client has a `model-choice` action,
/// its role is one the finding counts and its model is pricier than the
/// compared model ([`Data::pricier`]), with the energy of its set's
/// per-token terms above the compared model's at the row's tokens, which
/// the report sums by client, provider, model, role and whether the cache
/// reads pass the long-context threshold.
/// The other terms are the row's own on both sides, so only `b_in` and
/// `b_out` differ.
fn add_larger_model(
    data: &Data,
    row: &Usage,
    set: &ParameterSet,
    energy: WattHours,
    pue: f64,
    breakdown: &mut Breakdown,
) {
    let Some((model, roles)) = data.model_choice(&row.client) else {
        return;
    };
    if !roles.iter().any(|role| role.as_str() == row.role)
        || data
            .model(&row.model)
            .is_none_or(|record| !data.pricier(record, model))
    {
        return;
    }
    let Some(compared) = data.set_of_model(model) else {
        return;
    };
    let load = Load::of(row);
    let joules = (set.b_in_j_per_token.base_case - compared.b_in_j_per_token.base_case)
        * load.new_input
        + (set.b_out_j_per_token.base_case - compared.b_out_j_per_token.base_case) * load.output;
    let difference = joules / JOULES_PER_WATT_HOUR * set.idle.base_case * pue;
    let larger = breakdown
        .larger_model_by_client
        .entry(row.client.clone())
        .or_default();
    larger.calls += row.calls;
    larger.energy = larger.energy + energy;
    larger.difference = larger.difference + WattHours(difference);
}

/// The sums of calls the energy model reads.
struct Load {
    cache_read: f64,
    new_input: f64,
    output: f64,
    prefill_pairs: f64,
    decode_pairs: f64,
    memory_pairs: [f64; 5],
}

#[expect(
    clippy::cast_precision_loss,
    reason = "token counts stay far below 2^53"
)]
impl Load {
    fn of(usage: &Usage) -> Self {
        Self {
            cache_read: usage.cache_read.0 as f64,
            new_input: usage.new_input.0 as f64,
            output: usage.output.0 as f64,
            prefill_pairs: usage.prefill_pairs,
            decode_pairs: usage.decode_pairs,
            memory_pairs: usage.memory_pairs,
        }
    }

    fn without_fixed(usage: &Usage) -> Self {
        let without = &usage.without_fixed;
        Self {
            cache_read: without.cache_read.0 as f64,
            new_input: without.new_input.0 as f64,
            output: usage.output.0 as f64,
            prefill_pairs: without.prefill_pairs,
            decode_pairs: without.decode_pairs,
            memory_pairs: without.memory_pairs,
        }
    }
}

/// In Wh, with the base case values of the context terms and the memory
/// term.
fn node(set: &ParameterSet, usage: &Load) -> (Five<f64>, f64, f64) {
    let (cache_read, new_input, output) = (usage.cache_read, usage.new_input, usage.output);
    let term =
        |factor: &Factor, unit: f64, count: f64| factor.five().map(|value| value * unit * count);
    let terms = [
        term(
            &set.a_p_uj_per_pair,
            JOULES_PER_MICROJOULE,
            usage.prefill_pairs,
        ),
        term(
            &set.a_d_uj_per_pair,
            JOULES_PER_MICROJOULE,
            usage.decode_pairs,
        ),
        term(&set.b_in_j_per_token, 1.0, new_input),
        term(&set.b_out_j_per_token, 1.0, output),
        term(
            &set.c0_mj_per_cached_token,
            JOULES_PER_MILLIJOULE,
            cache_read,
        ),
    ];
    let [a_p, a_d, _, _, c0] = &terms;
    let context = (a_p.base_case + a_d.base_case + c0.base_case) / JOULES_PER_WATT_HOUR;
    let memory = match set.memory() {
        Some((a_m, _)) => {
            let [lower_bound, low_case, base_case, high_case, upper_bound] = usage.memory_pairs;
            let pairs = Five {
                lower_bound,
                low_case,
                base_case,
                high_case,
                upper_bound,
            };
            a_m.five()
                .zip(&pairs, |value, pairs| value * JOULES_PER_MICROJOULE * pairs)
        }
        None => Five::same(0.0),
    };
    let total = terms
        .iter()
        .chain([&memory])
        .fold(Five::same(0.0), |total, term| total.zip(term, |a, b| a + b))
        .map(|joules| joules / JOULES_PER_WATT_HOUR);
    (total, context, memory.base_case / JOULES_PER_WATT_HOUR)
}

/// By model name, the thresholds `l_m` of the sets of `models` with the
/// memory term, as [`crate::ledger::Split::memory`] takes them.
#[must_use]
pub fn memory_thresholds<'a>(
    data: &Data,
    models: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<String, [f64; 5]> {
    models
        .into_iter()
        .filter_map(|model| {
            let (_, l_m) = data.parameter_set(model).record.memory()?;
            let five = l_m.five();
            Some((
                model.to_owned(),
                [
                    five.lower_bound,
                    five.low_case,
                    five.base_case,
                    five.high_case,
                    five.upper_bound,
                ],
            ))
        })
        .collect()
}

pub fn parameter_label(set: &ParameterSet) -> Label {
    [
        Some(&set.a_p_uj_per_pair),
        Some(&set.a_d_uj_per_pair),
        Some(&set.b_in_j_per_token),
        Some(&set.b_out_j_per_token),
        Some(&set.c0_mj_per_cached_token),
        Some(&set.idle),
        set.a_m_uj_per_pair.as_ref(),
        set.l_m_tokens.as_ref(),
    ]
    .iter()
    .flatten()
    .map(|factor| factor.label)
    .max()
    .unwrap_or(Label::M)
}

fn grid_label(data: &Data, provider: &ResolvedProvider) -> Label {
    provider
        .site_ids
        .iter()
        .chain(&provider.bounds_ids)
        .filter_map(|id| data.geographies.get(id))
        .map(|geography| geography.label)
        .fold(provider.provider.label, Label::max)
}

fn add<T: Copy + Add<Output = T>>(total: &Five<T>, more: &Five<T>) -> Five<T> {
    total.zip(more, |a, b| a + b)
}

#[cfg(test)]
mod tests;
