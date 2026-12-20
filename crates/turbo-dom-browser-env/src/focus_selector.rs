//! `:focus`, `:focus-visible` and `:focus-within`, matched live against the focused element.
//!
//! The core selector engine treats user-action pseudos as never matching (the static resting
//! state). The host owns focus, so each pseudo is rewritten before the query into an `:is()`
//! of structural paths to the nodes that match now, or `:not(*)` when none does. Like Chrome,
//! `:focus-visible` follows `:focus`: script focus (the only focus here) shows the ring.
use super::*;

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

fn ranges<'i, 't>(
    input: &mut cssparser::Parser<'i, 't>,
    out: &mut Vec<(usize, usize, FocusPseudo)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    use cssparser::Token;
    let mut colon = None;
    let mut double = false;
    while !input.is_exhausted() {
        let at = input.position().byte_index();
        match input.next_including_whitespace_and_comments()?.clone() {
            Token::Colon => {
                double = colon.is_some();
                colon = if double { None } else { Some(at) };
            }
            Token::Ident(name) => {
                if let (false, Some(start), Some(kind)) = (double, colon, focus_kind(&name)) {
                    out.push((start, input.position().byte_index(), kind));
                }
                colon = None;
                double = false;
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                input.parse_nested_block(|nested| ranges(nested, out))?;
                colon = None;
                double = false;
            }
            Token::Comment(_) => (),
            _ => {
                colon = None;
                double = false;
            }
        }
    }
    Ok(())
}

fn pseudo_ranges(source: &str) -> Vec<(usize, usize, FocusPseudo)> {
    let mut input = cssparser::ParserInput::new(source);
    let mut parser = cssparser::Parser::new(&mut input);
    let mut out = Vec::new();
    let _ = ranges(&mut parser, &mut out);
    out
}

pub(super) fn applies(source: &str) -> bool {
    !pseudo_ranges(source).is_empty()
}

fn replacement(tree: &Tree, nodes: &[Handle]) -> String {
    if nodes.is_empty() {
        return ":not(*)".to_owned();
    }
    let paths: Vec<String> = nodes
        .iter()
        .map(|&node| html_popover::selector_path(tree, node))
        .collect();
    format!(":is({})", paths.join(","))
}

/// The elements `:focus` matches (the focused one) and `:focus-within` matches (it and its
/// ancestors), when `active` is connected and in the tree `anchor` belongs to.
fn matching(tree: &Tree, anchor: Handle, active: Option<Handle>) -> (Vec<Handle>, Vec<Handle>) {
    let root = html_popover::selector_root(tree, anchor);
    let Some(active) = active.filter(|&node| {
        is_connected(tree, node)
            && tree.node_type_id(node) == 1
            && html_popover::selector_root(tree, node) == root
    }) else {
        return (Vec::new(), Vec::new());
    };
    let mut within = Vec::new();
    let mut current = Some(active);
    while let Some(node) = current {
        if tree.node_type_id(node) == 1 {
            within.push(node);
        }
        current = tree.parent(node);
    }
    (vec![active], within)
}

fn project(tree: &Tree, anchor: Handle, active: Option<Handle>, source: &str) -> String {
    let spans = pseudo_ranges(source);
    if spans.is_empty() {
        return source.to_owned();
    }
    let (focused, within) = matching(tree, anchor, active);
    let (focus, within) = (replacement(tree, &focused), replacement(tree, &within));
    let mut result = String::new();
    let mut start = 0;
    for (from, to, kind) in spans {
        result.push_str(&source[start..from]);
        result.push_str(match kind {
            FocusPseudo::Focus => &focus,
            FocusPseudo::FocusWithin => &within,
        });
        start = to;
    }
    result.push_str(&source[start..]);
    result
}

