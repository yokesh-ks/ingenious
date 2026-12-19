//! A session's totals, folded from its logged events (ADR 0012), and their
//! estimated cost (PRD §6.2 Session usage and cost).

use std::collections::BTreeMap;

use api_types::{Figure, ModelDetails, SessionEvent, SessionStats, Usage};

/// Folds `events`, in log order, into the session's totals. Logs written
/// before turns, steps and usage were recorded add only what they hold.
pub fn fold<'a>(events: impl IntoIterator<Item = &'a SessionEvent>) -> SessionStats {
    let mut stats = SessionStats::default();
    for event in events {
        match event {
            SessionEvent::TurnStarted { .. } => stats.turns += 1,
            SessionEvent::StepEnded {
                usage,
                first_token_ms,
                generation_ms,
                ..
            } => {
                stats.steps += 1;
                if let Some(ttft) = first_token_ms {
                    stats.ttft_ms += ttft;
                    stats.ttft_steps += 1;
                }
                stats.model_ms += first_token_ms.unwrap_or(0) + generation_ms.unwrap_or(0);
                if let Some(usage) = usage {
                    stats.usage_steps += 1;
                    stats.usage.input += usage.input;
                    stats.usage.output += usage.output;
                    stats.usage.cache_read += usage.cache_read;
                    stats.usage.cache_write += usage.cache_write;
                    stats.last_context_tokens = usage.input + usage.cache_read + usage.cache_write;
                    if let Some(generation) = generation_ms.filter(|ms| *ms > 0) {
                        if usage.output > 0 {
                            stats.decode_ms += generation;
                            stats.decode_tokens += usage.output;
                        }
                    }
                }
            }
            SessionEvent::ToolResult {
                started_at,
                ended_at,
                ..
            } if *started_at > 0 => {
                stats.tool_ms += ended_at.saturating_sub(*started_at);
            }
            SessionEvent::RequestContext { context_window, .. } => {
                stats.context_window = *context_window;
            }
            // A summary request is not a step, but its tokens are spent,
            // and the summary is what the context holds from then on.
            SessionEvent::Compacted {
                usage: Some(usage), ..
            } => {
                add(&mut stats.usage, usage);
                stats.last_context_tokens = usage.output;
            }
            // Suggested follow-ups are spent tokens too (#471), but they
            // don't join the conversation.
            SessionEvent::FollowUps {
                usage: Some(usage), ..
            } => add(&mut stats.usage, usage),
            _ => {}
        }
    }
    stats
}

/// The reported usage of `events`, in log order, summed by the provider and
/// model each step was sent to. A step logged before any event named its
/// model counts under empty ids.
pub fn usage_by_model<'a>(
    events: impl IntoIterator<Item = &'a SessionEvent>,
) -> Vec<((String, String), Usage)> {
    let mut current = (String::new(), String::new());
    let mut totals: BTreeMap<(String, String), Usage> = BTreeMap::new();
    for event in events {
        match event {
            SessionEvent::SessionStarted {
                provider, model, ..
            }
            | SessionEvent::RequestContext {
                provider, model, ..
            } => current = (provider.clone(), model.clone()),
            SessionEvent::ModelChanged { to, .. } => {
                current = (to.provider.clone(), to.model.clone())
            }
            SessionEvent::StepEnded {
                usage: Some(usage), ..
            }
            | SessionEvent::Compacted {
                usage: Some(usage), ..
            }
            | SessionEvent::FollowUps {
                usage: Some(usage), ..
            } => add(totals.entry(current.clone()).or_default(), usage),
            _ => {}
        }
    }
    totals.into_iter().collect()
}

fn add(total: &mut Usage, usage: &Usage) {
    total.input += usage.input;
    total.output += usage.output;
    total.cache_read += usage.cache_read;
    total.cache_write += usage.cache_write;
}

