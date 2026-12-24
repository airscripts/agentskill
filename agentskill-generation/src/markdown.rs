//! Finds the parts of a document that can name something in the repository.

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

pub(crate) fn parts(content: &str) -> Parts {
    let mut parts = Parts::default();
    let mut text = String::new();
    let mut fence: Option<(char, usize)> = None;

    for line in content.lines() {
        let trimmed = line.trim_start();
        // A block in a list is indented, and one in a quote has a mark before it.
        let unquoted = trimmed.trim_start_matches(['>', ' ']);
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

        if let Some((opened_by, opened_length)) = fence {
            if is_fence && marker == opened_by && length >= opened_length && rest.is_empty() {
                fence = None;
            } else if let Some(block) = parts.blocks.last_mut() {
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

            fence = Some((marker, length));
            // Code and links do not reach over a block.
            read_text(&std::mem::take(&mut text), &mut parts);
            continue;
        }

        if line.trim().is_empty() {
            read_text(&std::mem::take(&mut text), &mut parts);
        } else {
            text.push_str(line);
            text.push('\n');
        }
    }

    read_text(&text, &mut parts);
    parts
}

fn read_text(text: &str, parts: &mut Parts) {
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

        match closing_backticks(after, length) {
            Some(end) => {
                parts.code.push(after[..end].trim().to_string());
                // Keeps the code out of the links, but not the link around the code.
                plain.push('_');
                rest = &after[end + length..];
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

fn closing_backticks(text: &str, length: usize) -> Option<usize> {
    let mut position = 0;

    while let Some(found) = text[position..].find('`') {
        let start = position + found;
        let count = text[start..]
            .chars()
            .take_while(|character| *character == '`')
            .count();

        if count == length {
            return Some(start);
        }

        position = start + count;
    }

    None
}

fn read_links(text: &str, links: &mut Vec<String>) {
    for (position, _) in text.match_indices("](") {
        let target = text[position + 2..].trim_start();

        let target = if let Some(bracketed) = target.strip_prefix('<') {
            bracketed.split_once('>').map(|(target, _)| target)
        } else {
            let end = closing_parenthesis(target);

            // A title can follow the target.
            end.and_then(|end| target[..end].split_whitespace().next())
        };

        links.extend(target.map(str::to_string));
    }

    for line in text.lines() {
        // [name]: target
        if let Some((name, target)) = line.trim_start().split_once("]:")
            && name.starts_with('[')
            && !name.starts_with("[^")
            && let Some(target) = target.split_whitespace().next()
        {
            links.push(target.trim_matches(['<', '>']).to_string());
        }
    }
}

fn closing_parenthesis(text: &str) -> Option<usize> {
    let mut depth = 0;

    for (position, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(position),
            ')' => depth -= 1,
            _ => {}
        }
    }

    None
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
    fn a_single_backtick_does_not_turn_the_rest_into_code() {
        let found = parts("An open ` here.\n\nThen `code` and text.\n");

        assert_eq!(found.code, ["code"]);
    }
}
