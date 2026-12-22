/**
 * Turns a type-checked TypeScript hook into a WebAssembly component. Numbers stay 64-bit floats, so arithmetic is the one of
 * JavaScript; what this language does not have is refused with its line and never compiled into something else.
 */
import { closure, component, TRAPS } from "./runtime.mjs";

export class HookError extends Error {
  constructor(line, message) {
    super(message);
    this.line = line;
  }
}

const NUMBER = "f64";
const FLAG = "bool";
const TEXT = "text";
const OBJECT = "object";
const LIST = "list";
const NOTHING = "void";
const wasm = (kind) => (kind === NUMBER ? "f64" : "i32");
const i32 = (value) => `(i32.const ${value})`;
/** Kinds in the order of the `kind` enumeration of the component. */
const HOOKS = ["price", "shipping", "discount", "validation"];

export function emit(ts, program, file) {
  const checker = program.getTypeChecker();
  const K = ts.SyntaxKind;
  const F = ts.TypeFlags;
  const helpers = new Set(["new", "whole_minor_units_required", "amount_out_of_range"]);
  const slots = new Map();
  const strings = new Map();
  const globals = new Map();
  const functions = new Map();
  const arrows = new Map();
  const output = [];
  let data = 288;
  const segments = [];
  let scope = null;
  let counter = 0;

  const refuse = (node, message) => {
    const { line } = file.getLineAndCharacterOfPosition(node.getStart(file));
    throw new HookError(line + 1, message);
  };
  const use = (name) => {
    helpers.add(name);
    return `$${name}`;
  };
  const slot = (name) => {
    if (!slots.has(name)) slots.set(name, slots.size);
    const offset = slots.get(name) * 8;
    return offset ? `offset=${offset}` : "";
  };
  const text = (value) => {
    if (!strings.has(value)) {
      const bytes = new TextEncoder().encode(value);
      const descriptor = data;
      const at = data + 8;
      data = Math.ceil((at + bytes.length) / 8) * 8;
      const word = (n) => [0, 8, 16, 24].map((shift) => `\\${((n >>> shift) & 255).toString(16).padStart(2, "0")}`).join("");
      const raw = [...bytes].map((byte) => (byte > 36 && byte < 127 && byte !== 92 ? String.fromCharCode(byte) : `\\${byte.toString(16).padStart(2, "0")}`)).join("");
      segments.push(`(data (i32.const ${descriptor}) "${word(at)}${word(bytes.length)}${raw}")`);
      strings.set(value, descriptor);
    }
    return i32(strings.get(value));
  };

  /** How a type is stored. Mixed types have no representation and are refused. */
  function kindOf(type, node) {
    if (type.flags & F.Never) return OBJECT;
    if (type.isUnion()) {
      const parts = type.types.filter((part) => !(part.flags & (F.Null | F.Undefined)));
      const kinds = [...new Set(parts.map((part) => kindOf(part, node)))];
      if (!kinds.length) return OBJECT;
      if (kinds.length > 1) refuse(node, `the type ${checker.typeToString(type)} mixes different kinds of values; use one kind`);
      if (parts.length < type.types.length && (kinds[0] === NUMBER || kinds[0] === FLAG)) refuse(node, "a number or boolean cannot be missing here; give it a value such as 0 or false");
      return kinds[0];
    }
    if (type.flags & F.NumberLike) return NUMBER;
    if (type.flags & F.BooleanLike) return FLAG;
    if (type.flags & F.StringLike) return TEXT;
    if (type.flags & (F.Void | F.Undefined)) return NOTHING;
    if (type.flags & F.Null) return OBJECT;
    if (type.flags & F.TypeParameter) refuse(node, "generic functions are not available; write the concrete type");
    if (checker.isArrayType(type) || checker.isTupleType(type)) return LIST;
    if (type.flags & F.Object && !type.getCallSignatures().length) return OBJECT;
    return refuse(node, `values of the type ${checker.typeToString(type)} are not available in hooks`);
  }
  const typeOf = (node) => checker.getTypeAtLocation(node);
  const kind = (node) => kindOf(typeOf(node), node);
  const elementKind = (node) => {
    const type = checker.getNonNullableType(typeOf(node));
    const element = checker.getIndexTypeOfType(type, ts.IndexKind.Number);
    return element ? kindOf(element, node) : refuse(node, "this value is not a list");
  };

  const local = (hint, stored) => {
    const name = `$${hint.replace(/[^A-Za-z0-9_]/g, "_")}_${(counter += 1)}`;
    scope.locals.push(`(local ${name} ${wasm(stored)})`);
    return name;
  };
  const load = (stored, address, offset = "") => `(${wasm(stored)}.load ${offset} ${address})`;
  const store = (stored, address, value, offset = "") => `(${wasm(stored)}.store ${offset} ${address} ${value})`;
  const sequence = (stored, statements, value) => (stored === NOTHING ? statements.join("\n") : `(block (result ${wasm(stored)}) ${statements.join("\n")} ${value})`);

  const symbolOf = (node) => {
    const symbol = ts.isShorthandPropertyAssignment(node.parent) && node.parent.name === node
      ? checker.getShorthandAssignmentValueSymbol(node.parent) : checker.getSymbolAtLocation(node);
    return symbol ?? refuse(node, `${node.text} is not known here`);
  };
  const variable = (node) => {
    const symbol = symbolOf(node);
    const name = scope.names.get(symbol);
    if (name) return { get: `(local.get ${name})`, set: (value) => `(local.set ${name} ${value})` };
    const global = globals.get(symbol);
    if (global) return { get: `(global.get ${global})`, set: (value) => `(global.set ${global} ${value})` };
    return refuse(node, `${node.text} cannot be used here; read a constant only after its line, and pass functions directly`);
  };
  const strip = (node) => {
    let inner = node;
    while (ts.isParenthesizedExpression(inner) || ts.isAsExpression(inner) || ts.isSatisfiesExpression(inner)) inner = inner.expression;
    return inner;
  };
  const isNothing = (node) => node.kind === K.NullKeyword || (ts.isIdentifier(node) && node.text === "undefined");

  /** A value where only true or false matters, with the rules of JavaScript for numbers, texts and missing values. */
  function condition(outer) {
    const node = strip(outer);
    if (ts.isPrefixUnaryExpression(node) && node.operator === K.ExclamationToken) return `(i32.eqz ${condition(node.operand)})`;
    if (ts.isBinaryExpression(node)) {
      const and = node.operatorToken.kind === K.AmpersandAmpersandToken;
      if (and || node.operatorToken.kind === K.BarBarToken) {
        const [left, right] = [condition(node.left), condition(node.right)];
        return and ? `(if (result i32) ${left} (then ${right}) (else ${i32(0)}))` : `(if (result i32) ${left} (then ${i32(1)}) (else ${right}))`;
      }
    }
    const stored = kind(node);
    if (stored === FLAG) return value(node);
    if (stored === NUMBER) {
      const held = local("number", NUMBER);
      return `(block (result i32) (local.set ${held} ${value(node)}) (f64.gt (f64.abs (local.get ${held})) (f64.const 0)))`;
    }
    if (stored === TEXT) {
      const held = local("text", TEXT);
      return `(block (result i32) (local.set ${held} ${value(node)}) (if (result i32) (local.get ${held}) (then (i32.ne (i32.load offset=4 (local.get ${held})) ${i32(0)})) (else ${i32(0)})))`;
    }
    return `(i32.ne ${value(node)} ${i32(0)})`;
  }

  const wholeNumber = (node) => {
    const number = Number(node.text);
    if (!Number.isSafeInteger(number)) refuse(node, `the number ${node.getText(file)} is not whole; count in minor units and basis points, for example Math.floor(amount * 750 / 10000) for 7.5 percent`);
    return `(f64.const ${number})`;
  };

  function equality(node) {
    const operator = node.operatorToken.kind;
    const negated = operator === K.ExclamationEqualsEqualsToken || operator === K.ExclamationEqualsToken;
    const strict = operator === K.EqualsEqualsEqualsToken || operator === K.ExclamationEqualsEqualsToken;
    const [left, right] = [strip(node.left), strip(node.right)];
    const wrap = (test) => (negated ? `(i32.eqz ${test})` : test);
    for (const [missing, other] of [[left, right], [right, left]]) {
      if (!isNothing(missing)) continue;
      const type = typeOf(other);
      const flag = missing.kind === K.NullKeyword ? F.Null : F.Undefined;
      const possible = type.isUnion() ? type.types : [type];
      if (strict && !possible.some((part) => part.flags & flag)) {
        const name = flag === F.Null ? "null" : "undefined";
        const instead = possible.some((part) => part.flags & (F.Null | F.Undefined)) ? (flag === F.Null ? "undefined" : "null") : null;
        refuse(node, instead ? `this value is never ${name}; compare it with ${instead}` : `this value is never ${name}`);
      }
      return wrap(`(i32.eqz ${value(other)})`);
    }
    const [a, b] = [kind(left), kind(right)];
    if (a !== b) refuse(node, "only values of the same kind can be compared");
    if (a === NUMBER) return wrap(`(f64.eq ${value(left)} ${value(right)})`);
    if (a === TEXT) return wrap(`(call ${use("str_eq")} ${value(left)} ${value(right)})`);
    return wrap(`(i32.eq ${value(left)} ${value(right)})`);
  }

  const ARITHMETIC = {
    [K.PlusToken]: "f64.add", [K.MinusToken]: "f64.sub", [K.AsteriskToken]: "f64.mul", [K.SlashToken]: "f64.div",
    [K.PlusEqualsToken]: "f64.add", [K.MinusEqualsToken]: "f64.sub", [K.AsteriskEqualsToken]: "f64.mul", [K.SlashEqualsToken]: "f64.div",
  };
  const ORDER = { [K.LessThanToken]: "f64.lt", [K.GreaterThanToken]: "f64.gt", [K.LessThanEqualsToken]: "f64.le", [K.GreaterThanEqualsToken]: "f64.ge" };
  const ASSIGNMENTS = new Set([K.EqualsToken, K.PlusEqualsToken, K.MinusEqualsToken, K.AsteriskEqualsToken, K.SlashEqualsToken, K.PercentEqualsToken]);
  const numeric = (operator, left, right, node) => {
    if (operator === K.PercentToken || operator === K.PercentEqualsToken) return `(call ${use("rem")} ${left} ${right})`;
    return `(${ARITHMETIC[operator] ?? refuse(node, `the operator ${ts.tokenToString(operator)} is not available`)} ${left} ${right})`;
  };
  const numbersOnly = (node, ...operands) => {
    for (const operand of operands) {
      if (kind(operand) !== NUMBER) refuse(node, "this operator works on numbers only; texts cannot be joined or ordered, so choose between fixed texts");
    }
  };

  /** A place that can be read and written once its address is known. */
  function place(outer) {
    const node = strip(outer);
    if (ts.isIdentifier(node)) {
      const symbol = symbolOf(node);
      if (!scope.names.has(symbol) && !globals.has(symbol)) refuse(node, `${node.text} cannot be changed`);
      return { prepare: [], ...variable(node) };
    }
    if (ts.isPropertyAccessExpression(node) && kind(node.expression) === OBJECT) {
      const held = local("target", OBJECT);
      const stored = kind(node);
      const at = slot(node.name.text);
      return {
        prepare: [`(local.set ${held} ${value(node.expression)})`],
        get: load(stored, `(local.get ${held})`, at),
        set: (next) => store(stored, `(local.get ${held})`, next, at),
      };
    }
    return refuse(node, "only variables and fields of own objects can be changed");
  }

  function assign(node, statement) {
    const operator = node.operatorToken.kind;
    if (!statement) refuse(node, "write an assignment as its own statement");
    if (operator !== K.EqualsToken) numbersOnly(node, node.left, node.right);
    const target = place(node.left);
    const next = value(node.right);
    return [...target.prepare, target.set(operator === K.EqualsToken ? next : numeric(operator, target.get, next, node))].join("\n");
  }

  function step(node, statement) {
    if (!statement) refuse(node, "write ++ and -- as their own statement");
    numbersOnly(node, node.operand);
    const target = place(node.operand);
    return [...target.prepare, target.set(`(${node.operator === K.PlusPlusToken ? "f64.add" : "f64.sub"} ${target.get} (f64.const 1))`)].join("\n");
  }

  function binary(node) {
    const operator = node.operatorToken.kind;
    if ([K.EqualsEqualsEqualsToken, K.ExclamationEqualsEqualsToken, K.EqualsEqualsToken, K.ExclamationEqualsToken].includes(operator)) return equality(node);
    if (operator === K.AmpersandAmpersandToken || operator === K.BarBarToken) {
      if (kind(node) !== FLAG || kind(node.left) !== FLAG) refuse(node, "&& and || give true or false here; use ?? or a condition to choose another value");
      return condition(node);
    }
    if (operator === K.QuestionQuestionToken) return fallback(node);
    if (ORDER[operator]) {
      numbersOnly(node, node.left, node.right);
      return `(${ORDER[operator]} ${value(node.left)} ${value(node.right)})`;
    }
    if (operator === K.PercentToken || ARITHMETIC[operator]) {
      numbersOnly(node, node.left, node.right);
      return numeric(operator, value(node.left), value(node.right), node);
    }
    return refuse(node, `the operator ${node.operatorToken.getText(file)} is not available`);
  }

  /** `a ?? b`, and `a?.field ?? b` for a missing object. */
  function fallback(node) {
    const left = strip(node.left);
    const stored = kind(node);
    const held = local("maybe", OBJECT);
    if (ts.isPropertyAccessExpression(left) && left.questionDotToken) {
      if (left.expression.questionDotToken) refuse(left, "use one ?. at a time");
      const field = checker.getTypeOfPropertyOfType(checker.getNonNullableType(typeOf(left.expression)), left.name.text);
      const kept = kindOf(field, left);
      if (kept !== stored) refuse(node, "both sides of ?? need the same kind");
      const read = kind(left.expression) === OBJECT ? load(kept, `(local.get ${held})`, slot(left.name.text)) : refuse(left, "?. works on objects only");
      return `(block (result ${wasm(stored)}) (local.set ${held} ${value(left.expression)}) (if (result ${wasm(stored)}) (local.get ${held}) (then ${read}) (else ${value(node.right)})))`;
    }
    if (stored === NUMBER || stored === FLAG) refuse(node, "?? needs a value that can be missing");
    return `(block (result i32) (local.set ${held} ${value(left)}) (if (result i32) (local.get ${held}) (then (local.get ${held})) (else ${value(node.right)})))`;
  }

  /** The function a callback or a call stands for: an own top-level function, or a body written in place. */
  function callable(outer) {
    const node = strip(outer);
    if (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) return { body: node };
    if (ts.isIdentifier(node)) {
      const symbol = symbolOf(node);
      if (functions.has(symbol)) return { name: functions.get(symbol) };
      if (arrows.has(symbol)) return { body: arrows.get(symbol) };
    }
    return refuse(node, "only functions of this file can be called here");
  }
  const returnedKind = (target, node) => kindOf(checker.getReturnTypeOfSignature(checker.getSignatureFromDeclaration(target.body ?? target.name.node)), node);

  /** Calls a function with values that were already computed. */
  function invoke(target, values, result) {
    if (target.name) return `(call ${target.name.id} ${values.slice(0, target.name.parameters).map(({ code }) => code).join(" ")})`;
    const fn = target.body;
    if (scope.inlining.includes(fn)) refuse(fn, "a function inside a function cannot call itself; move it to the top level");
    scope.inlining.push(fn);
    const held = fn.parameters.slice(0, values.length).map((_, index) => {
      const name = local("argument", values[index].kind);
      return { name, code: `(local.set ${name} ${values[index].code})` };
    });
    const before = [...held.map(({ code }) => code), ...held.flatMap(({ name }, index) => bind(fn.parameters[index].name, `(local.get ${name})`, values[index].kind))];
    let code;
    if (ts.isBlock(fn.body)) {
      const label = `$return_${(counter += 1)}`;
      scope.returns.push({ label, kind: result });
      const body = fn.body.statements.map(statement).join("\n");
      scope.returns.pop();
      code = result === NOTHING ? `(block ${label} ${before.join("\n")}\n${body})` : `(block ${label} (result ${wasm(result)}) ${before.join("\n")}\n${body}\n(unreachable))`;
    } else if (result === NOTHING) {
      code = [...before, effect(fn.body)].join("\n");
    } else {
      code = sequence(result, before, value(fn.body));
    }
    scope.inlining.pop();
    return code;
  }

  function parameters(node) {
    for (const parameter of node.parameters) {
      if (parameter.initializer || parameter.questionToken || parameter.dotDotDotToken) refuse(parameter, "parameters need a plain name and type, without default, ? or ...");
    }
  }

  /** The list functions, each as one bounded loop. */
  function listCall(node, name, list) {
    const element = elementKind(list);
    const held = local("list", LIST);
    const index = local("index", OBJECT);
    const item = local("item", element);
    const [first, second] = node.arguments;
    const result = kind(node);
    const before = [`(local.set ${held} ${value(list)})`, `(local.set ${index} ${i32(0)})`];
    const entry = { code: `(local.get ${item})`, kind: element };
    const position = { code: `(f64.convert_i32_u (local.get ${index}))`, kind: NUMBER };
    const label = (counter += 1);
    const loop = (body) => `(block $done_${label} (loop $next_${label}
(br_if $done_${label} (i32.ge_u (local.get ${index}) (i32.load offset=4 (local.get ${held}))))
(local.set ${item} ${load(element, `(i32.add (i32.load (local.get ${held})) (i32.shl (local.get ${index}) ${i32(3)}))`)})
${body}
(local.set ${index} (i32.add (local.get ${index}) ${i32(1)})) (br $next_${label})))`;
    if (name === "includes") {
      const wanted = local("wanted", element);
      before.push(`(local.set ${wanted} ${value(first)})`);
      const same = element === TEXT ? `(call ${use("str_eq")} (local.get ${item}) (local.get ${wanted}))` : `(${wasm(element)}.eq (local.get ${item}) (local.get ${wanted}))`;
      const found = local("found", FLAG);
      return sequence(FLAG, [...before, `(local.set ${found} ${i32(0)})`, loop(`(if ${same} (then (local.set ${found} ${i32(1)}) (br $done_${label})))`)], `(local.get ${found})`);
    }
    const target = callable(first);
    const test = () => invoke(target, [entry, position], FLAG);
    if (["some", "every", "filter", "find"].includes(name)) {
      if (returnedKind(target, first) !== FLAG) refuse(first, `${name} needs a function that returns true or false`);
    }
    if (name === "some" || name === "every") {
      const answer = local("answer", FLAG);
      const [start, stop] = name === "some" ? [0, test()] : [1, `(i32.eqz ${test()})`];
      return sequence(FLAG, [...before, `(local.set ${answer} ${i32(start)})`, loop(`(if ${stop} (then (local.set ${answer} ${i32(1 - start)}) (br $done_${label})))`)], `(local.get ${answer})`);
    }
    if (name === "find") {
      if (element === NUMBER || element === FLAG) refuse(node, "find works on objects and texts");
      const answer = local("answer", element);
      return sequence(element, [...before, `(local.set ${answer} ${i32(0)})`, loop(`(if ${test()} (then (local.set ${answer} (local.get ${item})) (br $done_${label})))`)], `(local.get ${answer})`);
    }
    if (name === "reduce") {
      if (!second) refuse(node, "reduce needs a start value");
      const sum = local("sum", result);
      before.push(`(local.set ${sum} ${value(second)})`);
      const next = invoke(target, [{ code: `(local.get ${sum})`, kind: result }, entry, position], result);
      return sequence(result, [...before, loop(`(local.set ${sum} ${next})`)], `(local.get ${sum})`);
    }
    if (name === "forEach") {
      const visit = returnedKind(target, first);
      const call = invoke(target, [entry, position], visit);
      return [...before, loop(visit === NOTHING ? call : `(drop ${call})`)].join("\n");
    }
    if (name === "filter" || name === "map") {
      const made = local("made", LIST);
      const count = local("count", OBJECT);
      const kept = name === "filter" ? element : elementKind(node);
      before.push(`(local.set ${made} (call $new ${i32(8)}))`, `(local.set ${count} ${i32(0)})`,
        `(i32.store (local.get ${made}) (call $new (i32.shl (i32.load offset=4 (local.get ${held})) ${i32(3)})))`);
      const push = (code) => `${store(kept, `(i32.add (i32.load (local.get ${made})) (i32.shl (local.get ${count}) ${i32(3)}))`, code)} (local.set ${count} (i32.add (local.get ${count}) ${i32(1)}))`;
      const body = name === "filter" ? `(if ${test()} (then ${push(`(local.get ${item})`)}))` : push(invoke(target, [entry, position], kept));
      return sequence(LIST, [...before, loop(body), `(i32.store offset=4 (local.get ${made}) (local.get ${count}))`], `(local.get ${made})`);
    }
    return refuse(node, `the list function ${name} is not available`);
  }

  function mathCall(node, name) {
    const values = node.arguments.map((argument) => (ts.isSpreadElement(argument) ? refuse(argument, "... is not available; use reduce to compare a list") : value(argument)));
    if (name === "round") return `(call ${use("round")} ${values[0]})`;
    if (["floor", "ceil", "trunc", "abs"].includes(name)) return `(f64.${name} ${values[0]})`;
    if (name === "min" || name === "max") return values.reduce((left, right) => `(f64.${name} ${left} ${right})`);
    return refuse(node, `Math.${name} is not available`);
  }

  function call(node) {
    const target = strip(node.expression);
    if (node.questionDotToken || (ts.isPropertyAccessExpression(target) && target.questionDotToken)) refuse(node, "check for a missing value with if before calling it");
    if (ts.isPropertyAccessExpression(target)) {
      const name = target.name.text;
      const owner = strip(target.expression);
      if (ts.isIdentifier(owner) && owner.text === "Math") return mathCall(node, name);
      const stored = kind(owner);
      if (stored === LIST) return listCall(node, name, owner);
      const given = node.arguments.map(value);
      if (stored === TEXT) {
        const helper = { startsWith: "starts", endsWith: "ends", includes: "contains" }[name] ?? refuse(node, `the text function ${name} is not available`);
        return `(call ${use(helper)} ${value(owner)} ${given[0]})`;
      }
      const helper = checker.getNonNullableType(typeOf(owner)).symbol?.name === "AppRecord" && { has: "record_has", text: "record_text", whole: "record_whole", flag: "record_flag" }[name];
      if (helper) return `(call ${use(helper)} ${value(owner)} ${given[0]})`;
      return refuse(node, `${name} cannot be called`);
    }
    if (ts.isIdentifier(target)) {
      const symbol = symbolOf(target);
      if (symbol.declarations?.every((declaration) => declaration.getSourceFile() !== file)) {
        if (!["cart", "product", "record"].includes(target.text)) refuse(node, `${target.text} is not available`);
        return `(call ${use(target.text)} ${node.arguments.map(value).join(" ")})`;
      }
    }
    const found = callable(target);
    if (found.body) parameters(found.body);
    return invoke(found, node.arguments.map((argument) => ({ code: value(argument), kind: kind(argument) })), kind(node));
  }

  function objectLiteral(node) {
    const made = local("object", OBJECT);
    const fields = node.properties.map((property) => {
      const named = ts.isShorthandPropertyAssignment(property) || (ts.isPropertyAssignment(property) && (ts.isIdentifier(property.name) || ts.isStringLiteral(property.name)));
      if (!named) refuse(property, "write objects as { name: value }");
      const source = ts.isPropertyAssignment(property) ? property.initializer : property.name;
      return store(kind(source), `(local.get ${made})`, value(source), slot(property.name.text));
    });
    return `(block (result i32) (local.set ${made} (call $new ${i32("@SIZE@")}))\n${fields.join("\n")} (local.get ${made}))`;
  }

  function arrayLiteral(node) {
    const made = local("list", LIST);
    const entries = node.elements.map((element, index) => {
      if (ts.isSpreadElement(element) || ts.isOmittedExpression(element)) refuse(element, "write every entry of a list");
      return store(kind(element), `(i32.load (local.get ${made}))`, value(element), index ? `offset=${index * 8}` : "");
    });
    return `(block (result i32) (local.set ${made} (call $new ${i32(8)})) (i32.store (local.get ${made}) (call $new ${i32(entries.length * 8)}))
(i32.store offset=4 (local.get ${made}) ${i32(entries.length)})\n${entries.join("\n")} (local.get ${made}))`;
  }

  function access(node) {
    if (node.questionDotToken) refuse(node, "use ?. only together with ??, for example product(id)?.stock ?? 0");
    const stored = kind(node.expression);
    if (stored === LIST && node.name.text === "length") return `(f64.convert_i32_u (i32.load offset=4 ${value(node.expression)}))`;
    if (stored !== OBJECT) refuse(node, `${node.name.text} is not available here`);
    if (checker.getNonNullableType(typeOf(node.expression)).symbol?.name === "AppRecord") refuse(node, "read a record field with text(), whole() or flag()");
    return load(kind(node), value(node.expression), slot(node.name.text));
  }

  function value(outer) {
    const node = strip(outer);
    if (node !== outer && kind(node) !== kind(outer)) refuse(outer, "as cannot change the kind of a value");
    if (ts.isNonNullExpression(node)) return `(call ${use("present")} ${value(node.expression)})`;
    if (ts.isNumericLiteral(node)) return wholeNumber(node);
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return text(node.text);
    if (ts.isTemplateExpression(node)) refuse(node, "texts cannot be put together; choose between fixed texts");
    if (node.kind === K.TrueKeyword) return i32(1);
    if (node.kind === K.FalseKeyword) return i32(0);
    if (isNothing(node)) return i32(0);
    if (ts.isIdentifier(node)) return variable(node).get;
    if (ts.isPropertyAccessExpression(node)) return access(node);
    if (ts.isElementAccessExpression(node)) {
      if (kind(node.expression) !== LIST || kind(node.argumentExpression) !== NUMBER) refuse(node, "only lists can be read with [ ]");
      return load(kind(node), `(call ${use("at")} ${value(node.expression)} ${value(node.argumentExpression)})`);
    }
    if (ts.isPrefixUnaryExpression(node)) {
      if (node.operator === K.ExclamationToken) return condition(node);
      if (node.operator === K.MinusToken || node.operator === K.PlusToken) {
        numbersOnly(node, node.operand);
        return node.operator === K.MinusToken ? `(f64.neg ${value(node.operand)})` : value(node.operand);
      }
      if (node.operator === K.PlusPlusToken || node.operator === K.MinusMinusToken) return step(node, false);
    }
    if (ts.isPostfixUnaryExpression(node)) return step(node, false);
    if (ts.isBinaryExpression(node)) return ASSIGNMENTS.has(node.operatorToken.kind) ? assign(node, false) : binary(node);
    if (ts.isConditionalExpression(node)) {
      const stored = kind(node);
      return `(if (result ${wasm(stored)}) ${condition(node.condition)} (then ${value(node.whenTrue)}) (else ${value(node.whenFalse)}))`;
    }
    if (ts.isCallExpression(node)) return call(node);
    if (ts.isObjectLiteralExpression(node)) return objectLiteral(node);
    if (ts.isArrayLiteralExpression(node)) return arrayLiteral(node);
    return refuse(node, `${K[node.kind]} is not available in hooks`);
  }

  /** An expression whose value nobody reads. */
  function effect(outer) {
    const node = strip(outer);
    if (ts.isBinaryExpression(node) && ASSIGNMENTS.has(node.operatorToken.kind)) return assign(node, true);
    if ((ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node)) && [K.PlusPlusToken, K.MinusMinusToken].includes(node.operator)) return step(node, true);
    if (!ts.isCallExpression(node)) refuse(node, "this statement does nothing");
    const code = call(node);
    return kind(node) === NOTHING ? code : `(drop ${code})`;
  }

  /** Gives a name, or the names of `{ a, b }`, their values. */
  function bind(name, code, stored) {
    if (ts.isIdentifier(name)) {
      const symbol = checker.getSymbolAtLocation(name);
      const held = local(name.text, stored);
      scope.names.set(symbol, held);
      return [`(local.set ${held} ${code})`];
    }
    if (!ts.isObjectBindingPattern(name) || stored !== OBJECT) refuse(name, "only { a, b } can be taken apart");
    const held = local("whole", OBJECT);
    return [`(local.set ${held} ${code})`, ...name.elements.flatMap((element) => {
      if (element.dotDotDotToken || element.initializer || (element.propertyName && !ts.isIdentifier(element.propertyName))) refuse(element, "write { a, b } or { a: b } without defaults or ...");
      const field = (element.propertyName ?? element.name).text;
      const inner = kindOf(checker.getTypeAtLocation(element), element);
      return bind(element.name, load(inner, `(local.get ${held})`, slot(field)), inner);
    })];
  }

  function declare(list) {
    if (!(list.flags & (ts.NodeFlags.Const | ts.NodeFlags.Let))) refuse(list, "use const or let");
    return list.declarations.map((declaration) => {
      const { initializer, name } = declaration;
      if (initializer && (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer))) {
        if (!(list.flags & ts.NodeFlags.Const) || !ts.isIdentifier(name)) refuse(declaration, "keep a function in a const");
        parameters(initializer);
        arrows.set(checker.getSymbolAtLocation(name), initializer);
        return "";
      }
      if (!initializer) {
        if (!ts.isIdentifier(name)) refuse(declaration, "this needs a value");
        scope.names.set(checker.getSymbolAtLocation(name), local(name.text, kind(name)));
        return "";
      }
      return bind(name, value(initializer), kind(initializer)).join("\n");
    }).join("\n");
  }

  function repeated(node, { before = "", test, after = "", body }) {
    const label = (counter += 1);
    scope.loops.push({ leave: `$leave_${label}`, again: `$again_${label}` });
    const inner = statement(body);
    scope.loops.pop();
    return `${before}(block $leave_${label} (loop $loop_${label} ${test ? `(br_if $leave_${label} (i32.eqz ${test}))` : ""}
(block $again_${label} ${inner})
${after} (br $loop_${label})))`;
  }

  function listLoop(node) {
    if (!ts.isVariableDeclarationList(node.initializer) || kind(node.expression) !== LIST) refuse(node, "for ... of runs over a list");
    const element = elementKind(node.expression);
    const list = local("list", LIST);
    const index = local("index", OBJECT);
    const label = (counter += 1);
    const item = load(element, `(i32.add (i32.load (local.get ${list})) (i32.shl (local.get ${index}) ${i32(3)}))`);
    const source = value(node.expression);
    const bound = bind(node.initializer.declarations[0].name, item, element).join("\n");
    scope.loops.push({ leave: `$leave_${label}`, again: `$again_${label}` });
    const inner = statement(node.statement);
    scope.loops.pop();
    return `(local.set ${list} ${source}) (local.set ${index} ${i32(0)})
(block $leave_${label} (loop $loop_${label} (br_if $leave_${label} (i32.ge_u (local.get ${index}) (i32.load offset=4 (local.get ${list}))))
(block $again_${label} ${bound}\n${inner})
(local.set ${index} (i32.add (local.get ${index}) ${i32(1)})) (br $loop_${label})))`;
  }

  function choice(node) {
    const stored = kind(node.expression);
    const held = local("choice", stored);
    const label = (counter += 1);
    const clauses = node.caseBlock.clauses;
    const same = (clause) => (stored === TEXT ? `(call ${use("str_eq")} (local.get ${held}) ${value(clause.expression)})` : `(${wasm(stored)}.eq (local.get ${held}) ${value(clause.expression)})`);
    const tests = clauses.map((clause, index) => (ts.isCaseClause(clause) ? `(br_if $case_${label}_${index} ${same(clause)})` : "")).join("\n");
    const otherwise = clauses.findIndex((clause) => ts.isDefaultClause(clause));
    scope.loops.push({ leave: `$leave_${label}`, again: scope.loops.at(-1)?.again });
    let code = `${tests} (br ${otherwise < 0 ? `$leave_${label}` : `$case_${label}_${otherwise}`})`;
    clauses.forEach((clause, index) => {
      code = `(block $case_${label}_${index} ${code})\n${clause.statements.map(statement).join("\n")}`;
    });
    scope.loops.pop();
    return `(local.set ${held} ${value(node.expression)}) (block $leave_${label} ${code})`;
  }

  function statement(node) {
    if (ts.isBlock(node)) return node.statements.map(statement).join("\n");
    if (ts.isVariableStatement(node)) return declare(node.declarationList);
    if (ts.isExpressionStatement(node)) return effect(node.expression);
    if (ts.isEmptyStatement(node) || ts.isInterfaceDeclaration(node) || ts.isTypeAliasDeclaration(node)) return "";
    if (ts.isIfStatement(node)) {
      const otherwise = node.elseStatement ? ` (else ${statement(node.elseStatement)})` : "";
      return `(if ${condition(node.expression)} (then ${statement(node.thenStatement)})${otherwise})`;
    }
    if (ts.isReturnStatement(node)) {
      const target = scope.returns.at(-1);
      const code = node.expression && target.kind !== NOTHING ? value(node.expression) : "";
      return target.label ? `(br ${target.label} ${code})` : `(return ${code})`;
    }
    if (ts.isForStatement(node)) {
      const before = node.initializer ? (ts.isVariableDeclarationList(node.initializer) ? declare(node.initializer) : effect(node.initializer)) : "";
      const test = node.condition && condition(node.condition);
      return repeated(node, { before, test, after: node.incrementor ? effect(node.incrementor) : "", body: node.statement });
    }
    if (ts.isWhileStatement(node)) return repeated(node, { test: condition(node.expression), body: node.statement });
    if (ts.isForOfStatement(node)) return listLoop(node);
    if (ts.isSwitchStatement(node)) return choice(node);
    if (ts.isBreakStatement(node) || ts.isContinueStatement(node)) {
      const target = scope.loops.at(-1);
      if (node.label || !target) refuse(node, "break and continue belong to the loop around them");
      return `(br ${ts.isBreakStatement(node) ? target.leave : target.again})`;
    }
    return refuse(node, `${K[node.kind]} is not available in hooks`);
  }

  const inScope = (work) => {
    scope = { names: new Map(), locals: [], returns: [], loops: [], inlining: [] };
    return work();
  };

  function define(id, node) {
    inScope(() => {
      const signature = checker.getSignatureFromDeclaration(node);
      const result = kindOf(checker.getReturnTypeOfSignature(signature), node);
      const given = node.parameters.map((parameter) => ({ name: `$given_${(counter += 1)}`, kind: kind(parameter), parameter }));
      const bound = given.flatMap((entry) => bind(entry.parameter.name, `(local.get ${entry.name})`, entry.kind));
      let body;
      if (ts.isBlock(node.body)) {
        scope.returns.push({ kind: result });
        body = `${node.body.statements.map(statement).join("\n")}${result === NOTHING ? "" : "\n(unreachable)"}`;
      } else {
        body = result === NOTHING ? effect(node.body) : value(node.body);
      }
      output.push(`(func ${id} ${given.map((entry) => `(param ${entry.name} ${wasm(entry.kind)})`).join(" ")} ${result === NOTHING ? "" : `(result ${wasm(result)})`} ${scope.locals.join(" ")}\n${bound.join("\n")}\n${body})`);
    });
  }

  /** Reads the top level: functions first, so their order does not matter, then the constants in order. */
  function topLevel() {
    const defined = [];
    const constants = [];
    let entry = null;
    const own = (symbol, name, node) => {
      parameters(node);
      if (node.typeParameters) refuse(node, "generic functions are not available; write the concrete type");
      const id = `$own_${name.replace(/[^A-Za-z0-9_]/g, "_")}_${(counter += 1)}`;
      const known = { id, node, parameters: node.parameters.length };
      functions.set(symbol, known);
      defined.push(known);
      return known;
    };
    for (const node of file.statements) {
      const exported = node.modifiers?.some((modifier) => modifier.kind === K.ExportKeyword);
      if (ts.isFunctionDeclaration(node) && node.name && node.body) {
        const known = own(checker.getSymbolAtLocation(node.name), node.name.text, node);
        if (exported && node.name.text === "evaluate") entry = known;
      } else if (ts.isVariableStatement(node)) {
        if (!(node.declarationList.flags & ts.NodeFlags.Const)) refuse(node, "values outside of functions must be const");
        for (const declaration of node.declarationList.declarations) {
          const { initializer, name } = declaration;
          if (!ts.isIdentifier(name) || !initializer) refuse(declaration, "a constant needs a name and a value");
          const symbol = checker.getSymbolAtLocation(name);
          if (ts.isArrowFunction(initializer) || ts.isFunctionExpression(initializer)) {
            const known = own(symbol, name.text, initializer);
            if (exported && name.text === "evaluate") entry = known;
          } else constants.push([symbol, name, initializer]);
        }
      } else if (!ts.isInterfaceDeclaration(node) && !ts.isTypeAliasDeclaration(node) && node.kind !== K.EmptyStatement) {
        refuse(node, "a hook file holds constants, types and functions only");
      }
    }
    if (!entry) throw new HookError(1, "export a function named evaluate(kind: HookKind, input: HookInput): HookOutcome");
    return { defined, constants, entry };
  }

  const { defined, constants, entry } = topLevel();
  const setup = inScope(() => {
    const code = constants.map(([symbol, name, initializer]) => {
      const stored = kind(initializer);
      const id = `$const_${name.text.replace(/[^A-Za-z0-9_]/g, "_")}_${(counter += 1)}`;
      const start = `(global.set ${id} ${value(initializer)})`;
      globals.set(symbol, id);
      output.push(`(global ${id} (mut ${wasm(stored)}) (${wasm(stored)}.const 0))`);
      return start;
    });
    return `(func $setup ${scope.locals.join(" ")}\n${code.join("\n")})`;
  });
  defined.forEach(({ id, node }) => define(id, node));

  // The entry reads the cart once, runs the program and writes the typed answer.
  const chosen = HOOKS.map((name) => text(name)).reduceRight((otherwise, name, index) => `(if (result i32) (i32.eq (local.get $kind) ${i32(index)}) (then ${name}) (else ${otherwise}))`);
  const named = (field) => `(i32.store ${slot(field)} (local.get $in) (call ${use("input_text")} (local.get $doc) ${text(field)}))`;
  const given = ["taxStatus", "salesChannel", "customerGroup"].filter((field) => slots.has(field)).map(named);
  if (slots.has("shippingCosts")) given.push(`(f64.store ${slot("shippingCosts")} (local.get $in) (call ${use("input_shipping")} (local.get $doc) ${text("shippingCosts")} ${text("totalPrice")}))`);
  const main = `(func (export "evaluate") (param $kind i32) (param $at i32) (param $length i32) (result i32) (local $doc i32) (local $in i32) (local $out i32) (local $minor f64) (local $reason i32)
(call $host_cart ${i32(256)})
(local.set $doc (call $new ${i32(8)})) (i32.store (local.get $doc) (local.get $at)) (i32.store offset=4 (local.get $doc) (local.get $length))
(local.set $in (call $new ${i32("@SIZE@")}))
${given.join("\n")}
(call $setup)
(local.set $out (call ${entry.id} ${[chosen, "(local.get $in)"].slice(0, entry.parameters).join(" ")}))
(local.set $minor (f64.load ${slot("adjustment")} (local.get $out)))
(if (f64.ne (f64.trunc (local.get $minor)) (local.get $minor)) (then (drop (call $whole_minor_units_required))))
(if (i32.eqz (f64.le (f64.abs (local.get $minor)) (f64.const 100000000))) (then (drop (call $amount_out_of_range))))
(i64.store ${i32(208)} (i64.trunc_f64_s (local.get $minor)))
(i64.store align=4 ${i32(216)} (i64.load align=4 ${i32(272)})) (i32.store8 ${i32(224)} (i32.load8_u ${i32(280)}))
(i32.store8 ${i32(232)} (i32.load ${slot("accepted")} (local.get $out)))
(local.set $reason (i32.load ${slot("reasonCode")} (local.get $out)))
(i64.store align=4 ${i32(236)} (i64.load align=4 (local.get $reason)))
${i32(208)})`;

  // Helpers can add fields of their own, so the size of an object is known only now.
  const parts = closure(helpers);
  parts.flatMap((helper) => helper.slots ?? []).forEach(slot);
  const size = String(slots.size * 8);
  const helped = parts.map((helper) => (helper.slots ?? []).reduce((code, name) => code.replaceAll(`@${name}@`, slots.get(name) * 8), helper.text));
  const host = new Set(parts.map((helper) => helper.host).filter(Boolean));
  const imports = [
    `(import "host" "memory" (memory 1 16))`, `(import "host" "realloc" (func $realloc (param i32 i32 i32 i32) (result i32)))`,
    `(import "host" "cart" (func $host_cart (param i32)))`,
    ...(host.has("product") ? [`(import "host" "product" (func $host_product (param i32 i32 i32)))`] : []),
    ...(host.has("record") ? [`(import "host" "record" (func $host_record (param i32 i32 i32 i32 i32)))`] : []),
  ];
  if (data > 32768) throw new HookError(1, "the fixed texts of this hook are too large");
  const guest = [...imports, ...parts.flatMap((helper) => helper.globals ?? []), ...output.filter((part) => part.startsWith("(global")), ...segments, 
    ...[...helped, setup, ...output.filter((part) => !part.startsWith("(global")), main].map(numbered)].join("\n").replaceAll("@SIZE@", size);
  return component({ guest: compact(guest, new Set(TRAPS)), heap: data, host });
}

/** Replaces the names of parameters and locals by their positions, which a function declares in far less text. */
function numbered(code) {
  const names = new Map();
  const declared = code.replace(/\((param|local) (\$[A-Za-z0-9_]+) (i32|i64|f64)\)/g, (_, what, name, type) => {
    names.set(name, names.size);
    return `(${what} ${type})`;
  }).replace(/(?:\(local [a-z0-9]+\)\s*){2,}/g, (run) => `(local ${[...run.matchAll(/local ([a-z0-9]+)/g)].map(([, type]) => type).join(" ")})`);
  return declared.replace(/\(local\.(get|set) (\$[A-Za-z0-9_]+)/g, (_, what, name) => `(local.${what} ${names.get(name)}`);
}

/** Writes the same module with short names and without spare spaces; the rules that can stop a hook keep their names. */
function compact(code, kept) {
  const names = new Map();
  const short = (name) => {
    if (kept.has(name.slice(1))) return name;
    if (!names.has(name)) names.set(name, `$${names.size.toString(36)}`);
    return names.get(name);
  };
  return code.replace(/\$[A-Za-z0-9_]+/g, short).replace(/\s+/g, " ").replace(/ ?([()]) ?/g, "$1").replaceAll(")(func", ")\n(func");
}