/// What `parts` cost, each usage at its model's prices, in millionths of a
/// US dollar. A price is needed only for the kind of tokens a usage holds,
/// so a missing cache price matters only when there are cache tokens; any
/// needed price that is unknown makes the whole cost unknown, as does
/// having no usage at all.
pub fn estimate_cost<'a>(
    parts: impl IntoIterator<Item = (&'a Usage, &'a ModelDetails)>,
) -> Option<u64> {
    // Prices are millionths of a dollar per million tokens, so tokens times
    // price is in millionths of a millionth; summed exactly, rounded once.
    let mut total: u128 = 0;
    let mut any = false;
    for (usage, details) in parts {
        any = true;
        for (tokens, price) in [
            (usage.input, &details.input_price),
            (usage.output, &details.output_price),
            (usage.cache_read, &details.cache_read_price),
            (usage.cache_write, &details.cache_write_price),
        ] {
            if tokens == 0 {
                continue;
            }
            let Some(Figure { value: price, .. }) = price else {
                return None;
            };
            total += u128::from(tokens) * u128::from(*price);
        }
    }
    any.then(|| ((total + 500_000) / 1_000_000) as u64)
}

#[cfg(test)]
mod tests {
    use api_types::Usage;

    use super::*;

    fn step(usage: Option<Usage>, first: Option<u64>, generation: Option<u64>) -> SessionEvent {
        SessionEvent::StepEnded {
            session_id: "s".into(),
            turn: 1,
            step: 1,
            usage,
            first_token_ms: first,
            generation_ms: generation,
        }
    }

    fn usage(input: u64, output: u64, cache_read: u64, cache_write: u64) -> Usage {
        Usage {
            input,
            output,
            cache_read,
            cache_write,
        }
    }

    #[test]
    fn totals_turns_steps_usage_and_time() {
        let events = [
            SessionEvent::TurnStarted {
                session_id: "s".into(),
                turn: 1,
                quick_answer: false,
                agent: None,
                search_mode: None,
            },
            SessionEvent::RequestContext {
                session_id: "s".into(),
                provider: "p".into(),
                model: "m".into(),
                context_window: Some(128_000),
            },
            step(Some(usage(100, 50, 4_000, 0)), Some(300), Some(500)),
            SessionEvent::ToolResult {
                session_id: "s".into(),
                call_id: "t".into(),
                output: String::new(),
                is_error: false,
                exit_code: None,
                meta: None,
                started_at: 10_000,
                ended_at: 10_035,
            },
            // A step whose provider reported no usage still counts.
            step(None, Some(200), Some(100)),
            step(Some(usage(20, 30, 4_100, 50)), None, Some(300)),
        ];
        let stats = fold(&events);
        assert_eq!(stats.turns, 1);
        assert_eq!(stats.steps, 3);
        assert_eq!(stats.usage_steps, 2);
        assert_eq!(stats.usage, usage(120, 80, 8_100, 50));
        assert_eq!(stats.model_ms, 300 + 500 + 200 + 100 + 300);
        assert_eq!(stats.tool_ms, 35);
        assert_eq!((stats.ttft_ms, stats.ttft_steps), (500, 2));
        assert_eq!((stats.decode_ms, stats.decode_tokens), (800, 80));
        assert_eq!(stats.last_context_tokens, 20 + 4_100 + 50);
        assert_eq!(stats.context_window, Some(128_000));
    }

    fn price(value: u64) -> Option<Figure> {
        Some(Figure {
            value,
            source: api_types::FigureSource {
                kind: api_types::FigureSourceKind::Catalog,
                name: "test".into(),
                date: None,
            },
        })
    }

    /// $3 in, $15 out, $0.30 cache reads and $3.75 cache writes per million.
    fn priced() -> ModelDetails {
        ModelDetails {
            input_price: price(3_000_000),
            output_price: price(15_000_000),
            cache_read_price: price(300_000),
            cache_write_price: price(3_750_000),
            ..ModelDetails::default()
        }
    }

    #[test]
    fn the_cost_charges_each_kind_of_token_at_its_price() {
        // 10,000 in ($0.03), 2,000 out ($0.03), 100,000 cache reads ($0.03)
        // and 4,000 cache writes ($0.015): $0.105.
        let used = usage(10_000, 2_000, 100_000, 4_000);
        assert_eq!(estimate_cost([(&used, &priced())]), Some(105_000));
    }

