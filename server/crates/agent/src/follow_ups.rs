//! Suggested follow-up questions after a chat's answer (PRD 2.0 §7, issue
//! #471).

use crate::model::{ChatMessage, ContentBlock, Role};

/// The most questions suggested after one answer.
pub const MAX: usize = 3;
/// The longest question kept, in characters.
const MAX_QUESTION: usize = 160;
/// The most characters of the question and of the answer sent.
const MAX_PART: usize = 4_000;

pub const SYSTEM: &str = "You suggest follow-up questions. Given a user's question and the \
answer they got, write up to three short questions the user might ask next, one per line, \
in the user's language. Write only the questions: no numbering, no other text. If nothing \
useful follows, write nothing.";

fn text_of(message: &ChatMessage) -> String {
    message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The last question the user typed and the answer's text that followed
/// it; `None` when the history doesn't end with a written answer.
pub fn last_exchange(history: &[ChatMessage]) -> Option<(String, String)> {
    let answer = history
        .iter()
        .rev()
        .take_while(|m| m.role != Role::User || text_of(m).trim().is_empty())
        .filter(|m| m.role == Role::Assistant)
        .map(text_of)
        .find(|text| !text.trim().is_empty())?;
    let question = history
        .iter()
        .rev()
        .filter(|m| m.role == Role::User)
        .map(text_of)
        .find(|text| !text.trim().is_empty())?;
    Some((question, answer))
}

/// What the model is asked.
pub fn request_text(question: &str, answer: &str) -> String {
    format!(
        "Question:\n{}\n\nAnswer:\n{}",
        clip(question.trim(), MAX_PART),
        clip(answer.trim(), MAX_PART)
    )
}

/// The questions in the model's reply, at most [`MAX`], without list
/// markers, each once.
pub fn parse(reply: &str) -> Vec<String> {
    let mut questions: Vec<String> = Vec::new();
    for line in reply.lines() {
        let line = line
            .trim()
            .trim_start_matches(|c: char| {
                c.is_ascii_digit() || matches!(c, '-' | '*' | '•' | '.' | ')' | ' ')
            })
            .trim()
            .trim_matches('"');
        if line.is_empty() || line.chars().count() > MAX_QUESTION {
            continue;
        }
        if !questions.iter().any(|q| q.eq_ignore_ascii_case(line)) {
            questions.push(line.to_owned());
        }
        if questions.len() == MAX {
            break;
        }
    }
    questions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reply_becomes_three_clean_questions() {
        let reply = "1. How fast is it?\n- How fast is it?\n\n* What does it cost?\n\"Is there a free tier?\"\nOne more?";
        assert_eq!(
            parse(reply),
            [
                "How fast is it?",
                "What does it cost?",
                "Is there a free tier?"
            ]
        );
        assert!(parse("  \n").is_empty());
        assert!(parse(&"x".repeat(200)).is_empty());
    }

    #[test]
    fn the_last_exchange_skips_tool_steps() {
        let history = vec![
            ChatMessage::user_text("old"),
            ChatMessage::assistant_text("old answer"),
            ChatMessage::user_text("What is SearXNG?"),
            ChatMessage::assistant(vec![]),
            ChatMessage::user(vec![]),
            ChatMessage::assistant_text("A private metasearch engine."),
        ];
        assert_eq!(
            last_exchange(&history),
            Some((
                "What is SearXNG?".to_owned(),
                "A private metasearch engine.".to_owned()
            ))
        );
        assert_eq!(last_exchange(&[ChatMessage::user_text("hi")]), None);
    }
}
