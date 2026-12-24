//! Finds the parts of a document that can name something in the repository.
use std::collections::HashMap;

/// The code and the links of a document, without its comments.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Parts {
    /// The text between backticks, in a sentence.
    pub(crate) code: Vec<String>,
    pub(crate) blocks: Vec<Block>,
    /// The targets of links and images.
    pub(crate) links: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) language: String,
    pub(crate) lines: Vec<String>,
}

/// A block of code that has begun.
struct Fence {
    marker: char,
    length: usize,
    is_quoted: bool,
}

pub(crate) fn parts(content: &str) -> Parts {
    let mut parts = Parts::default();
    let mut text = String::new();
    let mut fence: Option<Fence> = None;

    for line in content.lines() {
        // A block in a list is indented, and one in a quote has a mark before each line.
        let is_quoted = line.trim_start().starts_with('>');
        let unquoted = line.trim_start().trim_start_matches(['>', ' ']);
        let marker = unquoted.chars().next().unwrap_or_default();
        let length = unquoted
            .chars()
            .take_while(|other| *other == marker)
            .count();

        let is_fence = matches!(marker, '`' | '~') && length >= 3;
        let rest = if is_fence {
            unquoted[length..].trim()
        } else {
            ""
        };

        // The end of a quote ends the block in it.
        if fence
            .as_ref()
            .is_some_and(|open| open.is_quoted && !is_quoted)
        {
            fence = None;
        }

        if let Some(open) = &fence {
            if is_fence && marker == open.marker && length >= open.length && rest.is_empty() {
                fence = None;
            } else if let Some(block) = parts.blocks.last_mut() {
                let line = if open.is_quoted { unquoted } else { line };

                block.lines.push(line.to_string());
            }

            continue;
        }

        if is_fence && !(marker == '`' && rest.contains('`')) {
            let language = rest.split([' ', ',', '{']).next().unwrap_or_default();

            parts.blocks.push(Block {
                language: language.to_ascii_lowercase(),
                lines: Vec::new(),
            });

            fence = Some(Fence {
                marker,
                length,
                is_quoted,
            });

            // Code and links do not reach over a block.
            read_text(&std::mem::take(&mut text), &mut parts);
            continue;
        }

        if unquoted.is_empty() {
            read_text(&std::mem::take(&mut text), &mut parts);
        } else {
            text.push_str(if is_quoted { unquoted } else { line });
            text.push('\n');
        }
    }

    read_text(&text, &mut parts);
    parts
}

fn read_text(text: &str, parts: &mut Parts) {
    let closings = closing_backticks(text);
    let mut plain = String::new();
    let mut rest = text;

    while let Some(start) = rest.find(['`', '<']) {
        plain.push_str(&rest[..start]);
        rest = &rest[start..];

        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }

        if rest.starts_with('<') {
            plain.push('<');
            rest = &rest[1..];
            continue;
        }

        let length = rest
            .chars()
            .take_while(|character| *character == '`')
            .count();
        let after = &rest[length..];

        match closings.get(&(text.len() - rest.len())) {
            Some(end) => {
                parts
                    .code
                    .push(text[text.len() - after.len()..*end].trim().to_string());
                // Keeps the code out of the links, but not the link around the code.
                plain.push('_');
                rest = &text[end + length..];
            }
            None => {
                plain.push('_');
                rest = after;
            }
        }
    }

    plain.push_str(rest);
    read_links(&plain, &mut parts.links);
}