    #[test]
    fn the_cost_sums_models_and_rounds_once() {
        let cheap = ModelDetails {
            input_price: price(150_000),
            output_price: price(600_000),
            ..ModelDetails::default()
        };
        // A token at $0.15 per million is 0.15 millionths of a dollar: three
        // and two would each round to nothing, but five add up to one.
        let a = usage(3, 0, 0, 0);
        let b = usage(2, 0, 0, 0);
        let big = usage(1_000_000, 1_000_000, 0, 0);
        assert_eq!(
            estimate_cost([(&a, &cheap), (&b, &cheap), (&big, &priced())]),
            Some(3_000_000 + 15_000_000 + 1)
        );
        let many = usage(10, 0, 0, 0);
        assert_eq!(estimate_cost([(&many, &cheap)]), Some(2));
    }

    #[test]
    fn an_unknown_price_the_usage_needs_leaves_no_cost() {
        let no_output = ModelDetails {
            output_price: None,
            ..priced()
        };
        assert_eq!(estimate_cost([(&usage(10, 5, 0, 0), &no_output)]), None);
        let no_cache = ModelDetails {
            cache_read_price: None,
            cache_write_price: None,
            ..priced()
        };
        assert_eq!(estimate_cost([(&usage(10, 5, 7, 0), &no_cache)]), None);
        // Without cache tokens, unknown cache prices do not matter.
        assert_eq!(
            estimate_cost([(&usage(1_000_000, 0, 0, 0), &no_cache)]),
            Some(3_000_000)
        );
        // A free model costs nothing, which is not unknown.
        let free = ModelDetails {
            input_price: price(0),
            output_price: price(0),
            ..ModelDetails::default()
        };
        assert_eq!(estimate_cost([(&usage(10, 5, 0, 0), &free)]), Some(0));
        assert_eq!(estimate_cost([]), None);
    }

    #[test]
    fn usage_is_summed_by_the_model_each_step_went_to() {
        let context = |model: &str| SessionEvent::RequestContext {
            session_id: "s".into(),
            provider: "p".into(),
            model: model.into(),
            context_window: None,
        };
        let events = [
            context("a"),
            step(Some(usage(1, 2, 3, 4)), None, None),
            step(None, None, None),
            context("b"),
            step(Some(usage(10, 20, 0, 0)), None, None),
            context("a"),
            step(Some(usage(1, 2, 3, 4)), None, None),
        ];
        assert_eq!(
            usage_by_model(&events),
            vec![
                (("p".into(), "a".into()), usage(2, 4, 6, 8)),
                (("p".into(), "b".into()), usage(10, 20, 0, 0)),
            ]
        );
    }

    #[test]
    fn a_summary_request_adds_its_tokens_and_shrinks_the_context() {
        let events = [
            step(Some(usage(100, 50, 9_000, 0)), None, None),
            SessionEvent::Compacted {
                session_id: "s".into(),
                trigger: api_types::CompactionTrigger::Manual,
                summary: "notes".into(),
                usage: Some(usage(9_000, 400, 0, 0)),
                tokens_before: None,
                tokens_after: None,
            },
        ];
        let stats = fold(&events);
        assert_eq!(stats.steps, 1);
        assert_eq!(stats.usage, usage(9_100, 450, 9_000, 0));
        assert_eq!(stats.last_context_tokens, 400);
        assert_eq!(
            usage_by_model(&events),
            vec![((String::new(), String::new()), usage(9_100, 450, 9_000, 0))]
        );
    }

    #[test]
    fn an_old_log_without_steps_has_empty_totals() {
        let events = [
            SessionEvent::TurnStarted {
                session_id: "s".into(),
                turn: 0,
                quick_answer: false,
                agent: None,
                search_mode: None,
            },
            SessionEvent::Output {
                session_id: "s".into(),
                chunk: "hi".into(),
            },
            SessionEvent::ToolResult {
                session_id: "s".into(),
                call_id: "t".into(),
                output: String::new(),
                is_error: false,
                exit_code: None,
                meta: None,
                started_at: 0,
                ended_at: 0,
            },
        ];
        let stats = fold(&events);
        assert_eq!(stats.turns, 1);
        assert_eq!(stats.steps, 0);
        assert_eq!(stats.usage_steps, 0);
        assert_eq!(stats.tool_ms, 0);
        assert_eq!(stats.context_window, None);
    }
}
