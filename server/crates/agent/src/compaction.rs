//! Compacting a session: summarising its conversation so later requests send
//! less (PRD §6.1 Context management). These helpers build the summary
//! request and the conversation that replaces the summarised part; the agent
//! decides when to compact and runs the request.

use crate::model::{ChatMessage, ContentBlock, Role};

/// Instructions for the summary request.
pub const SYSTEM: &str = "You summarise a conversation between a user and a coding agent so \
     that the agent can carry on the work without the full conversation. Write concise notes \
     that keep: what the user asked for and still wants, decisions made and why, files read, \
     created or changed and what changed, commands run and what they showed, errors and how \
     they were resolved, what is done, what is still open and the next steps, and any detail \
     the user would expect the agent to remember. Do not invent anything. Reply with the notes \
     only.";

/// What the conversation is replaced by starts with this.
pub const SUMMARY_HEADING: &str =
    "This session was compacted: the earlier conversation is summarised below.";

/// The assistant's reply to the summary, so the conversation keeps
/// alternating between the user and the assistant.
pub const ACKNOWLEDGEMENT: &str =
    "Understood. I have the summary of our earlier conversation and will continue from it.";

/// Sent after a summary that took in the running turn too, so the model
/// carries on with it.
pub const CONTINUE: &str = "Continue with the task described in the summary, from where it \
     stopped. Do not repeat work that is already done.";

/// Longest tool input and result kept in the transcript, in characters.
const MAX_INPUT_CHARS: usize = 1_000;
const MAX_RESULT_CHARS: usize = 2_000;

/// Prompt tokens at which a session is compacted: 85% of the context
/// window, which leaves room for the reply.
pub fn limit(window: u64) -> u64 {
    window / 100 * 85 + window % 100 * 85 / 100
}

/// About what one image costs, in tokens: providers scale a large image
/// down to about a megapixel, which comes to some 1,600 tokens.
pub const IMAGE_TOKENS: u64 = 1_600;

/// A rough token count for `messages`: about four characters a token, and
/// [`IMAGE_TOKENS`] an image, whose base64 data says nothing of its cost.
pub fn estimate_tokens(messages: &[ChatMessage]) -> u64 {
    let totals = messages
        .iter()
        .map(|m| {
            let images = m
                .content
                .iter()
                .filter(|block| matches!(block, ContentBlock::Image { .. }))
                .count();
            let chars = if images == 0 {
                serde_json::to_string(m).map_or(0, |s| s.len())
            } else {
                let rest: Vec<_> = m
                    .content
                    .iter()
                    .filter(|block| !matches!(block, ContentBlock::Image { .. }))
                    .collect();
                serde_json::to_string(&rest).map_or(0, |s| s.len())
            };
            (chars, images as u64 * IMAGE_TOKENS)
        })
        .fold((0u64, 0u64), |(chars, tokens), (more, images)| {
            (chars + more as u64, tokens + images)
        });
    let (chars, images) = totals;
    chars / 4 + images
}

/// Whether a failed request's message says the prompt did not fit the
/// model's context window, as providers word it.
pub fn is_overflow(message: &str) -> bool {
    let message = message.to_lowercase();
    [
        "prompt is too long",
        "context_length_exceeded",
        "context length",
        "context window",
        "maximum context",
        "input is too long",
        "too many input tokens",
    ]
    .iter()
    .any(|pattern| message.contains(pattern))
}

/// `text` cut to at most `max` characters, saying how much was left out.
fn clip(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}… [{} more characters]", count - max)
}

/// The conversation as plain text for the summary request: each message's
/// text, tool calls and results, with long inputs and results clipped and
/// reasoning left out. With `max_chars`, a longer transcript keeps its
/// start (which holds any earlier summary) and its end.
pub fn transcript(messages: &[ChatMessage], max_chars: Option<usize>) -> String {
    let mut out = String::new();
    for message in messages {
        let parts: Vec<String> = message
            .content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } if !text.trim().is_empty() => Some(text.clone()),
                ContentBlock::ToolUse { name, input, .. } => Some(format!(
                    "[Called {name}: {}]",
                    clip(&input.to_string(), MAX_INPUT_CHARS)
                )),
                ContentBlock::ToolResult {
                    content, is_error, ..
                } => Some(format!(
                    "[{}: {}]",
                    if *is_error {
                        "Tool error"
                    } else {
                        "Tool result"
                    },
                    clip(content, MAX_RESULT_CHARS)
                )),
                // The summary request carries no images; the line naming
                // each one stays as text.
                ContentBlock::Image { .. } => Some("[Image]".to_string()),
                _ => None,
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        let who = match message.role {
            Role::User => "User",
            Role::Assistant => "Agent",
        };
        out.push_str(&format!("## {who}\n{}\n\n", parts.join("\n")));
    }
    match max_chars {
        Some(max) if out.chars().count() > max => {
            let head = max / 4;
            let tail = max - head;
            let start: String = out.chars().take(head).collect();
            let skip = out.chars().count() - tail;
            let end: String = out.chars().skip(skip).collect();
            format!("{start}\n\n[… part of the conversation left out …]\n\n{end}")
        }
        _ => out,
    }
}

