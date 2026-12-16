use super::{html_popover, is_connected, Handle, ACTIVE, DOM};
use cssparser::{Parser, ParserInput, Token};

#[derive(Clone, Copy)]
enum FocusPseudo {
    Focus,
    FocusWithin,
}

fn focus_kind(name: &str) -> Option<FocusPseudo> {
    if name.eq_ignore_ascii_case("focus") || name.eq_ignore_ascii_case("focus-visible") {
        Some(FocusPseudo::Focus)
    } else if name.eq_ignore_ascii_case("focus-within") {
        Some(FocusPseudo::FocusWithin)
    } else {
        None
    }
}

fn pseudo_ranges<'i>(
    input: &mut Parser<'i, '_>,
    ranges: &mut Vec<(usize, usize, FocusPseudo)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    let mut colon: Option<usize> = None;
    let mut double_colon = false;
    while !input.is_exhausted() {
        let position = input.position().byte_index();
        let token = input.next_including_whitespace_and_comments()?.clone();
        match token {
            Token::Colon => {
                double_colon = colon.is_some();
                colon = if double_colon { None } else { Some(position) };
            }
            Token::Ident(ref name) => {
                if let (false, Some(start), Some(kind)) = (double_colon, colon, focus_kind(name)) {
                    ranges.push((start, input.position().byte_index(), kind));
                }
                colon = None;
                double_colon = false;
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                colon = None;
                double_colon = false;
                let _ = input.parse_nested_block(|nested| pseudo_ranges(nested, ranges));
            }
            Token::Comment(_) => (),
            _ => {
                colon = None;
                double_colon = false;
            }
        }
    }
    Ok(())
}

pub(super) fn applies(source: &str) -> bool {
    if !source.contains('\\') && !source.to_ascii_lowercase().contains("focus") {
        return false;
    }
    let mut input = ParserInput::new(source);
    let mut parser = Parser::new(&mut input);
    let mut ranges = Vec::new();
    let _ = pseudo_ranges(&mut parser, &mut ranges);
    !ranges.is_empty()
}

pub(super) fn selector(anchor: Handle, source: &str) -> String {
    let mut input = ParserInput::new(source);
    let mut parser = Parser::new(&mut input);
    let mut ranges = Vec::new();
    let _ = pseudo_ranges(&mut parser, &mut ranges);
    if ranges.is_empty() {
        return source.to_owned();
    }
    let active = ACTIVE.with(|a| *a.borrow());
    let (focus_sel, within_sel) = DOM.with(|dom| {
        let dom = dom.borrow();
        let dom = dom.as_ref().unwrap();
        let tree = &dom.tree;
        let root = html_popover::selector_root(tree, anchor);
        let replacement = |paths: Vec<String>| {
            if paths.is_empty() {
                ":not(*)".to_owned()
            } else {
                format!(":is({})", paths.join(","))
            }
        };
        let mut focus_paths = Vec::new();
        let mut within_paths = Vec::new();
        if let Some(h) = active
            .filter(|&h| is_connected(tree, h) && html_popover::selector_root(tree, h) == root)
        {
            if tree.node_type_id(h) == 1 {
                focus_paths.push(html_popover::selector_path(tree, h));
            }
            let mut cur = Some(h);
            while let Some(node) = cur {
                if tree.node_type_id(node) == 1 {
                    within_paths.push(html_popover::selector_path(tree, node));
                }
                cur = tree.parent(node);
            }
        }
        (replacement(focus_paths), replacement(within_paths))
    });
    let mut result = String::new();
    let mut start = 0;
    for (from, to, kind) in ranges {
        result.push_str(&source[start..from]);
        result.push_str(match kind {
            FocusPseudo::Focus => &focus_sel,
            FocusPseudo::FocusWithin => &within_sel,
        });
        start = to;
    }
    result.push_str(&source[start..]);
    result
}
