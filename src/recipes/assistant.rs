//! An assistant may arrange existing native parts. Any new capability belongs
//! in the native renderer and provider, never in this wire format.
use super::{Arrangement, Finish, Kind, Part, Recipe, TimerFace};
use serde::Deserialize;
use serde_json::json;

pub const MAX_RESPONSE: usize = 4096;
pub const MAX_DESCRIPTION: usize = 500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    name: String,
    parts: Vec<Part>,
    #[serde(default)]
    caption: String,
    compact: Option<Arrangement>,
    wide: Option<Arrangement>,
    finish: Option<Finish>,
    timer_face: Option<TimerFace>,
}

/// Include only layout choices, even when refining a personal design. Live
/// readings, account details, saved captions and identifiers stay on device.
pub fn prompt(recipe: &Recipe, instruction: &str) -> String {
    let kind = recipe.kind;
    let rules = match kind {
        Kind::System => "Include at least one metric. The first metric is the main reading.",
        Kind::Notes => "Include note_header and note. Both layouts must be stack.",
        Kind::Devices => "Include devices_header and batteries. Both layouts must be stack.",
        _ => "",
    };
    let required = if kind == Kind::System {
        String::new()
    } else {
        format!("Include {}. ", json!(kind.primary()))
    };
    let finish = if recipe.tool() {
        "Optional finish: tidal, paper or carbon. "
    } else {
        ""
    };
    let face = if kind == Kind::Focus {
        "Optional timer_face: ring or digits. "
    } else {
        ""
    };
    let current = json!({"parts":recipe.parts,"compact":recipe.compact,"wide":recipe.wide,
        "finish":recipe.finish,"timer_face":recipe.timer_face});
    format!(
        "Design a Halcyon {} widget with existing native parts. Do not use tools, files, commands, code or the web. \
         Return only one JSON object. Fields: name (short string, up to 80 bytes), parts (1 to 8 distinct strings, in display order), \
         caption (single line, up to 120 bytes, include the caption part to show it), \
         compact and wide (both stack or split). {finish}{face}No extra fields. \
         Allowed parts: {}. {required}{rules}\nCurrent layout: {current}\nUser request: {}",
        kind.title(),
        json!(kind.parts()),
        json!(
            instruction
                .trim()
                .chars()
                .take(MAX_DESCRIPTION)
                .collect::<String>()
        )
    )
}

pub fn parse(base: &Recipe, output: &str) -> Result<Recipe, String> {
    if output.len() > MAX_RESPONSE {
        return Err("The response is too long. Ask for just the widget JSON.".into());
    }
    let source = output.trim();
    // Accept exactly one fenced block, never text that merely contains JSON.
    let source = source
        .strip_prefix("```json")
        .or_else(|| source.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(source)
        .trim();
    let p: Proposal = serde_json::from_str(source).map_err(|_| {
        format!(
            "Expected a {} design. Copy the prompt again and paste only the JSON response.",
            base.kind.title()
        )
    })?;
    let mut next = base.clone();
    next.name = p.name.trim().to_owned();
    next.caption = p.caption;
    next.parts = p.parts;
    next.compact = p.compact.unwrap_or(base.compact);
    next.wide = p.wide.unwrap_or(base.wide);
    next.finish = p.finish;
    next.timer_face = p.timer_face;
    next.seal();
    next.validate()?;
    Ok(next)
}

pub mod cli;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_all_eight_kinds_and_keeps_local_identity() {
        for kind in Kind::ALL {
            let mut r = Recipe::starter(kind);
            r.name = "PRIVATE TITLE".into();
            r.caption = "PRIVATE CAPTION".into();
            r.seal();
            let q = prompt(&r, "Two columns on larger screens");
            for private in [&r.name, &r.caption, &r.revision, &r.id] {
                assert!(!q.contains(private));
            }
            let answer = json!({"name":"At a glance","parts":r.parts,"compact":r.compact,"wide":r.wide,
                "finish":r.finish,"timer_face":r.timer_face});
            let changed = parse(&r, &answer.to_string()).unwrap();
            assert_eq!(changed.kind, r.kind);
            assert_eq!(changed.id, r.id);
            assert_ne!(changed.revision, r.revision);
            assert_eq!(changed.name, "At a glance");
            changed.validate().unwrap();
        }
    }
    #[test]
    fn only_native_layout_fields_and_compatible_parts_are_accepted() {
        let r = Recipe::starter(Kind::System);
        let valid = json!({"name":"Battery","parts":["power","cpu","memory"],"wide":"split"});
        let fenced = format!("```json\n{valid}\n```");
        let d = parse(&r, &fenced).unwrap();
        assert_eq!(d.primary(), Part::Power);
        assert_eq!(d.wide, Arrangement::Split);
        for field in [
            "id", "revision", "kind", "url", "script", "command", "provider", "html", "env",
        ] {
            let mut invalid = valid.clone();
            invalid[field] = json!("unknown");
            assert!(parse(&r, &invalid.to_string()).is_err());
        }
        for parts in [
            json!(["cpu", "cpu"]),
            json!(["cpu", "note"]),
            json!(["space"]),
            json!(["custom"]),
            json!([]),
        ] {
            let mut invalid = valid.clone();
            invalid["parts"] = parts;
            assert!(parse(&r, &invalid.to_string()).is_err());
        }
        assert!(parse(&r, &format!("{}{}", valid, valid)).is_err());
        assert!(parse(&r, &" ".repeat(MAX_RESPONSE + 1)).is_err());
    }
}
