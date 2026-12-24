/// A release's notes without a first heading that only says what the
/// window around them already says. The Release workflow starts the
/// notes with `## What's new in 0.0.8`; under the dialog's own title
/// (What is new in Sue 0.0.8) and the card's (Sue 0.0.8 is out) that
/// read twice.
fn notes_body(notes: &str) -> &str {
    let text = notes.trim_start();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let title = first
        .trim()
        .trim_start_matches('#')
        .trim()
        .to_lowercase()
        .replace('\u{2019}', "'");
    let says_new = title.starts_with("what's new") || title.starts_with("what is new");
    if first.trim_start().starts_with('#') && says_new {
        rest.trim_start()
    } else {
        text
    }
}

/// Release notes as GitHub writes them, read plainly: headings, lists,
/// paragraphs and code, with the marks of bold, code and links taken off.
fn markdown(ui: &mut egui::Ui, theme: &Theme, text: &str) {
    let mut fenced = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            code(ui, theme, line);
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(theme.space(Space::S4));
            continue;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && trimmed[hashes..].starts_with(' ') {
            let role = if hashes <= 2 {
                TextRole::Heading
            } else {
                TextRole::Title
            };
            ui.add_space(theme.space(Space::S4));
            ui.add(
                Label::new(
                    RichText::new(plain(trimmed[hashes..].trim()))
                        .font(theme.text_font(role))
                        .color(theme.text),
                )
                .wrap(),
            );
            continue;
        }
        let item = ["- ", "* ", "+ "]
            .iter()
            .find_map(|mark| trimmed.strip_prefix(mark));
        let body = |ui: &mut egui::Ui, words: String| {
            ui.add(
                Label::new(
                    RichText::new(words)
                        .font(theme.text_font(TextRole::Body))
                        .color(theme.text),
                )
                .wrap(),
            );
        };
        if let Some(rest) = item {
            let depth = (line.len() - line.trim_start().len()) as f32;
            ui.horizontal_top(|ui| {
                ui.add_space(depth * theme.space(Space::S3));
                let size = vec2(
                    theme.space(Space::S5),
                    theme.text_size(TextRole::Body) + theme.space(Space::S2),
                );
                let (dot, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().dot_filled(dot.center(), theme.space(Space::S1), theme.text_muted());
                body(ui, plain(rest));
            });
        } else {
            body(ui, plain(trimmed));
        }
    }
}

/// `text` without Markdown's inline marks: `**bold**`, `code` and
/// `[links](to)` read as their words.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let link = after.find("](").and_then(|middle| {
            after[middle + 2..]
                .find(')')
                .map(|end| (middle, middle + 2 + end))
        });
        if let Some((middle, end)) = link {
            out.push_str(&rest[..start]);
            out.push_str(&after[..middle]);
            rest = &after[end + 1..];
        } else {
            out.push_str(&rest[..=start]);
            rest = after;
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

/// How Sue names itself to GitHub.
fn user_agent() -> String {
    format!("Sue/{SUE_VERSION}")
}