/// For each run of backticks, where the next run of the same length starts.
fn closing_backticks(text: &str) -> HashMap<usize, usize> {
    let mut closings = HashMap::new();
    let mut open = HashMap::new();
    let mut position = 0;

    while let Some(found) = text[position..].find('`') {
        let start = position + found;
        let length = text[start..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();

        if let Some(before) = open.insert(length, start) {
            closings.insert(before, start);
        }

        position = start + length;
    }

    closings
}

fn read_links(text: &str, links: &mut Vec<String>) {
    for (position, _) in text.match_indices("](") {
        let rest = text[position + 2..].trim_start();

        // A target stops at the next link at the latest, so no text is read twice.
        let found = if rest.starts_with('<') {
            bracketed_target(rest)
        } else {
            plain_target(rest)
        };

        if let Some((target, after)) = found
            && (after.starts_with(')') || is_title(after))
        {
            links.push(target.to_string());
        }
    }

    for line in text.lines() {
        // [name]: target "Title"
        let Some((name, rest)) = line.trim_start().split_once("]:") else {
            continue;
        };

        if !name.starts_with('[') || name.starts_with("[^") {
            continue;
        }

        let rest = rest.trim();

        let found = if rest.starts_with('<') {
            bracketed_target(rest)
        } else {
            Some(rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len())))
        };

        // "[Note]: use tabs" is a sentence.
        if let Some((target, after)) = found
            && (after.is_empty() || is_title(after))
        {
            links.push(target.to_string());
        }
    }
}

/// The text between `<` and `>`, and what follows.
fn bracketed_target(text: &str) -> Option<(&str, &str)> {
    let inside = text.strip_prefix('<')?;
    let end = inside.find(['>', '<', '\n'])?;

    inside[end..]
        .strip_prefix('>')
        .map(|after| (&inside[..end], after))
}

/// The text up to a space or the closing parenthesis, and what follows.
fn plain_target(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0_usize;
    let mut before = ' ';

    for (position, character) in text.char_indices() {
        match character {
            '(' if before == ']' => return None,
            '(' => depth += 1,
            ')' if depth == 0 => return Some(text.split_at(position)),
            ')' => depth -= 1,
            _ if character.is_whitespace() => return Some(text.split_at(position)),
            _ => {}
        }

        before = character;
    }

    None
}

/// Whether a title or nothing but space follows a target.
fn is_title(after: &str) -> bool {
    let trimmed = after.trim_start();

    trimmed.len() < after.len() && trimmed.starts_with(['"', '\'', '(', ')'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_code_blocks_and_links() {
        let found = parts(
            "A `one` and ``two ` two`` [`text`](a/b.md#part \"Title\") <!-- `no` [x](no.md) -->\n\n\
             ```bash\nmake `test`\n[x](no.md)\n```\n\n\
             - ![image](<c d.png>) [round](e_(f).md)\n\n  ~~~\n  plain\n  ~~~\n\n[name]: g.md\n\n[^1]: Note.\n",
        );

        assert_eq!(found.code, ["one", "two ` two", "text"]);
        assert_eq!(found.links, ["a/b.md#part", "c d.png", "e_(f).md", "g.md"]);
        assert_eq!(found.blocks.len(), 2);
        assert_eq!(found.blocks[0].language, "bash");
        assert_eq!(found.blocks[0].lines, ["make `test`", "[x](no.md)"]);
        assert_eq!(found.blocks[1].language, "");
    }

    #[test]
    fn reads_quotes_and_only_whole_definitions() {
        let found = parts(
            "> ```sh\n> make a\n> ```\n> [q](q.md)\n\n> ```sh\n> make b\nAfter `code`.\n\n\
             [b]: <docs/my file.md>\n[Note]: e.g. use tabs\n[t]: t.md \"Title\"\n\n\
             [x](a b) [y](y.md 'Title') [z](z.md )\n",
        );

        assert_eq!(found.blocks[0].lines, ["make a"]);
        assert_eq!(found.blocks[1].lines, ["make b"]);
        assert_eq!(found.code, ["code"]);
        assert_eq!(
            found.links,
            ["q.md", "docs/my file.md", "t.md", "y.md", "z.md"]
        );
    }

    #[test]
    fn a_single_backtick_does_not_turn_the_rest_into_code() {
        let found = parts("An open ` here.\n\nThen `code` and text.\n");

        assert_eq!(found.code, ["code"]);
    }
}
