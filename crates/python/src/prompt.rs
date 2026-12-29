//! Offline English requests to JSON specs. A fixed grammar: a word it does not know is an
//! error, so no detail of the request is dropped. docs/prompts.md lists what it accepts.

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// Longer requests belong in a JSON spec.
const MAX_CHARS: usize = 4000;
const MAX_PARTS: usize = 50;
const LEAD: &[&str] = &[
    "please", "can", "could", "you", "i", "want", "need", "draw", "create", "make", "show",
    "generate", "build", "give", "me", "a", "an", "the", "simple", "basic",
];
const COUNTS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];

pub fn parse(text: &str) -> Result<Vec<u8>, String> {
    if text.chars().count() > MAX_CHARS {
        return Err(format!(
            "The prompt is longer than {MAX_CHARS} characters. Shorten it or write a JSON spec."
        ));
    }
    if let Some(c) = text
        .chars()
        .find(|&c| (c.is_control() && !c.is_whitespace()) || is_quote_mark(c))
    {
        return Err(format!("Remove the unsupported character {c:?}."));
    }
    let mut rest = text.trim();
    if rest.is_empty() {
        return Err("The prompt is empty. Describe a circuit or a flowchart.".into());
    }
    while let Some((word, tail)) = rest.split_once(char::is_whitespace) {
        let word = word.trim_end_matches(',').to_ascii_lowercase();
        if !LEAD.contains(&word.as_str()) {
            break;
        }
        rest = tail.trim_start();
    }

    let lower = rest.to_ascii_lowercase();
    let names = ["flowchart", "flow chart", "flow-chart", "flow diagram"];
    let spec = if let Some(name) = names.iter().find(|name| lower.starts_with(**name)) {
        flowchart(&rest[name.len()..])?
    } else if names.iter().any(|name| lower.contains(name)) {
        return Err(
            "Put 'flowchart' first, such as 'flowchart: Draft -> Review -> Publish'.".into(),
        );
    } else {
        circuit(rest)?
    };
    Ok(serde_json::to_vec(&spec).expect("spec serializes"))
}

// ---- Flowcharts ----

/// Quoted names are swapped for one private-use character each, so nothing inside splits.
fn is_quote_mark(c: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&c)
}

fn hide_quotes(text: &str) -> Result<(String, Vec<String>), String> {
    let (mut hidden, mut quotes) = (String::new(), Vec::new());
    for (index, piece) in text.split(['"', '“', '”']).enumerate() {
        if index % 2 == 0 {
            hidden.push_str(piece);
        } else {
            hidden.push(char::from_u32(0xE000 + quotes.len() as u32).expect("bounded by length"));
            quotes.push(piece.to_owned());
        }
    }
    if !text.matches(['"', '“', '”']).count().is_multiple_of(2) {
        return Err("A quoted name is not closed. Add the missing double quote.".into());
    }
    Ok((hidden, quotes))
}

