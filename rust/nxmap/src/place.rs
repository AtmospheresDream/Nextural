use crate::check::{Problem, Weight};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub list: &'static str,
    pub index: Option<usize>,
    pub part: Option<(&'static str, usize)>,
}

pub(crate) const NAMES: [&str; 24] = [
    "plan",
    "start",
    "exit",
    "sky",
    "rooms",
    "pits",
    "tunnels",
    "corridors",
    "doors",
    "windows",
    "stairs",
    "ramps",
    "walls",
    "blocks",
    "pillars",
    "hulls",
    "props",
    "trims",
    "surfaces",
    "lights",
    "actors",
    "movers",
    "triggers",
    "pictures",
];

impl Place {
    pub const PLAN: Self = Self::whole("plan");

    pub const fn whole(list: &'static str) -> Self {
        Self {
            list,
            index: None,
            part: None,
        }
    }

    pub const fn row(list: &'static str, index: usize) -> Self {
        Self {
            list,
            index: Some(index),
            part: None,
        }
    }

    pub fn pointer(&self) -> String {
        if *self == Self::PLAN {
            return String::new();
        }
        let index = self.index.map_or(String::new(), |i| format!("/{i}"));
        let part = self
            .part
            .map_or(String::new(), |(list, i)| format!("/parts/{list}/{i}"));
        format!("/{}{index}{part}", self.list)
    }

    pub(crate) fn fault(self, key: &str, message: String) -> Problem {
        Problem {
            weight: Weight::Error,
            code: "plan",
            message,
            at: None,
            place: Some(self),
            key: key.to_owned(),
        }
    }

    pub(crate) fn wrong<T>(self, key: &str, what: impl Display) -> Result<T> {
        Err(self.fault(key, format!("{self}: {what}")).into())
    }
}

impl Display for Place {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.list)?;
        if let Some(i) = self.index {
            write!(f, "[{i}]")?;
        }
        if let Some((list, i)) = self.part {
            write!(f, ".parts.{list}[{i}]")?;
        }
        Ok(())
    }
}

impl FromStr for Place {
    type Err = String;

    fn from_str(text: &str) -> std::result::Result<Self, String> {
        let name = |text: &str| NAMES.iter().find(|n| **n == text).copied();
        let row = |text: &str| {
            let (list, index) = text.strip_suffix(']')?.split_once('[')?;
            Some((name(list)?, index.parse().ok()?))
        };
        let read = || match text.split_once(".parts.") {
            Some((mover, part)) => {
                let (list, index) = row(mover)?;
                Some(Self {
                    part: Some(row(part)?),
                    ..Self::row(list, index)
                })
            }
            None => match row(text) {
                Some((list, index)) => Some(Self::row(list, index)),
                None => name(text).map(Self::whole),
            },
        };
        read().ok_or_else(|| format!("`{text}` is not a place in a plan, such as blocks[3]"))
    }
}

pub(crate) fn joined(inner: &str, key: &str) -> String {
    if inner.is_empty() || key.is_empty() {
        format!("{inner}{key}")
    } else {
        format!("{inner}.{key}")
    }
}

pub(crate) type Result<T> = std::result::Result<T, Faults>;

const TOLD_MAX: usize = 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Faults(pub Vec<Problem>);

impl Faults {
    pub fn keep<T>(&mut self, result: Result<T>) -> Option<T> {
        result.map_err(|faults| self.0.extend(faults.0)).ok()
    }

    pub fn told(self) -> Result<()> {
        if self.0.is_empty() { Ok(()) } else { Err(self) }
    }
}

impl From<Problem> for Faults {
    fn from(fault: Problem) -> Self {
        Self(vec![fault])
    }
}

impl From<Faults> for String {
    fn from(faults: Faults) -> Self {
        faults.to_string()
    }
}

impl Display for Faults {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        for (i, fault) in self.0.iter().take(TOLD_MAX).enumerate() {
            f.write_str(if i > 0 { "\n" } else { "" })?;
            f.write_str(&fault.message)?;
        }
        match self.0.len().saturating_sub(TOLD_MAX) {
            0 => Ok(()),
            more => write!(f, "\nand {more} more like these"),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_back_from_its_words() {
        for (words, pointer) in [
            ("plan", ""),
            ("start", "/start"),
            ("blocks[3]", "/blocks/3"),
            ("movers[0].parts.blocks[1]", "/movers/0/parts/blocks/1"),
        ] {
            let place: Place = words.parse().unwrap();
            assert_eq!(place.to_string(), words);
            assert_eq!(place.pointer(), pointer);
        }
        for words in ["", "blocks[", "blocks[x]", "bricks[1]", "blocks[1].at"] {
            assert!(words.parse::<Place>().is_err(), "{words}");
        }
    }

    #[test]
    fn many_faults_are_all_kept_and_twenty_are_told() {
        let mut faults = Faults::default();
        for i in 0..30 {
            faults.keep::<()>(Place::row("lights", i).wrong("at", "is wrong"));
        }
        assert_eq!(faults.0.len(), 30);
        let text = String::from(faults);
        assert_eq!(text.lines().count(), 21);
        assert!(text.ends_with("and 10 more like these"), "{text}");
    }
}
