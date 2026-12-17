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
    #[cfg(test)]
    super::SELECTOR_WORK.with(|work| work.transforms.set(work.transforms.get() + 1));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_handles_focus_variants_escapes_quotes_and_pseudo_elements() {
        assert!(applies("button:focus"));
        assert!(applies("button:FOCUS-VISIBLE"));
        assert!(applies(".dialog:focus-within"));
        assert!(applies(":is(a, button:focus)"));
        assert!(applies("input:not(:focus-within)"));
        assert!(applies("div:/*comment*/focus"));
        assert!(applies(r"button:\66 ocus"));
        assert!(!applies("div"));
        assert!(!applies(r#"div[data-label=":focus"]"#));
        assert!(!applies("div::focus"));
        assert!(!applies("div::before"));
        assert!(!applies("div:focus-other"));
        // Malformed selectors must not panic.
        assert!(!applies("div[unclosed=\":focus"));
        assert!(applies(":is(button:focus"));
    }

    #[test]
    fn browser_focus_selectors_style_epoch_and_jsdom_button() {
        super::super::tests::init_v8();
        let isolate = &mut super::super::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        super::super::install_independent_html(
            scope,
            "<!doctype html><body><div id='wrap'><button id='btn'>Hi</button><input id='inp'/></div></body>",
        );
        let eval = |scope: &mut v8::PinScope, code: &str| -> String {
            v8::tc_scope!(let scope, scope);
            let source = v8::String::new(scope, code).unwrap();
            v8::Script::compile(scope, source, None)
                .and_then(|script| script.run(scope))
                .expect("eval")
                .to_rust_string_lossy(scope)
        };
        let epoch_before = super::super::host_style_revisions().1;
        eval(
            scope,
            r#"(() => {
              const wrap = document.getElementById('wrap');
              const btn = document.getElementById('btn');
              if (btn.matches(':focus') || wrap.matches(':focus-within')) throw new Error('unexpected initial focus');
              btn.focus();
              if (!btn.matches(':focus') || !btn.matches(':focus-visible')) throw new Error('expected :focus on btn');
              if (!wrap.matches(':focus-within') || document.querySelector(':focus') !== btn) throw new Error('expected :focus-within on wrap');
              if (!wrap.matches(':is(div:focus-within)')) throw new Error('expected nested :is(:focus-within)');
              return 'ok';
            })()"#,
        );
        let epoch_focused = super::super::host_style_revisions().1;
        assert_ne!(
            epoch_before, epoch_focused,
            "focus() must bump STYLE_STATE_EPOCH"
        );
        eval(
            scope,
            r#"(() => {
              const wrap = document.getElementById('wrap');
              const btn = document.getElementById('btn');
              const inp = document.getElementById('inp');
              inp.focus();
              if (btn.matches(':focus') || !inp.matches(':focus')) throw new Error('expected focus transfer');
              inp.blur();
              if (inp.matches(':focus') || wrap.matches(':focus-within')) throw new Error('expected cleared focus after blur');
              return 'ok';
            })()"#,
        );
        let epoch_blurred = super::super::host_style_revisions().1;
        assert_ne!(
            epoch_focused, epoch_blurred,
            "blur() must bump STYLE_STATE_EPOCH"
        );

        let chrome_border = eval(
            scope,
            "getComputedStyle(document.getElementById('btn')).borderWidth",
        );
        assert_eq!(chrome_border, "2px");
        super::super::set_computed_style_mode(scope, super::super::ComputedStyleMode::Jsdom);
        let jsdom_border = eval(
            scope,
            "getComputedStyle(document.getElementById('btn')).borderWidth",
        );
        assert_eq!(jsdom_border, "");
    }
}
