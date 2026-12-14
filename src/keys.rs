//! Parsing and matching of configured key bindings.

use std::fmt::{self, Write as _};
use std::str::FromStr;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use thiserror::Error;

/// A key binding written in the config file, such as `1`, `space`, or `ctrl-g`.
///
/// Specs are normalized to lowercase while parsing, and matching ignores the
/// shift modifier, so `a` fires on both `a` and `A`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpec {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

/// Errors produced while parsing a key spec.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum KeySpecError {
    #[error("empty key")]
    Empty,
    #[error("missing key after the modifier prefix in {0:?}")]
    MissingKey(String),
    #[error(
        "unknown key {0:?}; expected a single character or a name such as space, tab, enter, esc, up, or f1"
    )]
    Unknown(String),
}

impl KeySpec {
    /// Whether `event` presses this binding.
    ///
    /// The shift modifier is ignored, and letters match regardless of case.
    pub fn matches(&self, event: KeyEvent) -> bool {
        if event.modifiers - KeyModifiers::SHIFT != self.modifiers {
            return false;
        }

        match (self.code, event.code) {
            (KeyCode::Char(expected), KeyCode::Char(actual)) => {
                expected.eq_ignore_ascii_case(&actual)
            }
            (expected, actual) => expected == actual,
        }
    }
}

impl FromStr for KeySpec {
    type Err = KeySpecError;

    fn from_str(spec: &str) -> Result<Self, Self::Err> {
        let normalized = spec.trim().to_lowercase();
        let mut modifiers = KeyModifiers::NONE;
        let mut body = normalized.as_str();

        loop {
            if let Some(rest) = body.strip_prefix("ctrl-") {
                modifiers |= KeyModifiers::CONTROL;
                body = rest;
            } else if let Some(rest) = body.strip_prefix("alt-") {
                modifiers |= KeyModifiers::ALT;
                body = rest;
            } else {
                break;
            }
        }

        let code = parse_code(body, spec)?;

        Ok(Self { code, modifiers })
    }
}

impl fmt::Display for KeySpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            formatter.write_str("ctrl-")?;
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            formatter.write_str("alt-")?;
        }

        match self.code {
            KeyCode::Char(' ') => formatter.write_str("space"),
            KeyCode::Char(code) => formatter.write_char(code),
            KeyCode::Enter => formatter.write_str("enter"),
            KeyCode::Esc => formatter.write_str("esc"),
            KeyCode::Tab => formatter.write_str("tab"),
            KeyCode::Backspace => formatter.write_str("backspace"),
            KeyCode::Delete => formatter.write_str("delete"),
            KeyCode::Insert => formatter.write_str("insert"),
            KeyCode::Home => formatter.write_str("home"),
            KeyCode::End => formatter.write_str("end"),
            KeyCode::PageUp => formatter.write_str("pageup"),
            KeyCode::PageDown => formatter.write_str("pagedown"),
            KeyCode::Up => formatter.write_str("up"),
            KeyCode::Down => formatter.write_str("down"),
            KeyCode::Left => formatter.write_str("left"),
            KeyCode::Right => formatter.write_str("right"),
            KeyCode::F(number) => write!(formatter, "f{number}"),
            code => write!(formatter, "{code:?}"),
        }
    }
}

fn parse_code(body: &str, spec: &str) -> Result<KeyCode, KeySpecError> {
    if body.is_empty() {
        return Err(if spec.trim().is_empty() {
            KeySpecError::Empty
        } else {
            KeySpecError::MissingKey(spec.to_string())
        });
    }

    if let Some(code) = named_key(body) {
        return Ok(code);
    }

    let mut characters = body.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) if !character.is_control() => Ok(KeyCode::Char(character)),
        _ => Err(KeySpecError::Unknown(spec.to_string())),
    }
}

fn named_key(body: &str) -> Option<KeyCode> {
    let code = match body {
        "space" => KeyCode::Char(' '),
        "tab" => KeyCode::Tab,
        "enter" => KeyCode::Enter,
        "esc" => KeyCode::Esc,
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        "insert" => KeyCode::Insert,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        _ => {
            let number = body.strip_prefix('f')?.parse::<u8>().ok()?;
            (1..=12).contains(&number).then_some(KeyCode::F(number))?
        }
    };

    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(spec: &str) -> KeySpec {
        spec.parse().expect("valid spec")
    }

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn parses_plain_characters() {
        assert_eq!(
            parse("1"),
            KeySpec {
                code: KeyCode::Char('1'),
                modifiers: KeyModifiers::NONE,
            }
        );
        assert_eq!(parse(" F "), parse("f"));
    }

    #[test]
    fn parses_named_keys_and_modifiers() {
        assert_eq!(
            parse("space"),
            KeySpec {
                code: KeyCode::Char(' '),
                modifiers: KeyModifiers::NONE,
            }
        );
        assert_eq!(
            parse("Enter"),
            KeySpec {
                code: KeyCode::Enter,
                modifiers: KeyModifiers::NONE,
            }
        );
        assert_eq!(
            parse("ctrl-g"),
            KeySpec {
                code: KeyCode::Char('g'),
                modifiers: KeyModifiers::CONTROL,
            }
        );
        assert_eq!(
            parse("alt-enter"),
            KeySpec {
                code: KeyCode::Enter,
                modifiers: KeyModifiers::ALT,
            }
        );
        assert_eq!(
            parse("ctrl-alt-f12"),
            KeySpec {
                code: KeyCode::F(12),
                modifiers: KeyModifiers::CONTROL | KeyModifiers::ALT,
            }
        );
    }

    #[test]
    fn rejects_bad_specs() {
        assert_eq!("".parse::<KeySpec>(), Err(KeySpecError::Empty));
        assert_eq!("   ".parse::<KeySpec>(), Err(KeySpecError::Empty));
        assert_eq!(
            "ctrl-".parse::<KeySpec>(),
            Err(KeySpecError::MissingKey("ctrl-".to_string()))
        );
        assert_eq!(
            "ab".parse::<KeySpec>(),
            Err(KeySpecError::Unknown("ab".to_string()))
        );
        assert_eq!(
            "nope".parse::<KeySpec>(),
            Err(KeySpecError::Unknown("nope".to_string()))
        );
        assert_eq!(
            "f0".parse::<KeySpec>(),
            Err(KeySpecError::Unknown("f0".to_string()))
        );
        assert_eq!(
            "\u{1}".parse::<KeySpec>(),
            Err(KeySpecError::Unknown("\u{1}".to_string()))
        );
    }

    #[test]
    fn ignores_the_shift_modifier_when_matching() {
        let binding = parse("a");

        assert!(binding.matches(press(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert!(binding.matches(press(KeyCode::Char('a'), KeyModifiers::SHIFT)));
        assert!(binding.matches(press(KeyCode::Char('A'), KeyModifiers::SHIFT)));
    }

    #[test]
    fn requires_modifiers_to_match() {
        let binding = parse("ctrl-f");

        assert!(binding.matches(press(KeyCode::Char('f'), KeyModifiers::CONTROL)));
        assert!(!binding.matches(press(KeyCode::Char('f'), KeyModifiers::NONE)));
        assert!(!binding.matches(press(KeyCode::Char('f'), KeyModifiers::ALT)));
    }

    #[test]
    fn displays_as_the_parsed_spec() {
        assert_eq!(parse("1").to_string(), "1");
        assert_eq!(parse("space").to_string(), "space");
        assert_eq!(parse("ctrl-alt-esc").to_string(), "ctrl-alt-esc");
        assert_eq!(parse("f12").to_string(), "f12");
    }
}
