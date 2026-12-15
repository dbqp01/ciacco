//! Offline, read-only TTML subset for music sidecars. Timings are absolute
//! media times (clock, seconds, milliseconds), never frames or ticks.
use super::{encode_lines, Line, Word, MAX_LINES, MAX_WORDS_PER_LINE};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

fn clock(value: &str) -> Option<u64> {
    fn digits(s: &str) -> Option<u64> {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse().ok())?
    }
    if let Some(ms) = value.strip_suffix("ms") {
        return digits(ms);
    }
    let (minutes, seconds) = if let Some(secs) = value.strip_suffix('s') {
        (0, secs)
    } else {
        let (rest, secs) = value.rsplit_once(':')?;
        let minutes = if let Some((h, m)) = rest.split_once(':') {
            digits(h)?
                .checked_mul(60)?
                .checked_add(digits(m).filter(|v| *v < 60)?)?
        } else {
            digits(rest)?
        };
        (minutes, secs)
    };
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, "0"));
    let secs = digits(whole)?;
    if (secs >= 60 && value.contains(':'))
        || fraction.is_empty()
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let n = fraction.len().min(3);
    minutes
        .checked_mul(60)?
        .checked_add(secs)?
        .checked_mul(1000)?
        .checked_add(digits(&fraction[..n])? * 10u64.pow((3 - n) as u32))
}

#[derive(Default)]
struct Timing {
    begin: Option<u64>,
    end: Option<u64>,
    annotation: bool,
}

fn timing(tag: &BytesStart<'_>) -> Option<Timing> {
    let mut result = Timing::default();
    for attribute in tag.attributes() {
        let attr = attribute.ok()?;
        let value = attr.value.as_ref();
        match attr.key.local_name().as_ref() {
            "begin" => result.begin = Some(clock(value)?),
            "end" => result.end = Some(clock(value)?),
            "role" if matches!(value, "x-bg" | "x-translation" | "x-roman") => {
                result.annotation = true
            }
            "timeContainer" if value != "par" => return None,
            "timeBase" if value != "media" => return None,
            _ => {}
        }
    }
    Some(result)
}

pub(super) fn parse(raw: &str, duration: u64) -> Option<String> {
    let mut reader = Reader::from_str(raw.trim_start_matches('\u{feff}'));
    reader.config_mut().expand_empty_elements = true;
    let mut lines = vec![];
    let mut line: Option<Line> = None;
    let mut span: Option<(usize, Timing)> = None;
    let mut depth = 0;
    let mut root = false;
    let mut body = false;
    for _ in 0..100_000 {
        match reader.read_event().ok()? {
            Event::Start(tag) => {
                depth += 1;
                if depth > 24 {
                    return None;
                }
                match tag.local_name().as_ref() {
                    "tt" if depth == 1 && !root => {
                        timing(&tag)?;
                        root = true;
                    }
                    _ if depth == 1 => return None,
                    "body" if depth == 2 => {
                        timing(&tag)?;
                        body = true;
                    }
                    _ if !body => {}
                    "div" if line.is_none() => {
                        timing(&tag)?;
                    }
                    "p" if line.is_none() => {
                        let t = timing(&tag)?;
                        line = Some(Line {
                            start_ms: t.begin?,
                            end_ms: t.end,
                            ..Default::default()
                        });
                    }
                    "span" if line.is_some() && span.is_none() => {
                        let t = timing(&tag)?;
                        // Never merge translations / secondary voices into the timed lead.
                        if t.annotation {
                            reader.read_to_end(tag.name()).ok()?;
                            depth -= 1;
                        } else {
                            span = Some((line.as_ref()?.text.len(), t));
                        }
                    }
                    "br" if line.is_some() => line.as_mut()?.text.push(' '),
                    _ => return None,
                }
            }
            Event::Text(text) if line.is_some() => {
                line.as_mut()?.text.push_str(text.as_ref());
            }
            Event::CData(data) if line.is_some() => {
                line.as_mut()?.text.push_str(data.as_ref());
            }
            Event::GeneralRef(reference) if line.is_some() => {
                let text = &mut line.as_mut()?.text;
                if let Some(ch) = reference.resolve_char_ref().ok()? {
                    text.push(ch);
                } else {
                    let name = reference.as_ref();
                    text.push_str(quick_xml::escape::resolve_xml_entity(name)?);
                }
            }
            Event::End(tag) => {
                if depth == 0 {
                    return None;
                }
                match tag.local_name().as_ref() {
                    "span" if body => {
                        let (offset, t) = span.take()?;
                        if let Some(begin) = t.begin {
                            let current = line.as_mut()?;
                            if current.words.len() >= MAX_WORDS_PER_LINE {
                                return None;
                            }
                            let text = current.text[offset..].trim();
                            if !text.is_empty() {
                                current.words.push(Word {
                                    text: text.into(),
                                    start_ms: begin,
                                    end_ms: t.end,
                                });
                            }
                        }
                    }
                    "p" if body => {
                        let mut current = line.take()?;
                        if lines.len() >= MAX_LINES {
                            return None;
                        }
                        current.text = current
                            .text
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ");
                        if !current.text.is_empty() {
                            lines.push(current);
                        }
                    }
                    "body" => body = false,
                    _ => {}
                }
                depth -= 1;
            }
            Event::DocType(_) | Event::PI(_) => return None,
            Event::Eof if depth == 0 && root => return encode_lines(&lines, duration, true),
            Event::Eof => return None,
            _ => {}
        }
    }
    None
}
