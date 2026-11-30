//! Private Copilot command routing. This module has no network or send capability.
//! The composer must dispatch only ChatText to WhatsApp; Private and Rejected
//! are handled locally by the UI. A double slash escapes a literal slash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command { Ask, Summary, Reply, Rewrite, Translate, Recall, Help }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerIntent<'a> {
    ChatText(&'a str),
    Private { command: Command, arguments: &'a str },
    Rejected,
}
pub fn parse(input: &str) -> ComposerIntent<'_> {
    let candidate = input.trim_start();
    if candidate.starts_with("//") {
        return ComposerIntent::ChatText(&candidate[1..]);
    }
    let Some(rest) = candidate.strip_prefix('/') else {
        return ComposerIntent::ChatText(input);
    };
    let split = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let name = &rest[..split];
    let arguments = rest[split..].trim();
    let command = match name {
        "ask" => Command::Ask,
        "summary" => Command::Summary,
        "reply" => Command::Reply,
        "rewrite" => Command::Rewrite,
        "translate" => Command::Translate,
        "recall" => Command::Recall,
        "help" => Command::Help,
        _ => return ComposerIntent::Rejected,
    };
    if matches!(command, Command::Ask | Command::Translate | Command::Recall) && arguments.is_empty() {
        return ComposerIntent::Rejected;
    }
    ComposerIntent::Private { command, arguments }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn regular_message() { assert_eq!(parse("ciao /ask"), ComposerIntent::ChatText("ciao /ask")); }
    #[test] fn private_summary() { assert_eq!(parse("/summary"), ComposerIntent::Private { command: Command::Summary, arguments: "" }); }
    #[test] fn private_question() { assert_eq!(parse("  /ask   quando ci vediamo?"), ComposerIntent::Private { command: Command::Ask, arguments: "quando ci vediamo?" }); }
    #[test] fn unknown_never_falls_through() { assert_eq!(parse("/unknown"), ComposerIntent::Rejected); }
    #[test] fn bare_slash_never_falls_through() { assert_eq!(parse("/"), ComposerIntent::Rejected); }
    #[test] fn missing_query() { assert_eq!(parse("/ask   "), ComposerIntent::Rejected); }
    #[test] fn explicit_escape() { assert_eq!(parse("//ask ciao"), ComposerIntent::ChatText("/ask ciao")); }
    #[test] fn unicode_arguments() { assert_eq!(parse("/ask perché?"), ComposerIntent::Private { command: Command::Ask, arguments: "perché?" }); }
    #[test] fn no_partial_match() { assert_eq!(parse("/summaryx"), ComposerIntent::Rejected); }
}
