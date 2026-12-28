use std::sync::OnceLock;

const THIRD_PARTY_NOTICES_MD: &str = include_str!("../licenses/THIRD_PARTY_NOTICES.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateNotice {
    pub name: String,
    pub version: String,
    pub license: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulletNotice {
    pub name: String,
    pub detail: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseText {
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedNotices {
    pub intro: String,
    pub crates: Vec<CrateNotice>,
    pub fonts: Vec<BulletNotice>,
    pub build_tools: Vec<BulletNotice>,
    pub license_texts: Vec<LicenseText>,
}

pub fn bundled_notices() -> &'static ParsedNotices {
    static PARSED: OnceLock<ParsedNotices> = OnceLock::new();
    PARSED.get_or_init(|| parse_notices(THIRD_PARTY_NOTICES_MD))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Intro,
    Crates,
    Fonts,
    BuildTools,
    FullTexts,
}

pub fn parse_notices(markdown: &str) -> ParsedNotices {
    let mut section = Section::Intro;
    let mut intro_lines: Vec<&str> = Vec::new();
    let mut crates: Vec<CrateNotice> = Vec::new();
    let mut fonts: Vec<BulletNotice> = Vec::new();
    let mut build_tools: Vec<BulletNotice> = Vec::new();
    let mut license_texts: Vec<LicenseText> = Vec::new();

    let mut current_license_title: Option<String> = None;
    let mut current_license_body: Vec<&str> = Vec::new();

    let flush_license =
        |title: &mut Option<String>, body: &mut Vec<&str>, out: &mut Vec<LicenseText>| {
            if let Some(t) = title.take() {
                let text = body.join("\n").trim().to_owned();
                if !text.is_empty() {
                    out.push(LicenseText {
                        title: t,
                        body: text,
                    });
                }
                body.clear();
            }
        };

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        if trimmed.starts_with("# ") && section == Section::Intro {
            continue;
        }

        if let Some(h2) = trimmed.strip_prefix("## ") {
            flush_license(
                &mut current_license_title,
                &mut current_license_body,
                &mut license_texts,
            );
            let lower = h2.to_ascii_lowercase();
            section = if lower.contains("runtime crate") {
                Section::Crates
            } else if lower.contains("font") {
                Section::Fonts
            } else if lower.contains("development") || lower.contains("build-time") {
                Section::BuildTools
            } else {
                Section::FullTexts
            };
            continue;
        }

        if section == Section::FullTexts
            && let Some(h3) = trimmed.strip_prefix("### ")
        {
            flush_license(
                &mut current_license_title,
                &mut current_license_body,
                &mut license_texts,
            );
            current_license_title = Some(h3.trim().to_owned());
            continue;
        }

        match section {
            Section::Intro => {
                if !trimmed.is_empty() && trimmed != "---" {
                    intro_lines.push(trimmed);
                }
            }
            Section::Crates => {
                if let Some(entry) = parse_crate_table_row(trimmed) {
                    crates.push(entry);
                }
            }
            Section::Fonts => {
                if let Some(item) = trimmed.strip_prefix("- ") {
                    fonts.push(parse_bullet_notice(item));
                }
            }
            Section::BuildTools => {
                if let Some(item) = trimmed.strip_prefix("- ") {
                    build_tools.push(parse_bullet_notice(item));
                }
            }
            Section::FullTexts => {
                if current_license_title.is_some() {
                    current_license_body.push(line);
                }
            }
        }
    }

    flush_license(
        &mut current_license_title,
        &mut current_license_body,
        &mut license_texts,
    );

    ParsedNotices {
        intro: intro_lines.join(" "),
        crates,
        fonts,
        build_tools,
        license_texts,
    }
}

fn parse_crate_table_row(line: &str) -> Option<CrateNotice> {
    if !line.starts_with('|') || !line.ends_with('|') {
        return None;
    }
    let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
    if cells.len() < 4 {
        return None;
    }
    // Skip table header and separator rows.
    if cells[0].eq_ignore_ascii_case("crate") || cells[0].chars().all(|c| c == '-' || c == ':') {
        return None;
    }

    let name = cells[0].trim_matches('`').trim().to_owned();
    let version = cells[1].to_owned();
    let license = cells[2].to_owned();
    let url = cells[3].to_owned();
    if name.is_empty() {
        return None;
    }
    Some(CrateNotice {
        name,
        version,
        license,
        url,
    })
}

fn parse_bullet_notice(item: &str) -> BulletNotice {
    let trimmed = item.trim();
    // Extract optional trailing "(https://...)" URL.
    let (without_url, url) = if let Some(idx) = trimmed.rfind("(http") {
        if let Some(end) = trimmed[idx..].find(')') {
            let url_str = trimmed[idx + 1..idx + end].trim().to_owned();
            let before = trimmed[..idx].trim();
            (before, Some(url_str))
        } else {
            (trimmed, None)
        }
    } else {
        (trimmed, None)
    };

    if let Some((left, right)) = without_url.split_once(" — ") {
        BulletNotice {
            name: left.trim().to_owned(),
            detail: right.trim().to_owned(),
            url,
        }
    } else if let Some((left, right)) = without_url.split_once(" - ") {
        BulletNotice {
            name: left.trim().to_owned(),
            detail: right.trim().to_owned(),
            url,
        }
    } else {
        BulletNotice {
            name: without_url.to_owned(),
            detail: String::new(),
            url,
        }
    }
}

/// Short readable host label for upstream repository links (e.g. "GitHub", "crates.io").
pub fn short_url_label(url: &str) -> &str {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .strip_prefix("www.")
        .unwrap_or_else(|| without_scheme.split('/').next().unwrap_or(without_scheme));

    if host.eq_ignore_ascii_case("github.com") {
        "GitHub"
    } else if host.eq_ignore_ascii_case("gitlab.com") {
        "GitLab"
    } else if host.eq_ignore_ascii_case("codeberg.org") {
        "Codeberg"
    } else if host.eq_ignore_ascii_case("crates.io") {
        "crates.io"
    } else if host.is_empty() {
        "Link"
    } else {
        host
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_third_party_notices_parse_completely() {
        let notices = bundled_notices();
        assert!(
            notices.intro.contains("MIT License"),
            "expected MIT intro text"
        );
        assert!(
            notices.crates.len() >= 100,
            "expected all bundled runtime crates, got {}",
            notices.crates.len()
        );
        assert!(notices.crates.iter().any(|c| c.name == "eframe"));
        assert!(notices.crates.iter().any(|c| c.name == "egui_plot"));
        assert!(
            notices
                .crates
                .iter()
                .all(|c| !c.name.contains('`') && !c.version.is_empty() && !c.license.is_empty())
        );

        assert_eq!(notices.fonts.len(), 3);
        assert!(
            notices.fonts[0]
                .url
                .as_deref()
                .is_some_and(|u| u.starts_with("https://"))
        );
        assert!(!notices.build_tools.is_empty());

        assert!(
            notices.license_texts.len() >= 8,
            "expected full license texts, got {}",
            notices.license_texts.len()
        );
        assert!(
            notices.license_texts.iter().any(
                |l| l.title == "MIT License" && l.body.contains("Permission is hereby granted")
            )
        );
        assert!(
            notices
                .license_texts
                .iter()
                .any(|l| l.title == "Apache License 2.0" && l.body.contains("Version 2.0"))
        );
        assert!(
            notices
                .license_texts
                .iter()
                .any(|l| l.title.contains("OFL.txt") && l.body.contains("SIL OPEN FONT LICENSE"))
        );
    }

    #[test]
    fn short_url_labels_extract_clean_hosts() {
        assert_eq!(short_url_label("https://github.com/emilk/egui"), "GitHub");
        assert_eq!(short_url_label("https://crates.io/crates/foo"), "crates.io");
        assert_eq!(
            short_url_label("https://ubuntu.com/legal/font-licence"),
            "ubuntu.com"
        );
    }
}
