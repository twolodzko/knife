use unescaper::unescape;

pub enum Split {
    Chars,
    Spaces,
    Delim(String),
}

impl From<Option<String>> for Split {
    fn from(value: Option<String>) -> Self {
        use Split::*;
        match value {
            Some(s) if s.is_empty() => Chars,
            Some(s) => Delim(unescape(&s).unwrap_or(s)),
            None => Spaces,
        }
    }
}

impl std::fmt::Display for Split {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Split::*;
        match self {
            Chars => write!(f, ""),
            Spaces => write!(f, " "),
            Delim(s) => s.fmt(f),
        }
    }
}
