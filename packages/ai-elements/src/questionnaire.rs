// SPDX-License-Identifier: Apache-2.0
//! Questionnaire (Issue #444): the agent's questions as a form, with
//! choices and a free-text answer for each, then what was answered.
//! Modelled on ai-elements' Questionnaire. The agent asks with
//! `ask_user_question`; the answers go back as `QuestionAnswer`s.

use std::collections::{BTreeMap, BTreeSet};

use dioxus::prelude::*;
use protocol::types::{Question, QuestionAnswer};

use crate::i18n::t;
use agent_ui::confirmation::{GHOST, PRIMARY};

/// Where a set of questions stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionnaireState {
    /// Waiting for answers.
    Open,
    /// Answered (or skipped).
    Answered,
    /// The turn stopped before the user answered.
    Cancelled,
}

/// A question's heading and text, as one line.
fn question_title(question: &Question) -> String {
    match &question.header {
        Some(header) if !header.is_empty() => format!("{header} {}", question.question),
        _ => question.question.clone(),
    }
}

/// The answers a form holds, one per question, picks in the order the
/// options are listed.
pub fn collect_answers(
    questions: &[Question],
    selected: &BTreeMap<String, BTreeSet<String>>,
    custom: &BTreeMap<String, String>,
) -> Vec<QuestionAnswer> {
    questions
        .iter()
        .map(|q| {
            let picked = selected.get(&q.id);
            QuestionAnswer {
                id: q.id.clone(),
                selected: q
                    .options
                    .iter()
                    .map(|o| o.label.clone())
                    .filter(|label| picked.is_some_and(|p| p.contains(label)))
                    .collect(),
                custom: custom
                    .get(&q.id)
                    .map(|text| text.trim().to_string())
                    .filter(|text| !text.is_empty()),
            }
        })
        .collect()
}