/// The user message of the summary request.
pub fn request_text(transcript: &str) -> String {
    format!("Summarise this conversation so far.\n\n<conversation>\n{transcript}</conversation>")
}

/// The conversation that replaces a summarised one: the summary, then the
/// assistant's acknowledgement.
pub fn summary_history(summary: &str) -> Vec<ChatMessage> {
    vec![
        ChatMessage::user_text(format!("{SUMMARY_HEADING}\n\n{summary}")),
        ChatMessage::assistant_text(ACKNOWLEDGEMENT),
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_limit_leaves_room_for_the_reply() {
        assert_eq!(limit(200_000), 170_000);
        assert_eq!(limit(1_000), 850);
        assert_eq!(limit(u64::MAX), u64::MAX / 100 * 85 + 15 * 85 / 100);
    }

    #[test]
    fn overflow_errors_are_recognised_as_providers_word_them() {
        assert!(is_overflow(
            "model API returned 400: prompt is too long: 210000 tokens > 200000 maximum"
        ));
        assert!(is_overflow(
            "model API returned 400: This model's maximum context length is 128000 tokens"
        ));
        assert!(is_overflow("context_length_exceeded"));
        assert!(!is_overflow("model API returned 429: rate limit reached"));
        assert!(!is_overflow("model API returned 401: invalid key"));
    }

    #[test]
    fn the_transcript_holds_text_calls_and_clipped_results() {
        let messages = [
            ChatMessage::user_text("Fix the build"),
            ChatMessage::assistant(vec![
                ContentBlock::Thinking {
                    thinking: "secret".into(),
                    signature: "s".into(),
                },
                ContentBlock::ToolUse {
                    id: "t1".into(),
                    name: "read".into(),
                    input: json!({ "file_path": "src/main.rs" }),
                },
            ]),
            ChatMessage::user(vec![ContentBlock::ToolResult {
                tool_use_id: "t1".into(),
                content: "x".repeat(MAX_RESULT_CHARS + 5),
                is_error: false,
            }]),
        ];
        let text = transcript(&messages, None);
        assert!(text.starts_with("## User\nFix the build\n\n## Agent\n[Called read: "));
        assert!(text.contains("src/main.rs"));
        assert!(!text.contains("secret"));
        assert!(text.contains("… [5 more characters]]"));
    }

    #[test]
    fn images_show_as_a_placeholder_and_count_as_a_fixed_cost() {
        let image = ContentBlock::Image {
            source: crate::model::ImageSource::Base64 {
                media_type: "image/png".into(),
                data: "A".repeat(400_000),
            },
        };
        let messages = [ChatMessage::user(vec![
            ContentBlock::Text {
                text: "[Attached image: mockup.png]".into(),
            },
            image,
            ContentBlock::Text {
                text: "Make it look like this".into(),
            },
        ])];
        let text = transcript(&messages, None);
        assert_eq!(
            text,
            "## User\n[Attached image: mockup.png]\n[Image]\nMake it look like this\n\n"
        );
        let tokens = estimate_tokens(&messages);
        assert!(
            tokens > IMAGE_TOKENS && tokens < IMAGE_TOKENS + 100,
            "{tokens}"
        );
    }

    #[test]
    fn a_long_transcript_keeps_its_start_and_end() {
        let messages = [
            ChatMessage::user_text(format!("FIRST {}", "a".repeat(500))),
            ChatMessage::assistant_text("b".repeat(5_000)),
            ChatMessage::user_text(format!("{} LAST", "c".repeat(500))),
        ];
        let text = transcript(&messages, Some(400));
        assert!(text.contains("FIRST"));
        assert!(text.contains("LAST"));
        assert!(text.contains("left out"));
        assert!(text.chars().count() < 500);
    }

    #[test]
    fn the_summary_replaces_the_conversation_as_a_user_and_assistant_pair() {
        let history = summary_history("Notes");
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].role, Role::User);
        assert_eq!(history[1].role, Role::Assistant);
        assert_eq!(
            history[0].content,
            vec![ContentBlock::Text {
                text: format!("{SUMMARY_HEADING}\n\nNotes")
            }]
        );
    }
}
