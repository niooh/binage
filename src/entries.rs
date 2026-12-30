use crate::{manifest::Manifest, util};
use std::io::IsTerminal;

pub struct Entry {
    pub name: String,
    pub location: String,
}

pub fn collect(manifest: &Manifest) -> Vec<Entry> {
    let mut entries = Vec::new();

    for (name, value) in &manifest.binaries {
        let location = if util::is_external_binary(value) {
            value.clone()
        } else {
            format!("bin/{value}")
        };

        entries.push(Entry {
            name: name.clone(),
            location,
        });
    }

    for (package_name, package) in &manifest.packages {
        for (name, relative) in &package.entries {
            entries.push(Entry {
                name: name.clone(),
                location: format!("packages/{package_name}/{relative}"),
            });
        }
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));

    entries
}

pub fn print(entries: &[Entry], query: Option<&str>) {
    if entries.is_empty() {
        println!("No installed commands.");
        return;
    }

    let use_color = std::io::stdout().is_terminal();
    let name_width = entries
        .iter()
        .map(|entry| entry.name.chars().count())
        .max()
        .unwrap_or(4)
        .max(20);

    if use_color {
        println!("\x1b[34m{:<name_width$} LOCATION\x1b[0m", "NAME");
    } else {
        println!("{:<name_width$} LOCATION", "NAME");
    }

    for entry in entries {
        let name = match query {
            Some(query) => highlight_matches(&entry.name, query, use_color),
            None => entry.name.clone(),
        };

        let padding = name_width.saturating_sub(entry.name.chars().count());

        println!("{}{} {}", name, " ".repeat(padding), entry.location);
    }
}

fn highlight_matches(name: &str, query: &str, use_color: bool) -> String {
    let lower_name = name.to_ascii_lowercase();
    let lower_query = query.to_ascii_lowercase();

    if lower_query.is_empty() {
        return name.to_string();
    }

    let mut result = String::new();
    let mut remaining = 0;

    while let Some(pos) = lower_name[remaining..].find(&lower_query) {
        let start = remaining + pos;
        let end = start + lower_query.len();

        result.push_str(&name[remaining..start]);
        if use_color {
            result.push_str("\x1b[1m");
        }
        result.push_str(&name[start..end]);
        if use_color {
            result.push_str("\x1b[0m");
        }

        remaining = end;
    }

    result.push_str(&name[remaining..]);

    result
}
