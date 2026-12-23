//! turbo-dom#90: `element.style` (and `CSSStyleRule.style`) expand shorthands into longhands
//! and serialize them back like Chrome 156. Runs turbo-dom's shorthand probe
//! (`crates/turbo-dom/tests/fixtures/css-shorthand-probe.js` on `css-shorthand-cases.json`) in
//! the binding and compares every scenario with the Chrome control
//! `css_shorthand_chrome156.json` (the same fixture `rtdom::css_shorthand` is checked against).
use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;
use sha2::{Digest, Sha256};

/// Scenarios whose binding result differs from Chrome for a documented reason, by id.
const KNOWN_GAPS: &[&str] = &[];

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../turbo-dom/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("turbo-dom's fixture {path}: {error}"))
}

fn run(html: &str, probe: &str) -> serde_json::Value {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, html);
    let code = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    let code = v8::String::new(scope, &code).unwrap();
    v8::tc_scope!(let scope, scope);
    let value = v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("probe threw: {}", thrown(scope.exception(), scope)))
        .to_rust_string_lossy(scope);
    reset();
    serde_json::from_str(&value).unwrap()
}

#[test]
fn inline_style_shorthands_expand_and_serialize_like_chrome156() {
    let probe = fixture("css-shorthand-probe.js");
    let cases = fixture("css-shorthand-cases.json");
    let control: serde_json::Value =
        serde_json::from_str(&fixture("css_shorthand_chrome156.json")).unwrap();
    assert_eq!(control["browser"], "Chrome/156.0.8078.4");
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(
        control["casesSha256"],
        format!("{:x}", Sha256::digest(cases.as_bytes()))
    );
    let cases: serde_json::Value = serde_json::from_str(&cases).unwrap();
    let expected = &control["result"][0]["result"];
    let actual = run(cases[0]["html"].as_str().unwrap(), &probe);
    let mut failures = Vec::new();
    for key in ["table", "aliases", "rules"] {
        if actual[key] != expected[key] {
            failures.push(format!(
                "{key}:\n    binding: {}\n    chrome:  {}",
                actual[key], expected[key]
            ));
        }
    }
    let rows = expected["results"].as_array().unwrap();
    let ours = actual["results"].as_array().unwrap();
    assert_eq!(ours.len(), rows.len());
    let mut failed = Vec::new();
    for (row, our) in rows.iter().zip(ours) {
        let id = row["id"].as_str().unwrap();
        assert_eq!(our["id"], id);
        if our != row {
            failed.push(id.to_string());
            if !KNOWN_GAPS.contains(&id) {
                let mut out = Vec::new();
                for key in ["cssText", "items", "shorthands", "returns", "assembled"] {
                    if our.get(key) != row.get(key) {
                        out.push(format!(
                            "  {key}\n    binding: {}\n    chrome:  {}",
                            our.get(key).unwrap_or(&serde_json::Value::Null),
                            row.get(key).unwrap_or(&serde_json::Value::Null)
                        ));
                    }
                }
                failures.push(format!("{id}:\n{}", out.join("\n")));
            }
        }
    }
    let stale: Vec<_> = KNOWN_GAPS
        .iter()
        .filter(|id| !failed.iter().any(|failed| failed == *id))
        .collect();
    assert!(stale.is_empty(), "stale KNOWN_GAPS: {stale:?}");
    assert!(
        failures.is_empty(),
        "{} of {} scenarios differ from Chrome:\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

/// jsdom 30.1.2's spelling of specified values under [`ComputedStyleMode::Jsdom`], by every way
/// a value is set and read; Chrome's before the mode is chosen and after it is left.
#[test]
fn specified_values_have_the_chosen_librarys_spelling() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><body><style id=s></style></body>",
    );
    let read = r#"[['width','33.33333333333333%'],['gridTemplateColumns','minmax(0, 1fr)'],['margin','0 1.23456789em'],['transform','translate(0, 0)']].map(([key, value]) => {
        const name = key.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
        const property = document.createElement('div'); property.style[key] = value;
        const method = document.createElement('div'); method.style.setProperty(name, value);
        const attribute = document.createElement('div'); attribute.setAttribute('style', name + ': ' + value);
        const sheet = document.getElementById('s'); sheet.textContent = 'p {' + name + ': ' + value + '}';
        const texts = [property.style[key], method.style.getPropertyValue(name), attribute.style[key], sheet.sheet.cssRules[0].style[key]];
        const same = texts.every((text) => text === texts[0]) && property.style.cssText === name + ': ' + texts[0] + ';';
        return same ? texts[0] : JSON.stringify(texts) + property.style.cssText;
    }).join('|')"#;
    let mut evaluate = |mode: Option<ComputedStyleMode>| {
        if let Some(mode) = mode {
            set_computed_style_mode(scope, mode);
        }
        let code = v8::String::new(scope, read).unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        script.run(scope).unwrap().to_rust_string_lossy(scope)
    };
    let chrome = "33.3333%|minmax(0px, 1fr)|0px 1.23457em|translate(0px, 0px)";
    assert_eq!(evaluate(None), chrome);
    assert_eq!(
        evaluate(Some(ComputedStyleMode::Jsdom)),
        "33.33333333333333%|minmax(0, 1fr)|0px 1.23456789em|translate(0, 0)"
    );
    assert_eq!(evaluate(Some(ComputedStyleMode::Chrome)), chrome);
    reset();
}
