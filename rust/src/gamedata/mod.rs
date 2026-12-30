#[cfg(not(target_family = "wasm"))]
mod ffi;
mod numbers;
mod v1;

use core::ffi::CStr;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fmt::Write;

const ROWS_MAX: usize = 4096;
const MODS_MAX: usize = 1024;
const FILES_MAX: usize = 16;
pub const FILE_MAX: usize = 256 * 1024;
const LINES_MAX: usize = 10000;
const GUESSES_MAX: usize = 100;
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int,
    Float,
    Bool,
    Drops,
}

impl Kind {
    fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Int),
            1 => Some(Self::Float),
            2 => Some(Self::Bool),
            3 => Some(Self::Drops),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Int => "i32",
            Self::Float => "f32",
            Self::Bool => "bool",
            Self::Drops => "drops",
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DropItem {
    item: [u8; 49],
    chance: f64,
}
impl Default for DropItem {
    fn default() -> Self {
        Self {
            item: [0; 49],
            chance: 0.0,
        }
    }
}
impl DropItem {
    fn name(&self) -> Option<&str> {
        CStr::from_bytes_until_nul(&self.item).ok()?.to_str().ok()
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Value {
    number: f64,
    drop_count: usize,
    drops: [DropItem; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    hook: u32,
    kind: i32,
    value: Value,
    changed: i32,
}

fn ident(s: &str, section: bool) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || (section && c == b'.'))
}

struct Row<'a> {
    section: &'a str,
    key: &'a str,
    kind: Kind,
    min: f64,
    max: f64,
    vanilla: Value,
    hook: u32,
}

impl Row<'_> {
    fn accepts(&self, v: &Value) -> bool {
        if self.kind == Kind::Drops {
            return self.min <= v.drop_count as f64
                && v.drop_count as f64 <= self.max
                && v.drops.get(..v.drop_count).is_some_and(|drops| {
                    drops.iter().all(|d| {
                        d.name().is_some_and(|s| ident(s, false)) && (0.0..=1.0).contains(&d.chance)
                    })
                });
        }
        (self.min..=self.max).contains(&v.number)
            && match self.kind {
                Kind::Int => v.number.trunc() == v.number,
                Kind::Bool => matches!(v.number, 0.0 | 1.0),
                Kind::Float => true,
                _ => false,
            }
    }

    fn valid(&self) -> bool {
        let bounds = match self.kind {
            Kind::Int => {
                self.min >= f64::from(i32::MIN)
                    && self.max <= f64::from(i32::MAX)
                    && self.min.trunc() == self.min
                    && self.max.trunc() == self.max
            }
            Kind::Float => self.min >= f64::from(f32::MIN) && self.max <= f64::from(f32::MAX),
            Kind::Bool => self.min == 0.0 && self.max == 1.0,
            Kind::Drops => {
                self.min >= 0.0
                    && self.max <= 8.0
                    && self.min.trunc() == self.min
                    && self.max.trunc() == self.max
            }
        };
        bounds
            && self.min.is_finite()
            && self.max.is_finite()
            && self.min <= self.max
            && ident(self.section, true)
            && ident(self.key, false)
            && self.accepts(&self.vanilla)
    }
}

type Index<'a> = BTreeMap<&'a str, BTreeMap<&'a str, usize>>;

fn schema<'a>(rows: &[Row<'a>]) -> Option<Index<'a>> {
    if rows.len() > ROWS_MAX {
        return None;
    }
    let mut index = Index::new();
    let mut hooks = BTreeSet::new();
    for (i, row) in rows.iter().enumerate() {
        if !row.valid()
            || !hooks.insert(row.hook)
            || index
                .entry(row.section)
                .or_default()
                .insert(row.key, i)
                .is_some()
        {
            return None;
        }
    }
    Some(index)
}