/// Restore quoted text. The marks stay when the quote is only part of the name.
fn restore(text: &str, quotes: &[String]) -> String {
    let text = text.trim();
    let whole = text.chars().count() == 1;
    let mut out = String::new();
    for c in text.chars() {
        if is_quote_mark(c) {
            let quote = &quotes[c as usize - 0xE000];
            out += &if whole {
                quote.clone()
            } else {
                format!("\"{quote}\"")
            };
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text after `prefix` when it is a whole leading word, ignoring case.
fn after_word<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let text = text.trim_start();
    let head = text.get(..prefix.len())?;
    let tail = &text[prefix.len()..];
    (head.eq_ignore_ascii_case(prefix) && !tail.starts_with(char::is_alphanumeric)).then_some(tail)
}

/// Byte range and lowercase text of each word.
fn words(text: &str) -> Vec<(usize, usize, String)> {
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    for (at, c) in text.char_indices() {
        if !c.is_alphanumeric() && c != '\'' {
            continue;
        }
        match found.last_mut() {
            Some((_, end, word)) if *end == at => {
                *end += c.len_utf8();
                word.push(c.to_ascii_lowercase());
            }
            _ => found.push((at, at + c.len_utf8(), c.to_ascii_lowercase().to_string())),
        }
    }
    found
}

fn count_word(word: &str) -> Option<usize> {
    let named = COUNTS.iter().position(|name| *name == word).map(|n| n + 1);
    named.or_else(|| word.parse().ok())
}

/// Find "with [the] [following] [3] [named] steps": where it starts, ends, and the count.
fn steps_clause(text: &str) -> Option<(usize, usize, Option<usize>)> {
    let words = words(text);
    let last = words
        .iter()
        .position(|w| matches!(w.2.as_str(), "step" | "steps"))?;
    let mut count = None;
    for (start, _, word) in words[..last].iter().rev() {
        match word.as_str() {
            "the" | "these" | "following" | "named" => {}
            "with" | "containing" | "having" => return Some((*start, words[last].1, count)),
            _ => count = Some(count_word(word)?),
        }
    }
    None
}

fn flowchart(text: &str) -> Result<Value, String> {
    const FORM: &str = "Write 'flowchart: Draft -> Review -> Publish' or 'flowchart for TITLE \
                        with steps Draft, Review and Publish'.";
    let (text, quotes) = hide_quotes(text)?;
    let (mut head, mut body) = match text.split_once(':') {
        Some((head, body)) => (head, Some(body)),
        None => (text.as_str(), None),
    };
    let mut count = None;
    if let Some((start, end, n)) = steps_clause(head) {
        count = n;
        let mut after = &head[end..];
        for named in ["named", "called"] {
            after = after_word(after, named).unwrap_or(after);
        }
        if body.is_none() {
            body = Some(after);
        } else if !after.trim().is_empty() {
            return Err(format!(
                "I can't tell where the steps begin. Quote a name that contains ':'. {FORM}"
            ));
        }
        head = &head[..start];
    } else if body.is_none() {
        // "showing A, B" is a list only when there is more than one step in it.
        for intro in ["showing", "with", "of"] {
            if let Some(steps) = after_word(head, intro) {
                let several = steps.contains([',', ';', '\n', '→'])
                    || steps.contains("->")
                    || steps.contains("=>")
                    || words(steps).iter().any(|w| w.2 == "then" || w.2 == "and");
                if several {
                    (head, body) = ("", Some(steps));
                }
                break;
            }
        }
    }
    let Some(body) = body else {
        return Err(format!("I can't find the flowchart's steps. {FORM}"));
    };
    let mut spec = json!({"domain": "flowchart"});
    let head = head.trim().trim_end_matches(',');
    if !head.is_empty() {
        let title = ["for", "of", "about", "called", "titled", "named", "showing"]
            .iter()
            .find_map(|intro| after_word(head, intro))
            .map(|title| restore(title, &quotes))
            .filter(|title| !title.is_empty())
            .ok_or_else(|| {
                let head = restore(head, &quotes);
                format!("I don't understand '{head}' before the steps. {FORM}")
            })?;
        spec["title"] = title.into();
    }

    let mut steps: Vec<(String, bool)> = Vec::new();
    for item in split_steps(body)? {
        let label = restore(&item, &quotes);
        if label.is_empty() {
            return Err("A step has no name. Remove the extra separator or name the step.".into());
        }
        check_step(&item, &label)?;
        if steps
            .iter()
            .any(|(seen, _)| seen.to_lowercase() == label.to_lowercase())
        {
            return Err(format!(
                "The step '{label}' appears twice. Loops are not supported in prompts, so give \
                 each step its own name, or write a JSON spec to go back to an earlier step."
            ));
        }
        steps.push((label, item.trim().chars().all(is_quote_mark)));
    }
    let is = |(label, quoted): &(String, bool), names: &[&str]| {
        !quoted && names.contains(&label.to_ascii_lowercase().as_str())
    };
    let starts = is(&steps[0], &["start", "begin"]);
    let ends = steps.len() > 1 && is(&steps[steps.len() - 1], &["end", "stop", "finish", "done"]);
    let middle = &steps[usize::from(starts)..steps.len() - usize::from(ends)];
    if let Some((label, _)) = middle.iter().find(|step| is(step, &["start", "end"])) {
        return Err(format!(
            "'{label}' must be the first or last step to match its meaning. Move it, or quote it \
             to use it as an ordinary step."
        ));
    }
    if middle.is_empty() {
        return Err("Name at least one step between the start and the end.".into());
    }
    if count.is_some_and(|n| n != steps.len() && n != middle.len()) {
        return Err(format!(
            "The prompt asks for {} steps but names {}. Make them match, or quote a name that \
             contains a separator.",
            count.unwrap_or_default(),
            steps.len()
        ));
    }
    if steps.len() > MAX_PARTS {
        return Err(format!(
            "Use at most {MAX_PARTS} steps, or write a JSON spec."
        ));
    }

    let first = if starts { &steps[0].0 } else { "Start" };
    let last = if ends {
        &steps[steps.len() - 1].0
    } else {
        "End"
    };
    let mut nodes = vec![json!({"id": "start", "type": "start", "label": first})];
    for (index, (label, _)) in middle.iter().enumerate() {
        let id = format!("step{}", index + 1);
        nodes.push(json!({"id": id, "type": "process", "label": label}));
    }
    nodes.push(json!({"id": "end", "type": "end", "label": last}));
    let edges: Vec<Value> = nodes
        .windows(2)
        .map(|pair| json!({"from": pair[0]["id"], "to": pair[1]["id"]}))
        .collect();
    spec["nodes"] = nodes.into();
    spec["edges"] = edges.into();
    Ok(spec)
}

fn split_steps(body: &str) -> Result<Vec<String>, String> {
    let body = body.trim().replace("=>", "->").replace('→', "->");
    let body = body.strip_suffix('.').unwrap_or(&body);
    let has_then = words(body).iter().any(|w| w.2 == "then");
    let arrows = body.contains("->");
    let lines = body.contains([';', '\n']);
    if arrows || lines {
        if (arrows && lines) || has_then || body.contains(',') {
            return Err(
                "The steps mix separators. Use only arrows, only commas or only new \
                        lines, and put double quotes around a name that contains one."
                    .into(),
            );
        }
        if arrows {
            return Ok(body.split("->").map(str::to_owned).collect());
        }
        // Blank lines are spacing, but an empty name between semicolons is a mistake.
        return Ok(body
            .split('\n')
            .filter(|line| !line.trim().is_empty())
            .flat_map(|line| line.trim().trim_end_matches(';').split(';'))
            .map(str::to_owned)
            .collect());
    }

    let mut items = Vec::new();
    let pieces: Vec<&str> = body.split(',').collect();
    for (index, piece) in pieces.iter().enumerate() {
        let mut piece = piece.trim_start();
        if index > 0 {
            if let Some(tail) = after_word(piece, "and") {
                if !has_then {
                    if index + 1 < pieces.len() {
                        return Err(
                            "The list continues after its final 'and'. Put double quotes \
                                    around a step that contains 'and', or separate steps with '->'."
                                .into(),
                        );
                    }
                    // The Oxford comma already ended the list, so a later "and" is in the name.
                    items.push(tail.to_owned());
                    return Ok(items);
                }
                piece = tail;
            }
            piece = after_word(piece, "then").unwrap_or(piece);
        }
        let (mut from, mut cut) = (0, None);
        for (start, end, word) in words(piece) {
            if word == "then" {
                items.push(piece[from..cut.unwrap_or(start)].to_owned());
                from = end;
            }
            // "and then" is one separator.
            cut = (word == "and").then_some(start);
        }
        items.push(piece[from..].to_owned());
    }
    // "A, B and C" is a list of three. With "then", "and" stays inside the name.
    if !has_then {
        let last = items.pop().expect("split yields one item");
        let ands: Vec<_> = words(&last).into_iter().filter(|w| w.2 == "and").collect();
        match ands.as_slice() {
            [] => items.push(last),
            [(start, end, _)] => items.extend([last[..*start].into(), last[*end..].into()]),
            _ => {
                return Err(format!(
                    "'{}' has more than one 'and', so I can't tell the steps apart. Separate \
                     steps with '->'.",
                    last.trim().replace(is_quote_mark, "\"...\"")
                ));
            }
        }
    }
    Ok(items)
}

/// Unquoted wording that asks for more than a straight sequence.
fn check_step(item: &str, label: &str) -> Result<(), String> {
    const BRANCHING: &[&str] = &[
        "if",
        "else",
        "otherwise",
        "unless",
        "until",
        "repeat",
        "loop",
        "back",
        "branch",
        "branches",
        "parallel",
        "decision",
        "yes",
        "no",
    ];
    let words = words(item);
    let word = words.iter().find(|w| BRANCHING.contains(&w.2.as_str()));
    let found = word
        .map(|w| w.2.as_str())
        .or(item.contains('?').then_some("?"));
    if let Some(found) = found {
        return Err(format!(
            "'{found}' in the step '{label}' looks like a decision or loop. Prompts only make \
             steps in one straight sequence. Put double quotes around the name to keep it as a \
             plain step, or write a JSON spec with a decision node."
        ));
    }
    if item.contains(". ") {
        return Err(format!(
            "The step '{label}' contains more than one sentence. Separate steps with '->', or \
             put double quotes around the name."
        ));
    }
    Ok(())
}

// ---- Circuits ----

const PARTS_HELP: &str = "Parts are battery, resistor, capacitor, inductor, switch, lamp, LED, \
                          diode and ammeter. Write a JSON spec for anything else.";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Volt,
    Ohm,
    Farad,
    Henry,
    Watt,
    Amp,
    AmpHour,
    Color,
    State,
}
use Unit::*;

struct Kind {
    name: &'static str,
    id: &'static str,
    /// Pins in the direction current leaves the first battery's positive pin.
    pins: [&'static str; 2],
    props: &'static [(Unit, &'static str)],
}