pub(super) fn selector(anchor: Handle, source: &str) -> Option<String> {
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.transforms.set(work.transforms.get() + 1));
    let active = ACTIVE.with(|active| *active.borrow());
    with_tree(|tree| project(tree, anchor, active, source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser_env::{reset, set_computed_style_mode, ComputedStyleMode};

    #[test]
    fn applies_reads_focus_pseudo_classes_only() {
        assert!(applies("button:focus"));
        assert!(applies("button:FOCUS-VISIBLE"));
        assert!(applies(".dialog:focus-within"));
        assert!(applies(":is(a, button:focus)"));
        assert!(applies("input:not(:focus-within)"));
        assert!(applies("div:/*comment*/focus"));
        assert!(!applies("div"));
        assert!(!applies(r#"div[data-label=":focus"]"#));
        assert!(!applies("div::focus"));
        assert!(!applies("div::before"));
        assert!(!applies("div:focus-other"));
        assert!(!applies("div:hover"));
        assert!(!applies("div[unclosed=\":focus"));
    }

    #[test]
    fn projection_follows_the_focused_element_and_its_ancestors() {
        let mut tree = Tree::parse(
            "<div id=wrap><button id=btn>Hi</button><input id=inp></div><p id=other></p>",
        );
        let root = tree.root();
        let wrap = tree.get_element_by_id("wrap").unwrap();
        let btn = tree.get_element_by_id("btn").unwrap();
        let inp = tree.get_element_by_id("inp").unwrap();
        let other = tree.get_element_by_id("other").unwrap();
        let none = project(&tree, root, None, "button:focus");
        assert_eq!(none, "button:not(*)");
        assert_eq!(tree.query_selector(&none), None);
        let focus = project(&tree, root, Some(btn), "button:focus");
        assert_eq!(tree.query_selector(&focus), Some(btn));
        let visible = project(&tree, root, Some(btn), ":focus-visible");
        assert_eq!(tree.query_selector(&visible), Some(btn));
        let within = project(&tree, root, Some(btn), "div:focus-within");
        assert_eq!(tree.query_selector(&within), Some(wrap));
        assert!(!tree.matches(other, &project(&tree, root, Some(btn), ":focus-within")));
        let moved = project(&tree, root, Some(inp), "button:focus, input:focus");
        assert_eq!(&*tree.query_selector_all(&moved), &[inp]);
        let nested = project(&tree, root, Some(btn), "div:not(:focus-within)");
        assert_eq!(tree.query_selector(&nested), None);
        let quoted = r#"div[data-label=":focus"]"#;
        assert_eq!(project(&tree, root, Some(btn), quoted), quoted);
    }

    #[test]
    fn projection_ignores_focus_outside_the_anchors_tree_and_disconnected_nodes() {
        let mut tree = Tree::parse("<button id=btn></button>");
        let root = tree.root();
        let btn = tree.get_element_by_id("btn").unwrap();
        let detached = tree.create_element("button");
        assert_eq!(project(&tree, root, Some(detached), ":focus"), ":not(*)");
        assert_eq!(project(&tree, detached, Some(btn), ":focus"), ":not(*)");
        assert_eq!(project(&tree, root, Some(root), ":focus"), ":not(*)");
    }

    const PAGE: &str = "<!doctype html><body><div id='wrap'><button id='btn'>Hi</button>\
        <input id='inp'><input id='go' type='submit'></div><p id='other'></p></body>";

    fn with_page(test: impl FnOnce(&mut v8::PinScope)) {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        {
            v8::scope!(let scope, isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_with_html_checked(scope, PAGE);
            test(scope);
            reset();
        }
        crate::browser_env::clear_interface_records(isolate);
    }

    fn eval(scope: &mut v8::PinScope, code: &str) -> String {
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, code).unwrap();
        v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .expect("eval")
            .to_rust_string_lossy(scope)
    }

    #[test]
    fn focus_selectors_follow_focus_blur_and_transfer() {
        with_page(|scope| {
            let out = eval(
                scope,
                r#"(() => {
                  const $ = (id) => document.getElementById(id);
                  const log = [];
                  const state = () => [
                    document.querySelector(':focus') === null ? 'none' : document.querySelector(':focus').id,
                    $('btn').matches(':focus'), $('btn').matches(':focus-visible'),
                    document.body.matches(':focus-within'), $('wrap').matches(':focus-within'),
                    $('other').matches(':focus-within'),
                  ].join();
                  log.push(state());
                  $('btn').focus();
                  log.push(state());
                  log.push(String($('wrap').matches(':is(div:focus-within)')));
                  log.push(String($('btn').closest(':focus') === $('btn')));
                  log.push(String(document.querySelectorAll('input:not(:focus)').length));
                  $('inp').focus();
                  log.push(state());
                  $('inp').blur();
                  log.push(state());
                  return log.join('|');
                })()"#,
            );
            let parts: Vec<&str> = out.split('|').collect();
            assert_eq!(parts[0], "none,false,false,false,false,false");
            assert_eq!(parts[1], "btn,true,true,true,true,false");
            assert_eq!(&parts[2..5], ["true", "true", "2"]);
            assert_eq!(parts[5], "inp,false,false,true,true,false");
            assert_eq!(parts[6], "none,false,false,false,false,false");
        });
    }

    #[test]
    fn focus_changes_bump_the_style_state_epoch() {
        with_page(|scope| {
            let start = super::super::host_style_revisions().1;
            eval(scope, "document.getElementById('btn').focus()");
            let focused = super::super::host_style_revisions().1;
            assert_ne!(start, focused, "focus() must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').focus()");
            let moved = super::super::host_style_revisions().1;
            assert_ne!(focused, moved, "moving focus must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').blur()");
            let blurred = super::super::host_style_revisions().1;
            assert_ne!(moved, blurred, "blur() must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').blur()");
            assert_eq!(
                blurred,
                super::super::host_style_revisions().1,
                "a blur that changes nothing leaves the epoch alone"
            );
        });
    }

    #[test]
    fn jsdom_mode_leaves_out_the_button_user_agent_face() {
        with_page(|scope| {
            let read = "['btn', 'go'].map((id) => getComputedStyle(document.getElementById(id)).backgroundColor).join('|')";
            let border = "getComputedStyle(document.getElementById('btn')).borderWidth";
            assert_eq!(eval(scope, read), "rgb(239, 239, 239)|rgb(239, 239, 239)");
            assert_eq!(eval(scope, border), "2px");
            set_computed_style_mode(scope, ComputedStyleMode::Jsdom);
            // jsdom 27.4: `rgba(0, 0, 0, 0)` for both, and an empty `borderWidth`.
            assert_eq!(eval(scope, read), "rgba(0, 0, 0, 0)|rgba(0, 0, 0, 0)");
            assert_eq!(eval(scope, border), "");
            set_computed_style_mode(scope, ComputedStyleMode::Chrome);
            assert_eq!(eval(scope, read), "rgb(239, 239, 239)|rgb(239, 239, 239)");
            assert_eq!(eval(scope, border), "2px");
        });
    }

    const EVENT_DATA: &str = r#"(() => {
      const plain = { getData: () => 'x' };
      const real = new DataTransfer();
      const outcome = (make) => { try { return make(); } catch (error) { return error.message; } };
      return [
        outcome(() => new ClipboardEvent('paste', { clipboardData: plain }).clipboardData === plain),
        outcome(() => new DragEvent('dragleave', { dataTransfer: plain }).dataTransfer === plain),
        outcome(() => new ClipboardEvent('paste', { clipboardData: real }).clipboardData === real),
        outcome(() => new DragEvent('drop', { dataTransfer: real }).dataTransfer === real),
        outcome(() => new ClipboardEvent('paste', { clipboardData: null }).clipboardData),
        outcome(() => new DragEvent('drop').dataTransfer),
      ].join('|');
    })()"#;

    #[test]
    fn jsdom_mode_takes_plain_object_clipboard_and_drag_data() {
        with_page(|scope| {
            set_computed_style_mode(scope, ComputedStyleMode::Jsdom);
            assert_eq!(eval(scope, EVENT_DATA), "true|true|true|true|null|null");
            set_computed_style_mode(scope, ComputedStyleMode::Chrome);
        });
    }

    #[test]
    fn chrome_mode_still_rejects_plain_object_clipboard_and_drag_data() {
        with_page(|scope| {
            let parts = eval(scope, EVENT_DATA);
            let parts: Vec<&str> = parts.split('|').collect();
            assert_eq!(parts[0], "clipboardData must be a DataTransfer");
            assert_eq!(
                parts[1],
                "Failed to construct 'DragEvent': Failed to read the 'dataTransfer' property from 'DragEventInit': Failed to convert value to 'DataTransfer'."
            );
            assert_eq!(&parts[2..], ["true", "true", "null", "null"]);
        });
    }
}