fn write_schema(
    rows: &[Row<'_>],
    mut number: impl FnMut(f64) -> Option<String>,
    mut emit: impl FnMut(&str) -> Option<()>,
) -> Option<()> {
    schema(rows)?;
    emit("# section.key type min max default\n")?;
    for row in rows {
        let kind = row.kind.name();
        let mut line = format!(
            "{}.{} {kind} {} {} ",
            row.section,
            row.key,
            number(row.min)?,
            number(row.max)?
        );
        if row.kind == Kind::Drops {
            for (i, d) in row
                .vanilla
                .drops
                .get(..row.vanilla.drop_count)?
                .iter()
                .enumerate()
            {
                if i != 0 {
                    line.push(' ');
                }
                write!(line, "{}:{}", d.name()?, number(d.chance)?).ok()?;
            }
        } else {
            line.push_str(&number(row.vanilla.number)?);
        }
        if row.key == "health" && v1::boss(row.section) {
            line.push_str(" * bossHealthRatio");
        }
        if let Some(key) = v1::key(row.hook as usize)
            && key.section.to_bytes() == row.section.as_bytes()
            && key.name.to_bytes() == row.key.as_bytes()
        {
            write!(line, " # {}", key.about).ok()?;
        }
        line.push('\n');
        emit(&line)?;
    }
    Some(())
}

fn capture(
    rows: &mut [Row<'_>],
    mut read: impl FnMut(&Row<'_>) -> Option<Value>,
    mut save: impl FnMut(usize, Value),
) -> Option<()> {
    schema(rows)?;
    for row in rows.iter_mut() {
        let value = read(row)?;
        if !row.accepts(&value) {
            return None;
        }
        row.vanilla = value;
    }
    for (i, row) in rows.iter().enumerate() {
        save(i, row.vanilla);
    }
    Some(())
}

fn apply(
    rows: &[Row<'_>],
    plan: &[Entry],
    ever: &mut [u8],
    mut write: impl FnMut(&Row<'_>, &Value) -> Option<()>,
) -> Option<()> {
    schema(rows)?;
    if plan.len() != rows.len()
        || ever.len() != rows.len()
        || rows
            .iter()
            .zip(plan)
            .any(|(r, p)| r.hook != p.hook || r.kind as i32 != p.kind || !r.accepts(&p.value))
    {
        return None;
    }
    for (r, e) in rows.iter().zip(ever.iter()) {
        if *e != 0 {
            write(r, &r.vanilla)?;
        }
    }
    for ((r, p), e) in rows.iter().zip(plan).zip(ever) {
        if p.changed != 0 {
            *e = 1;
            write(r, &p.value)?;
        }
    }
    Some(())
}

struct Mod<'a> {
    id: &'a str,
    campaign: bool,
    files: Option<Vec<Option<&'a [u8]>>>,
}

type Warning<'a> = dyn FnMut(Option<usize>, usize, usize, &CStr) + 'a;

fn decimal(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

const LINE: &CStr = c"a line has to be a [section] or key = value";
const NUMBER: &CStr = c"the value has to be a number, such as 120 or 0.5";
const WHOLE: &CStr = c"the value has to be a whole number";
const SWITCH: &CStr = c"the value has to be 0 or 1, set with =";
const HOMELESS: &CStr = c"a key has to stand below a [section]";

enum ScalarOp {
    Set(f64),
    Multiply(f64),
    Integer {
        digits: Box<str>,
        places: usize,
        mult: bool,
    },
}

fn integer_product(left: &str, right: &str, places: usize) -> String {
    let negative = left.starts_with('-') != right.starts_with('-');
    let left = left.trim_start_matches('-');
    let right = right.trim_start_matches('-');
    let len = left.len().saturating_add(right.len());
    if places >= len || left == "0" || right == "0" {
        return String::from("0");
    }
    let mut product = vec![0u32; len];
    for (i, a) in left.bytes().rev().enumerate() {
        for (digit, b) in product.iter_mut().skip(i).zip(right.bytes().rev()) {
            let pair =
                u32::from(a.saturating_sub(b'0')).saturating_mul(u32::from(b.saturating_sub(b'0')));
            *digit = digit.saturating_add(pair);
        }
    }
    let mut carry = 0;
    for digit in &mut product {
        let sum = digit.saturating_add(carry);
        carry = sum / 10;
        *digit = sum % 10;
    }
    let mut result = String::new();
    for digit in product
        .into_iter()
        .skip(places)
        .rev()
        .skip_while(|&d| d == 0)
    {
        if result.is_empty() && negative {
            result.push('-');
        }
        result.push(char::from(b'0'.saturating_add(digit as u8)));
    }
    if result.is_empty() {
        result.push('0');
    }
    result
}

impl ScalarOp {
    fn integer(text: &str, mult: bool) -> Result<Self, &'static CStr> {
        let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
        let fraction = mantissa.split_once('.').map_or(0, |(_, f)| f.len());
        let digits = mantissa.trim_start_matches(['+', '-']).replace('.', "");
        let significant = digits.trim_end_matches('0');
        let zeros = digits.len().saturating_sub(significant.len());
        let places = (fraction as i32)
            .saturating_sub(zeros as i32)
            .saturating_sub(exponent.parse().unwrap_or(i32::MIN));
        if significant.is_empty() {
            return Ok(Self::Integer {
                digits: "0".into(),
                places: 0,
                mult,
            });
        }
        if !mult && places > 0 {
            return Err(WHOLE);
        }
        let mut digits = String::from(if text.starts_with('-') { "-" } else { "" });
        digits.push_str(significant.trim_start_matches('0'));
        digits.extend(std::iter::repeat_n(
            '0',
            places.saturating_neg().clamp(0, 308) as usize,
        ));
        Ok(Self::Integer {
            digits: digits.into(),
            places: places.max(0) as usize,
            mult,
        })
    }

    fn parse(kind: Kind, mult: bool, text: &str) -> Result<Self, &'static CStr> {
        if kind == Kind::Bool {
            return match (mult, text) {
                (false, "0") => Ok(Self::Set(0.0)),
                (false, "1") => Ok(Self::Set(1.0)),
                _ => Err(SWITCH),
            };
        }
        let n = decimal(text).ok_or(NUMBER)?;
        match (kind, mult) {
            (Kind::Int, _) => Self::integer(text, mult),
            (Kind::Float, true) => Ok(Self::Multiply(n)),
            (Kind::Float, false) => Ok(Self::Set(n)),
            _ => Err(LINE),
        }
    }
    fn apply(&self, baseline: f64, exact: &mut Option<String>) -> Result<f64, &'static CStr> {
        match self {
            Self::Set(n) => Ok(*n),
            Self::Integer {
                digits,
                places,
                mult,
            } => {
                let next = if *mult {
                    let left = exact.get_or_insert_with(|| format!("{baseline:.0}"));
                    integer_product(left, digits, *places)
                } else {
                    digits.to_string()
                };
                let value = decimal(&next).ok_or(c"numeric overflow")?;
                *exact = Some(next);
                Ok(value)
            }
            Self::Multiply(n) => {
                let product = baseline * n;
                if !product.is_finite() {
                    return Err(c"numeric overflow");
                }
                Ok(product)
            }
        }
    }
}

fn stored_number(kind: Kind, bounded: f64, min: f64, max: f64) -> f64 {
    if kind != Kind::Float {
        return bounded;
    }
    let mut rounded = bounded as f32;
    if f64::from(rounded) > max {
        rounded = rounded.next_down();
    }
    if f64::from(rounded) < min {
        rounded = rounded.next_up();
    }
    f64::from(rounded)
}

struct ScalarPlan {
    ops: Vec<ScalarOp>,
    last: (usize, Place),
    kind: Kind,
    min: f64,
    max: f64,
}

impl ScalarPlan {
    fn evaluate(&self, baseline: f64) -> Option<(f64, bool, bool)> {
        if !baseline.is_finite() || self.ops.is_empty() {
            return None;
        }
        let mut value = baseline;
        let mut exact = None;
        let mut overflow = false;
        let mut applied = false;
        for op in &self.ops {
            if let Ok(next) = op.apply(value, &mut exact) {
                value = next;
                applied = true;
            } else {
                overflow = true;
            }
        }
        let bounded = value.clamp(self.min, self.max);
        applied.then_some((
            stored_number(self.kind, bounded, self.min, self.max),
            bounded != value,
            overflow,
        ))
    }
}

pub struct Program(Vec<ScalarPlan>);

fn check_scalar_rows(rows: &[Row<'_>]) -> Option<()> {
    for row in rows {
        let key = v1::key(row.hook as usize)?;
        if key.section.to_bytes() != row.section.as_bytes()
            || key.name.to_bytes() != row.key.as_bytes()
            || key.kind != row.kind
            || key.min != row.min
            || key.max != row.max
            || key.default != row.vanilla.number
        {
            return None;
        }
    }
    Some(())
}

fn compile(
    rows: &[Row<'_>],
    mods: &[Mod<'_>],
    active: Option<&str>,
    warn: &mut Warning<'_>,
) -> Option<Program> {
    check_scalar_rows(rows)?;
    let mut plans: Vec<_> = rows
        .iter()
        .map(|r| ScalarPlan {
            ops: Vec::new(),
            last: (0, (0, 0)),
            kind: r.kind,
            min: r.min,
            max: r.max,
        })
        .collect();
    parse_files(rows, mods, active, warn, &mut |idx, mi, at, mult, text| {
        let plan = plans.get_mut(idx).ok_or(LINE)?;
        let op = ScalarOp::parse(plan.kind, mult, text)?;
        if !mult {
            plan.ops.clear();
        }
        plan.ops.push(op);
        plan.last = (mi, at);
        Ok(())
    })?;
    Some(Program(plans))
}

fn operation(
    row: &Row<'_>,
    current: &Value,
    exact: &mut Option<String>,
    mult: bool,
    text: &str,
    item: &mut dyn FnMut(&str) -> bool,
) -> Result<Value, &'static CStr> {
    let mut v = Value::default();
    match row.kind {
        Kind::Drops if !mult => {
            for pair in text.split_ascii_whitespace() {
                let drop = v.drops.get_mut(v.drop_count).ok_or(LINE)?;
                let (name, chance) = pair.split_once(':').ok_or(LINE)?;
                if !ident(name, false) || !item(name) {
                    return Err(LINE);
                }
                drop.chance = decimal(chance)
                    .filter(|p| (0.0..=1.0).contains(p))
                    .ok_or(LINE)?;
                crate::ffi::write_cstr(&mut drop.item, name.as_bytes());
                v.drop_count = v.drop_count.checked_add(1).ok_or(LINE)?;
            }
            if !row.accepts(&v) {
                return Err(LINE);
            }
        }
        Kind::Bool | Kind::Int | Kind::Float => {
            v.number = ScalarOp::parse(row.kind, mult, text)?.apply(current.number, exact)?;
        }
        _ => return Err(LINE),
    }
    Ok(v)
}

#[derive(Default)]
struct Contributors([u64; 16]);
impl Contributors {
    fn mark(&mut self, i: usize) -> Option<()> {
        *self.0.get_mut(i / 64)? |= 1u64 << (i % 64);
        Some(())
    }
    fn has(&self, i: usize) -> bool {
        self.0
            .get(i / 64)
            .is_some_and(|bits| bits & (1u64 << (i % 64)) != 0)
    }
}

type Place = (usize, usize);
type Accept<'a> = dyn FnMut(usize, usize, Place, bool, &str) -> Result<(), &'static CStr> + 'a;

fn distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let mut costs: [usize; 49] = std::array::from_fn(|i| i);
    for x in a.bytes() {
        let (first, rest) = costs.split_first_mut()?;
        let mut diagonal = *first;
        *first = first.saturating_add(1);
        let mut left = *first;
        let mut least = left;
        for (cost, y) in rest.iter_mut().zip(b.bytes()) {
            left = left
                .min(*cost)
                .saturating_add(1)
                .min(diagonal.saturating_add(usize::from(x != y)));
            diagonal = *cost;
            *cost = left;
            least = least.min(left);
        }
        if least > limit {
            return None;
        }
    }
    costs.get(b.len()).copied().filter(|&d| d <= limit)
}

fn unknown<'a>(name: &str, choices: impl Iterator<Item = &'a str>, section: bool) -> CString {
    let what = if section { "section" } else { "key" };
    let mut message = format!("unknown {what}");
    let mut limit = name.len() / 3;
    let mut nearest = None;
    for candidate in choices {
        if let Some(d) = distance(name, candidate, limit) {
            nearest = Some(candidate);
            if d <= 1 {
                break;
            }
            limit = d.saturating_sub(1);
        }
    }
    if let Some(s) = nearest {
        let (open, close) = if section { ("[", "]") } else { ("", "") };
        let _ = write!(message, ", did you mean {open}{s}{close}?");
    }
    CString::new(message).unwrap_or_default()
}

fn parse_file(
    index: &Index<'_>,
    bytes: Option<&[u8]>,
    mi: usize,
    file: usize,
    warn: &mut Warning<'_>,
    accept: &mut Accept<'_>,
) -> Option<()> {
    let text = bytes
        .filter(|b| b.len() <= FILE_MAX && !b.contains(&0))
        .and_then(|b| str::from_utf8(b).ok())
        .filter(|s| s.split_terminator('\n').count() <= LINES_MAX);
    let Some(text) = text else {
        warn(Some(mi), file, 0, c"invalid gameplay data file");
        return Some(());
    };
    let mut section = None;
    let mut skip = false;
    let mut guesses = GUESSES_MAX;
    let mut unknown = |name: &str, choices: &mut dyn Iterator<Item = &str>, section: bool| {
        guesses = guesses.saturating_sub(1);
        let some = if guesses > 0 { usize::MAX } else { 0 };
        unknown(name, choices.take(some), section)
    };
    for (i, line) in text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .split_inclusive('\n')
        .enumerate()
    {
        let mut issue = |msg: &CStr| warn(Some(mi), file, i.saturating_add(1), msg);
        let line = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .unwrap_or(line);
        if line
            .trim_start_matches(|c: char| {
                c.is_whitespace()
                    || c.is_control()
                    || matches!(c, '\u{feff}' | '\u{200b}'..='\u{200f}' | '\u{2060}')
            })
            .starts_with('[')
        {
            section = None;
            skip = false;
        }
        if line.bytes().any(|c| c.is_ascii_control() && c != b'\t') {
            issue(LINE);
            continue;
        }
        let line = line
            .split_once('#')
            .map_or(line, |(s, _)| s)
            .trim_matches([' ', '\t']);
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[') {
            let Some(name) = s.strip_suffix(']').filter(|s| ident(s, true)) else {
                issue(LINE);
                continue;
            };
            section = index.get(name);
            if section.is_none() {
                skip = true;
                issue(&unknown(name, &mut index.keys().copied(), true));
            }
            continue;
        }
        if skip {
            continue;
        }
        let Some((key, text)) = line.split_once('=') else {
            issue(LINE);
            continue;
        };
        let base = key.strip_suffix('*');
        let key = base.unwrap_or(key).trim_matches([' ', '\t']);
        if !ident(key, false) {
            issue(LINE);
            continue;
        }
        let Some(keys) = section else {
            issue(HOMELESS);
            continue;
        };
        let Some(&idx) = keys.get(key) else {
            issue(&unknown(key, &mut keys.keys().copied(), false));
            continue;
        };
        let at = (file, i.saturating_add(1));
        let text = text.trim_matches([' ', '\t']);
        if let Err(reason) = accept(idx, mi, at, base.is_some(), text) {
            issue(reason);
        }
    }
    Some(())
}

fn own_last(mods: &[Mod<'_>], active: Option<&str>) -> Vec<usize> {
    let own = |i: &usize| mods.get(*i).is_some_and(|m| active == Some(m.id));
    let (own, mut order): (Vec<_>, Vec<_>) = (0..mods.len()).partition(own);
    order.extend(own);
    order
}

fn parse_files(
    rows: &[Row<'_>],
    mods: &[Mod<'_>],
    active: Option<&str>,
    warn: &mut Warning<'_>,
    accept: &mut Accept<'_>,
) -> Option<()> {
    let index = schema(rows)?;
    if mods.len() > MODS_MAX {
        return None;
    }
    let mut ids = BTreeSet::new();
    if !mods
        .iter()
        .all(|m| crate::store::mod_id(m.id) && ids.insert(m.id))
    {
        return None;
    }
    let own = own_last(mods, active);
    for (i, m) in own.into_iter().filter_map(|i| Some((i, mods.get(i)?))) {
        if rows.is_empty() || (m.campaign && active != Some(m.id)) {
            continue;
        }
        let Some(files) = m.files.as_ref().filter(|f| f.len() <= FILES_MAX) else {
            warn(Some(i), 0, 0, c"too many gameplay data files");
            continue;
        };
        for (j, bytes) in files.iter().enumerate() {
            parse_file(&index, *bytes, i, j.checked_add(1)?, warn, accept)?;
        }
    }
    Some(())
}

fn resolve(
    rows: &[Row<'_>],
    mods: &[Mod<'_>],
    active: Option<&str>,
    item: &mut dyn FnMut(&str) -> bool,
    warn: &mut Warning<'_>,
    mut log: Option<&mut dyn FnMut(&str) -> bool>,
) -> Option<Vec<Entry>> {
    let mut plan: Vec<_> = rows
        .iter()
        .map(|r| Entry {
            hook: r.hook,
            kind: r.kind as i32,
            value: r.vanilla,
            changed: 0,
        })
        .collect();
    let mut seen: Vec<_> = (0..rows.len())
        .map(|_| (Contributors::default(), (0, 0), None))
        .collect();
    parse_files(rows, mods, active, warn, &mut |idx, mi, at, mult, text| {
        let entry = plan.get_mut(idx).ok_or(LINE)?;
        let (seen, last, exact) = seen.get_mut(idx).ok_or(LINE)?;
        entry.value = operation(
            rows.get(idx).ok_or(LINE)?,
            &entry.value,
            exact,
            mult,
            text,
            item,
        )?;
        entry.changed = 1;
        *last = at;
        seen.mark(mi).ok_or(LINE)
    })?;
    let order = own_last(mods, active);
    for ((r, e), (seen, last, _)) in rows.iter().zip(&mut plan).zip(&seen) {
        let contributors = || {
            let used = order.iter().rev().filter(|i| seen.has(**i));
            used.filter_map(|&i| Some((i, mods.get(i)?)))
        };
        if r.kind != Kind::Drops && e.changed != 0 {
            let v = &mut e.value.number;
            let bounded = v.clamp(r.min, r.max);
            if bounded != *v {
                let msg = CString::new(format!(
                    "{}.{} is {v} and becomes {bounded}: it can be {} to {}",
                    r.section, r.key, r.min, r.max
                ))
                .ok()?;
                warn(contributors().next().map(|(i, _)| i), last.0, last.1, &msg);
            }
            *v = stored_number(r.kind, bounded, r.min, r.max);
            if !r.accepts(&e.value) {
                return None;
            }
        }
        if let Some(write) = log.as_mut()
            && contributors().nth(1).is_some()
        {
            let mut line = format!("gamedata {}.{}", r.section, r.key);
            for (_, m) in contributors() {
                line.push(' ');
                line.push_str(m.id);
            }
            line.push('\n');
            if !write(&line) {
                return None;
            }
        }
    }
    Some(plan)
}

pub struct KeyInfo {
    pub section: &'static str,
    pub key: &'static str,
    pub about: &'static str,
    pub kind: &'static str,
    pub min: f64,
    pub max: f64,
    pub vanilla: f64,
    pub scales_with_difficulty: bool,
}

fn vanilla<'a>() -> Vec<Row<'a>> {
    (0..)
        .map_while(v1::key)
        .enumerate()
        .filter_map(|(i, k)| {
            Some(Row {
                section: k.section.to_str().ok()?,
                key: k.name.to_str().ok()?,
                kind: k.kind,
                min: k.min,
                max: k.max,
                vanilla: Value {
                    number: k.default,
                    ..Value::default()
                },
                hook: i as u32,
            })
        })
        .collect()
}

pub fn usable(data: &[u8]) -> Result<(), String> {
    let rows = vanilla();
    let index = schema(&rows).ok_or("the keys of the game cannot be read")?;
    let mut fault = None;
    let mut good = false;
    parse_file(
        &index,
        Some(data),
        0,
        1,
        &mut |_, _, line, why| {
            fault.get_or_insert_with(|| (line, why.to_string_lossy().into_owned()));
        },
        &mut |at, _, _, mult, text| {
            let kind = rows.get(at).ok_or(LINE)?.kind;
            ScalarOp::parse(kind, mult, text)?;
            good = true;
            Ok(())
        },
    );
    match fault {
        Some((0, why)) => Err(format!(
            "{why}: it can have {LINES_MAX} lines and {} KiB of text",
            FILE_MAX / 1024
        )),
        Some((line, why)) if !good => Err(format!(
            "no line in it changes the game, the first fault is in line {line}: {why}"
        )),
        _ => Ok(()),
    }
}

pub type Group<'a> = (&'a str, Vec<Option<&'a [u8]>>);

fn preview_program(rows: &[Row<'_>], groups: Vec<Group<'_>>) -> Option<Program> {
    let mods: Vec<_> = groups
        .into_iter()
        .map(|(id, files)| Mod {
            id,
            campaign: false,
            files: Some(files),
        })
        .collect();
    compile(rows, &mods, None, &mut |_, _, _, _| {})
}

pub fn health(groups: Vec<Group<'_>>) -> BTreeMap<&'static str, f64> {
    let mut rows = vanilla();
    rows.retain(|row| row.key == "health");
    let Some(program) = preview_program(&rows, groups) else {
        return BTreeMap::new();
    };
    rows.iter()
        .zip(program.0)
        .filter_map(|(row, plan)| {
            let (health, ..) = plan.evaluate(row.vanilla.number)?;
            Some((row.section, health))
        })
        .collect()
}

pub fn keys() -> impl Iterator<Item = KeyInfo> {
    (0..).map_while(v1::key).map(|k| {
        let section = k.section.to_str().unwrap_or_default();
        let key = k.name.to_str().unwrap_or_default();
        KeyInfo {
            section,
            key,
            about: k.about,
            kind: k.kind.name(),
            min: k.min,
            max: k.max,
            vanilla: k.default,
            scales_with_difficulty: key == "health" && v1::boss(section),
        }
    })
}

#[cfg(test)]
mod tests;

pub fn preview(groups: Vec<Group<'_>>) -> BTreeMap<(&'static str, &'static str), f64> {
    let rows = vanilla();
    let Some(program) = preview_program(&rows, groups) else {
        return BTreeMap::new();
    };
    rows.iter()
        .zip(program.0)
        .filter_map(|(row, plan)| {
            let (value, ..) = plan.evaluate(row.vanilla.number)?;
            Some(((row.section, row.key), value))
        })
        .collect()
}
