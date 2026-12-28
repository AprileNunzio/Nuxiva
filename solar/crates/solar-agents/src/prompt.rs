#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    System,
    User,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub trust: Trust,
    pub text: String,
}

pub const MAX_OBSERVATION: usize = 8192;
const OPEN: &str = "<tool_output>";
const CLOSE: &str = "</tool_output>";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prompt {
    pub segments: Vec<Segment>,
}

fn clean(text: &str) -> String {
    let filtered: String = text
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .filter(|c| !matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'))
        .take(MAX_OBSERVATION)
        .collect();
    filtered
        .replace(CLOSE, "[/tool_output]")
        .replace(OPEN, "[tool_output]")
}

impl Prompt {
    pub fn push_system(&mut self, text: &str) {
        self.segments.push(Segment {
            trust: Trust::System,
            text: text.to_owned(),
        });
    }

    pub fn push_user(&mut self, text: &str) {
        self.segments.push(Segment {
            trust: Trust::User,
            text: clean(text),
        });
    }

    pub fn push_tool(&mut self, text: &str) {
        self.segments.push(Segment {
            trust: Trust::Tool,
            text: clean(text),
        });
    }

    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        for segment in &self.segments {
            match segment.trust {
                Trust::System => out.push_str(&segment.text),
                Trust::User => {
                    out.push_str("\n[user]\n");
                    out.push_str(&segment.text);
                }
                Trust::Tool => {
                    out.push('\n');
                    out.push_str(OPEN);
                    out.push('\n');
                    out.push_str(&segment.text);
                    out.push('\n');
                    out.push_str(CLOSE);
                }
            }
        }
        out
    }
}