#[rustfmt::skip]
static KINDS: [Kind; 9] = [
    Kind { name: "battery", id: "B", pins: ["negative", "positive"],
        props: &[(Volt, "voltage_v"), (AmpHour, "capacity_ah")] },
    Kind { name: "resistor", id: "R", pins: ["a", "b"],
        props: &[(Ohm, "resistance_ohm"), (Watt, "power_w")] },
    Kind { name: "capacitor", id: "C", pins: ["a", "b"],
        props: &[(Farad, "capacitance_f"), (Volt, "rated_voltage_v")] },
    Kind { name: "inductor", id: "L", pins: ["a", "b"],
        props: &[(Henry, "inductance_h"), (Ohm, "resistance_ohm")] },
    Kind { name: "switch", id: "S", pins: ["a", "b"], props: &[(State, "state")] },
    Kind { name: "lamp", id: "L", pins: ["a", "b"],
        props: &[(Volt, "voltage_v"), (Watt, "power_w"), (Ohm, "resistance_ohm")] },
    Kind { name: "led", id: "D", pins: ["anode", "cathode"],
        props: &[(Color, "color"), (Volt, "forward_voltage_v"), (Amp, "current_a")] },
    Kind { name: "diode", id: "D", pins: ["anode", "cathode"],
        props: &[(Volt, "forward_voltage_v"), (Amp, "rated_current_a")] },
    Kind { name: "ammeter", id: "A", pins: ["positive", "negative"], props: &[] },
];

