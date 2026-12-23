//! Whose spelling a specified value gets: Chrome's (the default), or jsdom's for an embedder
//! that stands in for it. jsdom keeps every digit of a number, and has a grammar for few
//! properties only: for the others a value of several components, or one function, stays as
//! authored. Which values are valid does not depend on it.
use super::super::css_values::css_number;
use super::components::{Comp, Kind};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spelling {
    #[default]
    Chrome,
    Jsdom,
}

thread_local! {
    static CURRENT: Cell<Spelling> = const { Cell::new(Spelling::Chrome) };
}

/// Run `task` with specified values spelled as `spelling` does.
pub fn with_spelling<R>(spelling: Spelling, task: impl FnOnce() -> R) -> R {
    struct Restore(Spelling);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.set(self.0);
        }
    }
    let _restore = Restore(CURRENT.replace(spelling));
    task()
}

fn is_jsdom() -> bool {
    CURRENT.get() == Spelling::Jsdom
}

/// A numeric token's number: `source` is the token as authored, `value` the parsed number.
pub(super) fn number_text(source: &str, unit: &str, value: f32) -> String {
    let source = source.trim();
    let digits = source
        .len()
        .checked_sub(unit.len())
        .filter(|&end| is_jsdom() && source.is_char_boundary(end))
        .and_then(|end| source[..end].parse::<f64>().ok())
        .filter(|number| number.is_finite());
    digits.map_or_else(|| css_number(value), script_number)
}

/// A number as script's `String(number)` writes it.
fn script_number(number: f64) -> String {
    let size = number.abs();
    if size == 0.0 {
        return "0".into();
    }
    if (1e-6..1e21).contains(&size) {
        return number.to_string();
    }
    let text = format!("{number:e}");
    if size < 1.0 {
        text
    } else {
        text.replacen('e', "e+", 1)
    }
}

/// The longhands jsdom 30 has a grammar for (`lib/jsdom/living/css/properties`).
const PARSED_BY_JSDOM: &[&str] = &[
    "background-attachment",
    "background-clip",
    "background-color",
    "background-image",
    "background-origin",
    "background-position-x",
    "background-position-y",
    "background-repeat",
    "background-size",
    "border-bottom-color",
    "border-bottom-style",
    "border-bottom-width",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-spacing",
    "border-top-color",
    "border-top-style",
    "border-top-width",
    "bottom",
    "clip",
    "display",
    "flex-basis",
    "flex-grow",
    "flex-shrink",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "height",
    "left",
    "line-height",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "opacity",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "right",
    "top",
    "width",
];

/// Functions jsdom spells itself also where it has no grammar for the property (colors and
/// gradients are asked for separately).
const MATH: &[&str] = &["calc", "min", "max", "clamp", "abs", "sign"];

/// Whether the valid value `comps` of longhand `name` stays as authored.
pub(super) fn keeps_authored(name: &str, comps: &[Comp]) -> bool {
    if !is_jsdom() || PARSED_BY_JSDOM.contains(&name) {
        return false;
    }
    match comps {
        [one] => match &one.kind {
            Kind::Function(function) => {
                one.color().is_none()
                    && !function.contains("gradient")
                    && !MATH.contains(&function.as_str())
            }
            _ => false,
        },
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{expand, longhand_value, Spelled};
    use super::{with_spelling, Spelling};

    fn text(name: &str, value: &str) -> String {
        match longhand_value(name, value) {
            Spelled::Valid(text) | Spelled::Unchecked(text) => text,
            Spelled::Invalid => "invalid".into(),
        }
    }

    /// `(property, value, Chrome's spelling, jsdom 30.1.2's)`.
    #[test]
    fn a_specified_value_has_the_spelling_of_the_chosen_library() {
        for (name, value, chrome, jsdom) in [
            (
                "width",
                "33.33333333333333%",
                "33.3333%",
                "33.33333333333333%",
            ),
            ("width", "1.23456789EM", "1.23457em", "1.23456789em"),
            ("width", "16777217px", "1.67772e+07px", "16777217px"),
            ("width", "1e22px", "1e+22px", "1e+22px"),
            ("width", "1e-7px", "1e-07px", "1e-7px"),
            ("width", " 010.50px", "10.5px", "10.5px"),
            ("width", "0", "0px", "0px"),
            ("width", "-0px", "0px", "0px"),
            (
                "width",
                "calc(100% / 3)",
                "calc(33.3333%)",
                "calc(33.3333%)",
            ),
            ("margin-left", "0", "0px", "0px"),
            ("flex-grow", "1.23456789", "1.23457", "1.23456789"),
            (
                "grid-template-columns",
                "minmax(0, 1fr)",
                "minmax(0px, 1fr)",
                "minmax(0, 1fr)",
            ),
            (
                "grid-template-rows",
                "0  1.23456789fr",
                "0px 1.23457fr",
                "0  1.23456789fr",
            ),
            (
                "transform",
                "translate(0,0)",
                "translate(0px, 0px)",
                "translate(0,0)",
            ),
            (
                "box-shadow",
                "0 0 1px RED",
                "red 0px 0px 1px",
                "0 0 1px RED",
            ),
            ("caret-color", "RGB(1,2,3)", "rgb(1, 2, 3)", "rgb(1, 2, 3)"),
            ("grid-template-columns", "minmax(", "invalid", "invalid"),
        ] {
            assert_eq!(text(name, value), chrome, "{name}: {value}");
            let spelled = with_spelling(Spelling::Jsdom, || text(name, value));
            assert_eq!(spelled, jsdom, "jsdom {name}: {value}");
            assert_eq!(text(name, value), chrome, "{name}: {value} afterwards");
        }
    }

    #[test]
    fn a_shorthand_gives_its_longhands_every_digit() {
        let values = with_spelling(Spelling::Jsdom, || {
            expand("margin", "33.33333333333333% 0").expect("a valid margin")
        });
        let texts: Vec<&str> = values.iter().map(|longhand| &*longhand.value).collect();
        assert_eq!(
            texts,
            ["33.33333333333333%", "0px", "33.33333333333333%", "0px"]
        );
    }
}
