// The global `CSS` namespace (CSSOM `CSS.escape`, CSS Conditional `CSS.supports`, Typed OM
// `CSS.px()`-style factories), as Chrome 158 exposes it. `highlights`, `registerProperty` and
// `paintWorklet` are not installed: the engine has no highlight registry, registered-property
// table or paint worklet to back them. An embedder that installs its own `CSS` wins (it is
// either found here already or assigned over this one afterwards).
(() => {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const define = Object.defineProperty, descriptor = Object.getOwnPropertyDescriptor, parent = Object.getPrototypeOf;
  for (let owner = g; owner; owner = parent(owner)) if (descriptor(owner, 'CSS')) return;
  const ErrorType = TypeError, apply = Reflect.apply, charCodeAt = String.prototype.charCodeAt;
  const hexadecimal = Number.prototype.toString, fromCharCode = String.fromCharCode;
  const supportsCondition = ns.cssSupports, supportsProperty = ns.cssSupportsProperty;
  const arity = (name, present) => new ErrorType(`Failed to execute '${name}' on 'CSS': 1 argument required, but only ${present} present.`);
  const isDigit = (unit) => unit >= 0x30 && unit <= 0x39;
  const isNameUnit = (unit) => unit >= 0x80 || unit === 0x2d || unit === 0x5f || isDigit(unit) || (unit >= 0x41 && unit <= 0x5a) || (unit >= 0x61 && unit <= 0x7a);
  // CSSOM "serialize an identifier", over UTF-16 code units: every unit that needs an escape
  // is ASCII, and a surrogate (>= 0x80) is written as it is, so a pair stays a pair.
  const serializeIdentifier = (value) => {
    let out = '';
    const length = value.length;
    for (let index = 0; index < length; index++) {
      const unit = apply(charCodeAt, value, [index]);
      if (unit === 0) out += '\uFFFD';
      else if ((unit >= 1 && unit <= 0x1f) || unit === 0x7f || (index === 0 && isDigit(unit)) || (index === 1 && isDigit(unit) && apply(charCodeAt, value, [0]) === 0x2d)) out += '\\' + apply(hexadecimal, unit, [16]) + ' ';
      else if (index === 0 && length === 1 && unit === 0x2d) out += '\\-';
      else out += isNameUnit(unit) ? fromCharCode(unit) : '\\' + fromCharCode(unit);
    }
    return out;
  };
  const escape = make(function () {
    if (arguments.length < 1) throw arity('escape', 0);
    return serializeIdentifier(`${arguments[0]}`);
  }, 'escape', 1);
  // One argument is a <supports-condition>; two or more are a property and a value.
  const supports = make(function () {
    if (arguments.length < 1) throw arity('supports', 0);
    if (arguments.length > 1) { const property = `${arguments[0]}`; return supportsProperty(property, `${arguments[1]}`); }
    return supportsCondition(`${arguments[0]}`);
  }, 'supports', 1);
  const members = [['escape', escape], ['supports', supports]];
  const factories = ns.typedOmFactories();
  for (let index = 0; index < factories.length; index++) members[members.length] = factories[index];
  // Chrome lists the members in code-unit order of their names.
  for (let index = 1; index < members.length; index++) {
    const item = members[index];
    let at = index;
    while (at > 0 && members[at - 1][0] > item[0]) { members[at] = members[at - 1]; at--; }
    members[at] = item;
  }
  const CSS = {};
  for (let index = 0; index < members.length; index++) define(CSS, members[index][0], { __proto__: null, value: members[index][1], writable: true, enumerable: true, configurable: true });
  define(CSS, Symbol.toStringTag, { __proto__: null, value: 'CSS', configurable: true });
  define(g, 'CSS', { __proto__: null, value: CSS, writable: true, enumerable: false, configurable: true });
})();