fn kind_named(words: &str) -> Option<&'static Kind> {
    let singular = match words {
        "batteries" => "battery",
        "switches" => "switch",
        "power supplies" => "power supply",
        _ => words.strip_suffix('s').unwrap_or(words),
    };
    let name = match singular {
        "cell" | "supply" | "power supply" | "power source" | "voltage source" | "dc supply"
        | "dc source" | "dc power supply" | "dc battery" | "dc voltage source" => "battery",
        "light" | "bulb" | "light bulb" => "lamp",
        "light emitting diode" => "led",
        "coil" => "inductor",
        name => name,
    };
    KINDS.iter().find(|kind| kind.name == name)
}

/// Power of ten and unit, such as "kΩ" or "milliamps". Symbol prefixes are case sensitive.
fn unit(text: &str) -> Option<(i32, Unit)> {
    const PREFIXES: &[(&str, i32)] = &[
        ("", 0),
        ("p", -12),
        ("n", -9),
        ("u", -6),
        ("µ", -6),
        ("μ", -6),
        ("m", -3),
        ("k", 3),
        ("K", 3),
        ("M", 6),
        ("pico", -12),
        ("nano", -9),
        ("micro", -6),
        ("milli", -3),
        ("kilo", 3),
        ("kil", 3),
        ("mega", 6),
        ("meg", 6),
    ];
    let lower = text.to_lowercase();
    // Long names may be capitalized; "M" and "m" may not be swapped.
    let spellings = [text, if text.len() > 5 { lower.as_str() } else { text }];
    spellings.iter().find_map(|text| {
        PREFIXES.iter().find_map(|&(prefix, power)| {
            let base = text.strip_prefix(prefix)?;
            let unit = match base.to_lowercase().as_str() {
                // Lowercase "a" alone is the article.
                "a" if *text == "a" => return None,
                "v" | "volt" | "volts" => Volt,
                // U+2126 OHM SIGN lowercases to omega like the Greek letter.
                "ω" | "ohm" | "ohms" => Ohm,
                "f" | "farad" | "farads" => Farad,
                "h" | "henry" | "henrys" | "henries" => Henry,
                "w" | "watt" | "watts" => Watt,
                "a" | "amp" | "amps" | "ampere" | "amperes" => Amp,
                "ah" => AmpHour,
                _ => return None,
            };
            // "MF" is often meant as microfarads. Nobody draws megafarads.
            (power < 6 || matches!(unit, Volt | Ohm | Watt)).then_some((power, unit))
        })
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// Digits, and whether a letter follows without a space, as in "9V".
    Number(String, bool),
    Word(String),
    Mark(char),
}

impl Token {
    fn lower(&self) -> String {
        match self {
            Token::Number(text, _) | Token::Word(text) => text.to_lowercase(),
            Token::Mark(mark) => mark.to_string(),
        }
    }
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let text = text.replace("->", "→").replace("=>", "→");
    let chars: Vec<char> = text.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        if digit(i) || (c == '.' && digit(i + 1)) {
            while digit(i) || (chars[i] == '.' && digit(i + 1)) {
                i += 1;
                if i == chars.len() {
                    break;
                }
            }
            let number: String = chars[start..i].iter().collect();
            if chars.get(i) == Some(&',') && digit(i + 1) {
                return Err(format!(
                    "I can't tell whether the comma after '{number}' separates two values. Write \
                     1000 instead of 1,000, or put a space after the comma."
                ));
            }
            if number.parse::<f64>().is_err() {
                return Err(format!(
                    "'{number}' is not a number. Use one decimal point."
                ));
            }
            let glued = chars.get(i).is_some_and(|c| c.is_alphabetic());
            out.push(Token::Number(number, glued));
        } else if c.is_alphabetic() {
            while chars.get(i).is_some_and(|c| c.is_alphanumeric()) {
                i += 1;
            }
            out.push(Token::Word(chars[start..i].iter().collect()));
        } else {
            i += 1;
            let joins = i > 1
                && chars[i - 2].is_alphanumeric()
                && chars.get(i).is_some_and(|c| c.is_alphabetic());
            match c {
                c if c.is_whitespace() => {}
                '-' if joins => {}
                ',' | ':' | '(' | ')' | '→' => out.push(Token::Mark(c)),
                '&' | '+' => out.push(Token::Word("and".into())),
                '-' if digit(i) => {
                    return Err(
                        "Negative values and ranges such as 5-10 are not supported. Give \
                                each part one positive value."
                            .into(),
                    );
                }
                '"' | '“' | '”' => {
                    return Err(
                        "Quoted names are only supported for flowchart steps. Remove the \
                                quotes, or write a JSON spec to label parts."
                            .into(),
                    );
                }
                '.' | ';' => {
                    return Err(
                        "Describe the whole circuit in one sentence, with commas between \
                                parts."
                            .into(),
                    );
                }
                _ => {
                    return Err(format!(
                        "I don't understand '{c}' in a circuit. {PARTS_HELP}"
                    ));
                }
            }
        }
    }
    Ok(out)
}

type Attribute = (Unit, Value);

/// A value, color or switch state at `at`, and the index after it.
fn attribute(tokens: &[Token], at: usize) -> Result<Option<(Attribute, usize)>, String> {
    let word = |i: usize| match tokens.get(i) {
        Some(Token::Word(word)) => Some(word.as_str()),
        _ => None,
    };
    let (number, glued) = match tokens.get(at) {
        Some(Token::Number(number, glued)) => (number, *glued),
        Some(token) => {
            let lower = token.lower();
            let unit = match lower.as_str() {
                "red" | "orange" | "yellow" | "green" | "blue" | "violet" | "white"
                | "infrared" | "ultraviolet" => Color,
                "open" | "closed" => State,
                _ => return Ok(None),
            };
            return Ok(Some(((unit, lower.into()), at + 1)));
        }
        None => return Ok(None),
    };
    let next = word(at + 1).unwrap_or_default();
    let bare = match next {
        "k" | "K" | "kilo" => Some(3),
        "M" | "meg" | "mega" => Some(6),
        _ => None,
    };
    let (power, unit, end) = if let Some((power, unit)) = unit(next) {
        (power, unit, at + 2)
    } else if let Some(power) = bare {
        // "10k" and "10 k ohm" are both ohms.
        let spelled = word(at + 2).and_then(unit) == Some((0, Ohm));
        (power, Ohm, at + 2 + usize::from(spelled))
    } else if glued {
        return Err(format!(
            "I don't recognize the unit in '{number}{next}'. Use V, ohm, F, H, W, A or Ah, with \
             p, n, u, m, k or M in front, such as 4.7k ohm or 100uF."
        ));
    } else {
        return Ok(None);
    };
    // Let the decimal parser scale, so 100 uF is exactly 0.0001.
    let value: f64 = format!("{number}e{power}").parse().expect("checked digits");
    let value = if value.fract() == 0. && value < 9e15 {
        json!(value as u64)
    } else if value.is_finite() {
        json!(value)
    } else {
        return Err("A value is too large. Use a value a real part could have.".into());
    };
    Ok(Some(((unit, value), end)))
}

type Props = BTreeMap<&'static str, Value>;

#[derive(Clone)]
struct Part {
    kind: &'static Kind,
    props: Props,
}

fn part(kind: &'static Kind, attributes: &[Attribute]) -> Result<Part, String> {
    let mut props = Props::new();
    for (unit, value) in attributes {
        let Some((_, name)) = kind.props.iter().find(|(known, _)| known == unit) else {
            let value = match unit {
                Color | State => value.as_str().unwrap_or_default().to_owned(),
                unit => format!("{value} {unit:?}"),
            };
            return Err(format!(
                "A {} can't take the value '{value}'. Put each value directly before its part, \
                 such as '9V battery'.",
                kind.name
            ));
        };
        if props.insert(name, value.clone()).is_some() {
            return Err(format!(
                "One {} has two values for {name}. Give it one, or name a second part.",
                kind.name
            ));
        }
    }
    Ok(Part { kind, props })
}

/// What has been read of the next part before its noun.
#[derive(Default)]
struct Pending {
    start: usize,
    count: Option<usize>,
    article: bool,
    the: bool,
    /// "current-limiting", which only describes a resistor.
    limiting: bool,
    /// More than one group for "100 ohm and 220 ohm resistors".
    groups: Vec<Vec<Attribute>>,
}

impl Pending {
    fn is_open(&self) -> bool {
        self.count.is_some() || self.limiting || !self.groups.is_empty()
    }
}

/// One noun phrase, already expanded to its parts.
struct Mention {
    several: bool,
    parts: Vec<Part>,
}

fn circuit(text: &str) -> Result<Value, String> {
    let tokens = tokens(text.trim_end().trim_end_matches(['.', '!', '?']))?;
    let word = |i: usize| tokens.get(i).map(Token::lower).unwrap_or_default();
    let ends_noun = |i: usize| matches!(word(i).as_str(), "circuit" | "diagram" | "loop");

    let mut pending = Pending::default();
    let (mut series, mut parallel, mut all_branches) = (false, false, false);
    let mut batteries: Vec<Part> = Vec::new();
    let mut loads: Vec<Mention> = Vec::new();
    // Parts repeated in every branch, and whether that clause is still being read.
    let mut each: Option<Vec<Part>> = None;
    let mut in_each = false;
    let mut branches = None;
    let mut order: Vec<Part> = Vec::new();

    let (mut i, mut after_noun) = (0, 0);
    while i < tokens.len() {
        if !pending.is_open() && !pending.article && !pending.the {
            pending.start = i;
        }
        let phrase = |end: usize| {
            let mut text = String::new();
            for (n, token) in tokens[pending.start..end].iter().enumerate() {
                let glued =
                    n > 0 && matches!(tokens[pending.start + n - 1], Token::Number(_, true));
                if n > 0 && !glued && !matches!(token, Token::Mark(_)) {
                    text.push(' ');
                }
                text += match token {
                    Token::Number(text, _) | Token::Word(text) => text,
                    Token::Mark(_) => ",",
                };
            }
            text
        };
        if let Some((found, end)) = attribute(&tokens, i)? {
            if pending.groups.is_empty() {
                pending.groups.push(Vec::new());
            }
            pending.groups.last_mut().expect("just added").push(found);
            i = end;
            continue;
        }
        let current = word(i);

        // Longest noun first, so "light emitting diode" is not a lamp.
        let noun = (1..=3).rev().find_map(|len| {
            let words: Vec<String> = (i..i + len).map(word).collect();
            kind_named(&words.join(" ")).map(|kind| (kind, i + len))
        });
        if let Some((kind, mut end)) = noun {
            // "lamp switch" may be one part or two.
            if i > 0 && i == after_noun {
                return Err(format!(
                    "I can't tell whether '{} {}' is one part or two. Put a comma or 'and' \
                     between parts.",
                    word(i - 1),
                    word(i)
                ));
            }
            if ends_noun(end) {
                return Err(format!(
                    "I can't tell whether '{} {}' names an extra part. Write 'series circuit' or \
                     'parallel circuit' and list each part once.",
                    kind.name,
                    word(end)
                ));
            }
            // "resistor of 470 ohms", "battery (9 V)", "lamp rated at 5 W".
            let opened = word(end) == "(";
            let mut at = end + usize::from(opened || matches!(word(end).as_str(), "of" | "rated"));
            at += usize::from(word(end) == "rated" && word(at) == "at");
            if at > end {
                let mut after = Vec::new();
                while let Some((found, next)) = attribute(&tokens, at)? {
                    after.push(found);
                    at = next;
                }
                if after.is_empty() || (opened && word(at) != ")") {
                    return Err(format!(
                        "I expected only a value after '{}', such as 'resistor (470 ohm)'.",
                        phrase(end)
                    ));
                }
                if pending.groups.len() > 1 {
                    return Err(format!("'{}' has values on both sides.", phrase(at)));
                }
                if pending.groups.is_empty() {
                    pending.groups.push(Vec::new());
                }
                pending.groups[0].extend(after);
                end = at + usize::from(opened);
            }

            let text = phrase(end);
            if pending.limiting && kind.name != "resistor" {
                return Err(format!(
                    "'{text}': only a resistor can be current-limiting."
                ));
            }
            let groups = std::mem::take(&mut pending.groups);
            let units = |group: &[Attribute]| -> Vec<Unit> { group.iter().map(|a| a.0).collect() };
            if groups.len() > 1
                && (pending.count.is_some()
                    || groups[0].is_empty()
                    || groups.iter().any(|group| units(group) != units(&groups[0])))
            {
                return Err(format!(
                    "I can't tell which part each value in '{text}' belongs to. Name every part, \
                     such as 'a 100 ohm resistor and a 220 ohm resistor'."
                ));
            }
            let plural = word(end - 1).ends_with('s') || word(i).ends_with('s');
            if plural && pending.count.is_none() && groups.len() < 2 {
                return Err(format!(
                    "'{text}' does not say how many. Write a number, such as 'two {text}'."
                ));
            }
            let mut parts = if groups.is_empty() {
                vec![part(kind, &[])?]
            } else {
                groups
                    .iter()
                    .map(|group| part(kind, group))
                    .collect::<Result<_, _>>()?
            };
            // "battery to resistor, resistor to LED" names the same resistor twice.
            let earlier = |test: &dyn Fn(&Part) -> bool| {
                order.iter().any(|p| p.kind.name == kind.name && test(p))
            };
            let bare = !pending.article && pending.count.is_none();
            let same = |old: &Part| parts[0].props.is_empty() || old.props == parts[0].props;
            if (pending.the && earlier(&|_| true)) || (bare && earlier(&same)) {
                return Err(format!(
                    "I can't tell whether '{text}' is a new {0} or one already named. List each \
                     part once, and write 'another {0}' or a count such as 'two' for more.",
                    kind.name
                ));
            }
            let count = pending.count.unwrap_or(1);
            if count == 0 || order.len() + count * parts.len() > MAX_PARTS {
                return Err(format!(
                    "Use between 1 and {MAX_PARTS} parts, or write a JSON spec."
                ));
            }
            if count > 1 {
                parts = vec![parts[0].clone(); count];
            }
            order.extend(parts.iter().cloned());
            if in_each {
                if kind.name == "battery" {
                    return Err(
                        "A battery inside every branch is not supported. Name one battery \
                                before the branches, or after 'in parallel with'."
                            .into(),
                    );
                }
                each.as_mut().expect("clause is open").extend(parts);
            } else if kind.name == "battery" {
                batteries.extend(parts);
            } else if each.is_some() {
                return Err(format!(
                    "'{text}' comes after the 'each with' parts, so I can't tell where it goes. \
                     Put it before 'each'."
                ));
            } else {
                loads.push(Mention {
                    several: parts.len() > 1,
                    parts,
                });
            }
            pending = Pending::default();
            i = end;
            after_noun = end;
            continue;
        }

        match current.as_str() {
            "a" | "an" | "another" | "the"
                if pending.count.is_none() && pending.groups.last().is_none_or(Vec::is_empty) =>
            {
                pending.the |= current == "the";
                pending.article |= current != "the";
            }
            "and" | "," if pending.groups.last().is_some_and(|group| !group.is_empty()) => {
                pending.groups.push(Vec::new());
            }
            // ", and" between two values.
            "and" if pending.groups.len() > 1 && word(i - 1) == "," => {}
            "current" if word(i + 1) == "limiting" => {
                pending.limiting = true;
                i += 1;
            }
            "parallel" => {
                parallel = true;
                in_each = false;
                all_branches |= ends_noun(i + 1);
            }
            "branches" if pending.count.is_some_and(|n| n > 1) && pending.groups.is_empty() => {
                if branches
                    .replace(pending.count.take().expect("just checked"))
                    .is_some()
                {
                    return Err("The branches are described twice. Give one count.".into());
                }
                parallel = true;
                pending = Pending::default();
            }
            _ if pending.count.is_none()
                && pending.groups.is_empty()
                && count_word(&current).is_some() =>
            {
                pending.count = count_word(&current);
            }
            _ if pending.is_open() => {
                return Err(format!(
                    "I can't match '{}' to a part. Write the count, then the value, then the \
                     part, such as 'two 100 ohm resistors'. {PARTS_HELP}",
                    phrase(i + 1)
                ));
            }
            // "each with a resistor in series" describes the branch, not the whole circuit.
            "series" if in_each && matches!(word(i + 1).as_str(), "" | ",") => {}
            "series" => series = true,
            "→" => {
                series = true;
                if i == 0 || i + 1 == tokens.len() || word(i + 1) == "→" {
                    return Err("An arrow needs a part on both sides.".into());
                }
            }
            "each" => {
                if each.is_some() {
                    return Err("Use 'each with' once, after all the branches.".into());
                }
                i += 1;
                if word(i) == "in" && word(i + 1) == "series" {
                    i += 2;
                }
                if !matches!(word(i).as_str(), "with" | "containing" | "having" | "has") {
                    return Err(
                        "Follow 'each' with the parts of one branch, such as 'each with a \
                                470 ohm resistor'."
                            .into(),
                    );
                }
                if matches!(word(i + 1).as_str(), "its" | "their") && word(i + 2) == "own" {
                    i += 2;
                }
                (each, in_each) = (Some(Vec::new()), true);
            }
            "connected" | "powered" | "wired" => {
                in_each = false;
                pending = Pending::default();
            }
            "circuit" | "diagram" | "loop" | "simple" | "basic" | "electrical" | "with" | "of"
            | "containing" | "having" | "has" | "connect" | "wire" | "connecting" | "to"
            | "and" | "in" | "using" | "that" | "is" | "are" | "all" | "both" | "together"
            | "by" | "powering" | "driving" | "feeding" | "from" | "," | ":" => {
                pending = Pending::default();
            }
            _ => {
                return Err(format!(
                    "I don't understand '{current}' in a circuit. {PARTS_HELP} For a flowchart, \
                     start with 'flowchart:'."
                ));
            }
        }
        i += 1;
    }
    if pending.is_open() {
        return Err(format!(
            "The prompt ends before naming the part for its last value or count. {PARTS_HELP}"
        ));
    }

    if let Some(last @ ("with" | "and" | "to" | "by" | "of" | "from" | "in" | "," | ":")) =
        tokens.last().map(Token::lower).as_deref()
    {
        return Err(format!(
            "The prompt ends with '{last}'. Name what follows it, or remove it."
        ));
    }

    if series && parallel {
        return Err(
            "Mixed series and parallel wiring is ambiguous. For series parts inside every \
                    branch, write '9V battery with two red LEDs in parallel, each with a 470 ohm \
                    resistor'. Otherwise write a JSON spec."
                .into(),
        );
    }
    if batteries.is_empty() {
        return Err("The circuit has no battery. Name one, such as 'a 9V battery'.".into());
    }
    let load_count: usize = loads.iter().map(|load| load.parts.len()).sum();
    if load_count == 0 && branches.is_none() {
        return Err("The circuit has only a battery. Name at least one other part.".into());
    }
    if parallel {
        parallel_circuit(&batteries, &loads, each, branches, all_branches)
    } else if each.is_some() {
        Err(
            "'each with' needs parallel branches. Write 'in parallel, each with ...', or list the \
             parts of a series circuit one by one."
                .into(),
        )
    } else if !series && order.len() > 2 {
        Err("I can't tell how the parts are connected. Add 'in series' or 'in parallel'.".into())
    } else {
        // Start at the battery and keep the order in which the parts were named.
        let first = order
            .iter()
            .position(|part| part.kind.name == "battery")
            .expect("checked above");
        order.rotate_left(first);
        Ok(build(&order[0], &[&order[1..]]))
    }
}

fn parallel_circuit(
    batteries: &[Part],
    loads: &[Mention],
    each: Option<Vec<Part>>,
    branches: Option<usize>,
    all_branches: bool,
) -> Result<Value, String> {
    if batteries.len() > 1 {
        return Err("Parallel prompts support one battery. Name one, or write a JSON spec.".into());
    }
    let parts: Vec<&Part> = loads.iter().flat_map(|load| &load.parts).collect();
    let shared = each.unwrap_or_default();
    let mut rungs: Vec<Vec<Part>> = parts.iter().map(|part| vec![(*part).clone()]).collect();
    if let Some(count) = branches {
        if !parts.is_empty() || shared.is_empty() {
            return Err(
                "Say what the branches contain with 'each', such as 'two parallel \
                        branches, each with a 470 ohm resistor and a red LED'."
                    .into(),
            );
        }
        rungs = vec![Vec::new(); count.min(MAX_PARTS + 1)];
    } else {
        // These usually belong to the whole circuit, and the wording cannot say which.
        if let Some(part) = parts
            .iter()
            .find(|part| matches!(part.kind.name, "switch" | "ammeter"))
        {
            return Err(format!(
                "I can't tell whether the {} belongs in one branch or beside the battery. Write a \
                 JSON spec for that circuit.",
                part.kind.name
            ));
        }
        if !all_branches && loads.len() > 1 && loads.iter().any(|load| load.several) {
            return Err(
                "I can't tell which parts are in parallel. If every part is its own \
                        branch, start with 'parallel circuit with ...'."
                    .into(),
            );
        }
        if !shared.is_empty() && parts.iter().any(|p| p.kind.name != parts[0].kind.name) {
            return Err(
                "I can't tell which parts 'each' covers. Use one kind of part before \
                        'each', or write a JSON spec."
                    .into(),
            );
        }
        if rungs.len() < 2 {
            return Err(
                "A parallel circuit needs at least two branches. Name another part, or \
                        write 'in series'."
                    .into(),
            );
        }
    }
    for rung in &mut rungs {
        rung.extend(shared.iter().cloned());
    }
    if rungs.iter().map(Vec::len).sum::<usize>() >= MAX_PARTS {
        return Err(format!(
            "Use at most {MAX_PARTS} parts, or write a JSON spec."
        ));
    }
    let rungs: Vec<&[Part]> = rungs.iter().map(Vec::as_slice).collect();
    Ok(build(&batteries[0], &rungs))
}

/// Wire every rung from the battery's positive pin back to its negative pin.
fn build(battery: &Part, rungs: &[&[Part]]) -> Value {
    let mut used: BTreeMap<&str, usize> = BTreeMap::new();
    let mut nodes = Vec::new();
    let mut add = |part: &Part| {
        let n = used.entry(part.kind.id).or_default();
        *n += 1;
        let id = format!("{}{n}", part.kind.id);
        nodes.push(json!({"id": id, "type": part.kind.name, "props": part.props}));
        id
    };
    let source = add(battery);
    let mut edges = Vec::new();
    for rung in rungs {
        let mut from = format!("{source}.positive");
        for part in *rung {
            let id = add(part);
            let [enter, leave] = part.kind.pins;
            edges.push(json!({"from": from, "to": format!("{id}.{enter}")}));
            from = format!("{id}.{leave}");
        }
        edges.push(json!({"from": from, "to": format!("{source}.negative")}));
    }
    json!({"domain": "electrical", "nodes": nodes, "edges": edges})
}
