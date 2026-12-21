//! The global `CSS` namespace (`css_namespace.js`): `escape`, `supports` and the Typed OM
//! factories, with the shape Chrome gives the namespace. Expected values were recorded from
//! Chrome 150.0.7871.46 (Linux): the pinned Chrome 158 build is mac-arm64 only. The cases
//! hold for every Chrome release since the namespace gained `escape` and `supports`.
//! No embedder stand-in is installed: the binding itself must define `CSS`.

const CASES: &[u8] = br#"[{"id":"css-namespace","html":"<!doctype html><body>","documentBase":"http://localhost/"}]"#;

fn run(probe: &str) -> serde_json::Value {
    super::interface_parity_tests::run_probe_with(probe, CASES, "")
}

#[test]
fn css_namespace_is_a_plain_non_constructible_object() {
    // Chrome also lists `highlights` (first), `registerProperty` and `paintWorklet` (last):
    // the engine has nothing to back them, so they are not installed.
    let actual = run(r#"(() => {
        const own = Object.getOwnPropertyDescriptor(globalThis, 'CSS');
        const tag = Object.getOwnPropertyDescriptor(CSS, Symbol.toStringTag);
        const thrown = (f) => { try { f(); return null; } catch (e) { return e.name; } };
        return {
          type: typeof CSS,
          tag: Object.prototype.toString.call(CSS),
          plain: Object.getPrototypeOf(CSS) === Object.prototype,
          global: [own.writable, own.enumerable, own.configurable],
          tagDescriptor: [tag.value, tag.writable, tag.enumerable, tag.configurable],
          construct: thrown(() => new CSS()),
          call: thrown(() => CSS()),
          constructMethod: thrown(() => new CSS.supports('display')),
          escapeMember: Object.getOwnPropertyDescriptor(CSS, 'escape') && ['writable', 'enumerable', 'configurable'].map((key) => Object.getOwnPropertyDescriptor(CSS, 'escape')[key]),
          lengths: [CSS.escape.length, CSS.supports.length, CSS.px.length],
          names: [CSS.escape.name, CSS.supports.name, CSS.px.name],
          source: String(CSS.escape),
          keys: Object.getOwnPropertyNames(CSS),
          px: String(CSS.px(5)),
        };
    })()"#);
    let keys = [
        "Hz", "Q", "cap", "ch", "cm", "cqb", "cqh", "cqi", "cqmax", "cqmin", "cqw", "deg", "dpcm",
        "dpi", "dppx", "dvb", "dvh", "dvi", "dvmax", "dvmin", "dvw", "em", "escape", "ex", "fr",
        "grad", "ic", "in", "kHz", "lh", "lvb", "lvh", "lvi", "lvmax", "lvmin", "lvw", "mm", "ms",
        "number", "pc", "percent", "pt", "px", "rad", "rcap", "rch", "rem", "rex", "ric", "rlh",
        "s", "supports", "svb", "svh", "svi", "svmax", "svmin", "svw", "turn", "vb", "vh", "vi",
        "vmax", "vmin", "vw", "x",
    ];
    assert_eq!(
        actual,
        serde_json::json!({
            "type": "object",
            "tag": "[object CSS]",
            "plain": true,
            "global": [true, false, true],
            "tagDescriptor": ["CSS", false, false, true],
            "construct": "TypeError",
            "call": "TypeError",
            "constructMethod": "TypeError",
            "escapeMember": [true, true, true],
            "lengths": [1, 1, 1],
            "names": ["escape", "supports", "px"],
            "source": "function escape() { [native code] }",
            "keys": keys.to_vec(),
            "px": "5px",
        })
    );
}

/// CSSOM "serialize an identifier": the NUL, control, leading digit, `-digit`, lone `-` and
/// punctuation rules, and the non-ASCII and lone-surrogate pass-through.
#[test]
fn css_escape_serializes_identifiers_like_chrome() {
    let actual = run(r#"(() => {
        const inputs = ['a b', '', '\0', '0a', '-0a', '-', '--', '-a', '\x01\x7f', 'a\u0080b', 'é', 'a.b#c', '_x', '9', '-9', '\x1f', '\uFFFF', 'a\0b', '--0', '-_', '😀0'];
        const thrown = (f) => { try { return f(); } catch (e) { return e.name; } };
        return {
          escaped: inputs.map((text) => CSS.escape(text)),
          loneSurrogate: [CSS.escape('\ud800') === '\ud800', CSS.escape('a\udc00') === 'a\udc00'],
          coerced: [CSS.escape(undefined), CSS.escape(null), CSS.escape(12), CSS.escape({ toString() { return '1x'; } })],
          errors: [thrown(() => CSS.escape()), thrown(() => CSS.escape(Symbol()))],
        };
    })()"#);
    assert_eq!(
        actual,
        serde_json::json!({
            "escaped": [
                "a\\ b", "", "\u{FFFD}", "\\30 a", "-\\30 a", "\\-", "--", "-a", "\\1 \\7f ",
                "a\u{0080}b", "é", "a\\.b\\#c", "_x", "\\39 ", "-\\39 ", "\\1f ",
                "\u{FFFF}", "a\u{FFFD}b", "--0", "-_", "😀0"
            ],
            "loneSurrogate": [true, true],
            "coerced": ["undefined", "null", "\\31 2", "\\31 x"],
            "errors": ["TypeError", "TypeError"],
        })
    );
}

#[test]
fn css_supports_answers_both_call_forms_like_chrome() {
    let actual = run(r#"(() => {
        const call = (...args) => { try { return CSS.supports(...args); } catch (e) { return e.name; } };
        return [
          call('display', 'grid'), call('display', 'nope'), call('nope', 'x'),
          call('display: grid'), call('(display: grid)'), call('(display: grid) and (nope: x)'),
          call('(display: grid) or (nope: x)'), call('not (display: nope)'),
          call('selector(a > b)'), call('selector(:bogus)'), call('selector(:has(a))'),
          call('display', 'grid !important'), call(' color', 'red'), call('COLOR', 'RED'),
          call('display', 'grid', 'ignored'), call(undefined), call(),
          call(Symbol()), call('display', Symbol()),
        ];
    })()"#);
    assert_eq!(
        actual,
        serde_json::json!([
            true,
            false,
            false,
            true,
            true,
            false,
            true,
            true,
            true,
            false,
            true,
            false,
            false,
            true,
            true,
            false,
            "TypeError",
            "TypeError",
            "TypeError"
        ])
    );
}

/// An embedder that assigns its own `CSS` afterwards replaces the binding's, and `escape` reads
/// captured intrinsics, so a page that patches `String` / `Number` members cannot change it.
#[test]
fn css_namespace_is_replaceable_and_ignores_patched_intrinsics() {
    let setup = "String.prototype.charCodeAt = () => 0; Number.prototype.toString = () => 'x'; String.fromCharCode = () => '?'; globalThis.String = function () { throw new Error('page replaced String'); };";
    let patched = super::interface_parity_tests::run_probe_with(
        "[CSS.escape('a b'), CSS.escape('0'), CSS.escape('-1')]",
        CASES,
        setup,
    );
    assert_eq!(patched, serde_json::json!(["a\\ b", "\\30 ", "-\\31 "]));
    let replaced = super::interface_parity_tests::run_probe_with(
        "typeof CSS.escape",
        CASES,
        "globalThis.CSS = { replaced: true };",
    );
    assert_eq!(replaced, serde_json::json!("undefined"));
}