/// The questions: the form while they wait (or a note when this viewer
/// can't answer), then what was answered.
#[component]
pub fn Questionnaire(
    questions: Vec<Question>,
    state: QuestionnaireState,
    #[props(default)] answers: Option<Vec<QuestionAnswer>>,
    onsubmit: Option<EventHandler<Vec<QuestionAnswer>>>,
) -> Element {
    match state {
        QuestionnaireState::Open => match onsubmit {
            Some(onsubmit) => rsx! { QuestionForm { questions, onsubmit } },
            None => rsx! {
                p { class: "text-xs text-muted-foreground", {t("chat.questionPanel.waitingForYourAnswer")} }
            },
        },
        QuestionnaireState::Cancelled => rsx! {
            div { class: "flex flex-col gap-1 text-xs",
                p { class: "text-muted-foreground", {t("chat.questionPanel.thisQuestionSetWasCancelled")} }
                ul { class: "list-disc pl-4",
                    for q in questions.iter() {
                        li { key: "{q.id}", "{q.question}" }
                    }
                }
            }
        },
        QuestionnaireState::Answered => {
            let answers = answers.clone().unwrap_or_default();
            rsx! {
                fieldset { aria_label: t("chat.questionPanel.questionsAndAnswers"), class: "min-w-0",
                    dl { class: "flex flex-col gap-1.5 text-xs",
                        for q in questions.iter() {
                            div { key: "{q.id}",
                                dt { class: "text-muted-foreground", {question_title(q)} }
                                dd { class: "font-medium", {answer_text(answers.iter().find(|a| a.id == q.id))} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The text box's label: "Your answer" when there are no choices, else
/// the box for an answer other than the choices.
fn free_text_label(question: &Question) -> String {
    if question.options.is_empty() {
        t("aiElements.questionnaire.yourAnswer")
    } else {
        t("chat.questionPanel.otherAnswer")
    }
}

/// What was answered to one question, or "Skipped".
pub fn answer_text(answer: Option<&QuestionAnswer>) -> String {
    let parts: Vec<String> = answer
        .map(|a| a.selected.iter().cloned().chain(a.custom.clone()).collect())
        .unwrap_or_default();
    if parts.is_empty() {
        t("chat.questionPanel.skipped")
    } else {
        parts.join(", ")
    }
}

#[component]
fn QuestionForm(questions: Vec<Question>, onsubmit: EventHandler<Vec<QuestionAnswer>>) -> Element {
    let mut selected = use_signal(BTreeMap::<String, BTreeSet<String>>::new);
    let mut custom = use_signal(BTreeMap::<String, String>::new);
    let all = questions.clone();
    let skip = questions.clone();
    rsx! {
        section {
            aria_label: t("chat.questionPanel.questions"),
            class: "flex flex-col gap-3 rounded-md border border-amber-500/40 bg-amber-500/5 p-2",
            for q in questions.iter().cloned() {
                fieldset { key: "{q.id}", aria_label: question_title(&q), class: "flex flex-col gap-2",
                    legend { class: "text-xs",
                        if let Some(header) = q.header.clone().filter(|h| !h.is_empty()) {
                            span { class: "mr-1 font-semibold", "{header}" }
                        }
                        span { class: "font-medium", "{q.question}" }
                    }
                    for option in q.options.iter().cloned() {
                        label { key: "{option.label}", class: "flex items-start gap-2 text-xs",
                            input {
                                r#type: if q.multi_select { "checkbox" } else { "radio" },
                                name: "{q.id}",
                                class: "mt-0.5",
                                checked: selected.read().get(&q.id).is_some_and(|s| s.contains(&option.label)),
                                onchange: {
                                    let id = q.id.clone();
                                    let label = option.label.clone();
                                    let multi = q.multi_select;
                                    move |event: FormEvent| {
                                        let on = event.checked();
                                        let mut all = selected.write();
                                        let picks = all.entry(id.clone()).or_default();
                                        if !multi {
                                            picks.clear();
                                        }
                                        if on {
                                            picks.insert(label.clone());
                                        } else {
                                            picks.remove(&label);
                                        }
                                    }
                                },
                            }
                            span { class: "flex flex-col",
                                span { class: "font-medium", "{option.label}" }
                                if let Some(description) = option.description.clone() {
                                    span { class: "text-muted-foreground", "{description}" }
                                }
                            }
                        }
                    }
                    textarea {
                        aria_label: free_text_label(&q),
                        placeholder: free_text_label(&q),
                        rows: 1,
                        class: "min-h-8 rounded-md border bg-background px-2 py-1 text-xs",
                        value: custom.read().get(&q.id).cloned().unwrap_or_default(),
                        oninput: {
                            let id = q.id.clone();
                            move |event: FormEvent| {
                                custom.write().insert(id.clone(), event.value());
                            }
                        },
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                button {
                    r#type: "button",
                    class: PRIMARY,
                    onclick: move |_| onsubmit.call(collect_answers(&all, &selected.peek(), &custom.peek())),
                    {t("chat.questionPanel.submitAnswers")}
                }
                button {
                    r#type: "button",
                    class: GHOST,
                    onclick: move |_| {
                        onsubmit
                            .call(
                                skip
                                    .iter()
                                    .map(|q| QuestionAnswer {
                                        id: q.id.clone(),
                                        selected: Vec::new(),
                                        custom: None,
                                    })
                                    .collect(),
                            )
                    },
                    {t("chat.questionPanel.skip")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::QuestionOption;

    fn question(id: &str, options: &[&str]) -> Question {
        Question {
            id: id.into(),
            question: format!("Question {id}?"),
            header: None,
            options: options
                .iter()
                .map(|label| QuestionOption {
                    label: (*label).into(),
                    description: None,
                })
                .collect(),
            multi_select: false,
        }
    }

    fn render(state: QuestionnaireState, answers: Option<Vec<QuestionAnswer>>) -> String {
        let mut dom = VirtualDom::new_with_props(
            move |(state, answers): (QuestionnaireState, Option<Vec<QuestionAnswer>>)| {
                let questions = vec![question("a", &["Yes", "No"]), question("b", &[])];
                rsx! {
                    Questionnaire {
                        questions,
                        state,
                        answers,
                        onsubmit: EventHandler::new(|_: Vec<QuestionAnswer>| {}),
                    }
                }
            },
            (state, answers),
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn choices_render_as_radios_and_a_question_without_choices_as_a_text_answer() {
        let html = render(QuestionnaireState::Open, None);
        assert!(html.contains(r#"type="radio""#), "{html}");
        assert!(
            html.contains(&t("aiElements.questionnaire.yourAnswer")),
            "{html}"
        );
        assert!(
            html.contains(&t("chat.questionPanel.otherAnswer")),
            "{html}"
        );
    }

    #[test]
    fn answers_show_the_picks_and_the_typed_text() {
        let answers = vec![
            QuestionAnswer {
                id: "a".into(),
                selected: vec!["Yes".into()],
                custom: None,
            },
            QuestionAnswer {
                id: "b".into(),
                selected: vec![],
                custom: Some("Tuesday".into()),
            },
        ];
        let html = render(QuestionnaireState::Answered, Some(answers));
        assert!(html.contains("Yes") && html.contains("Tuesday"), "{html}");
        assert!(!html.contains("textarea"), "{html}");
    }
}
