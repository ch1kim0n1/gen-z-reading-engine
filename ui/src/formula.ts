/* Arithmetic for scene figures: the same grammar as crates/teaching/src/formula.rs.
   Parses data into a tree and evaluates it; never runs model text as code. */

export type Expr =
  | { k: "num"; v: number }
  | { k: "var"; name: string }
  | { k: "neg"; e: Expr }
  | { k: "bin"; op: string; a: Expr; b: Expr }
  | { k: "call"; f: string; args: Expr[] };

const FUNCTIONS = ["min", "max", "round", "abs", "sqrt", "floor", "ceil"];

export function parse(src: string): Expr | null {
  if (src.length > 200) return null;
  const toks = src.match(/\d*\.?\d+|[A-Za-z_]\w*|[-+*/^(),]|\S/g) ?? [];
  let at = 0;
  let depth = 0;
  const fail = () => {
    throw new Error("bad formula");
  };
  const eat = (t: string) => (toks[at] === t ? (at++, true) : false);
  const deeper = () => {
    if (++depth > 24) fail();
  };
  const sum = (): Expr => {
    let left = product();
    for (;;) {
      if (eat("+")) left = { k: "bin", op: "+", a: left, b: product() };
      else if (eat("-")) left = { k: "bin", op: "-", a: left, b: product() };
      else return left;
    }
  };
  const product = (): Expr => {
    let left = power();
    for (;;) {
      if (eat("*")) left = { k: "bin", op: "*", a: left, b: power() };
      else if (eat("/")) left = { k: "bin", op: "/", a: left, b: power() };
      else return left;
    }
  };
  const power = (): Expr => {
    const base = unary();
    if (eat("^")) {
      deeper();
      const e = power();
      depth--;
      return { k: "bin", op: "^", a: base, b: e };
    }
    return base;
  };
  const unary = (): Expr => {
    if (eat("-")) {
      deeper();
      const e = unary();
      depth--;
      return { k: "neg", e };
    }
    if (eat("+")) return unary();
    return atom();
  };
  const atom = (): Expr => {
    const t = toks[at];
    if (t === undefined) fail();
    if (/^\d*\.?\d+$/.test(t)) {
      at++;
      return { k: "num", v: Number(t) };
    }
    if (/^[A-Za-z_]\w*$/.test(t)) {
      at++;
      if (eat("(")) {
        if (!FUNCTIONS.includes(t)) fail();
        deeper();
        const args = [sum()];
        while (eat(",")) args.push(sum());
        depth--;
        if (!eat(")")) fail();
        const two = t === "min" || t === "max";
        if ((two && args.length < 2) || (!two && args.length !== 1)) fail();
        return { k: "call", f: t, args };
      }
      return { k: "var", name: t };
    }
    if (eat("(")) {
      deeper();
      const e = sum();
      depth--;
      if (!eat(")")) fail();
      return e;
    }
    return fail();
  };
  try {
    const e = sum();
    return at === toks.length ? e : null;
  } catch {
    return null;
  }
}

export function evaluate(e: Expr, env: Record<string, number>): number {
  switch (e.k) {
    case "num":
      return e.v;
    case "var":
      // Own keys only: "constructor" and the like are not variables.
      return Object.hasOwn(env, e.name) ? env[e.name] : NaN;
    case "neg":
      return -evaluate(e.e, env);
    case "bin": {
      const a = evaluate(e.a, env);
      const b = evaluate(e.b, env);
      return e.op === "+" ? a + b : e.op === "-" ? a - b : e.op === "*" ? a * b : e.op === "/" ? a / b : a ** b;
    }
    case "call": {
      const v = e.args.map((x) => evaluate(x, env));
      switch (e.f) {
        case "min":
          return Math.min(...v);
        case "max":
          return Math.max(...v);
        case "round":
          return Math.round(v[0]);
        case "abs":
          return Math.abs(v[0]);
        case "sqrt":
          return Math.sqrt(v[0]);
        case "floor":
          return Math.floor(v[0]);
        default:
          return Math.ceil(v[0]);
      }
    }
  }
}

// Self-check: `node ui/src/formula.ts`. Same reference values and refusals as formula.rs.
if ((globalThis as { process?: { argv: string[] } }).process?.argv[1]?.endsWith("formula.ts")) {
  const env = { days: 10, rate: 2 };
  const ref: [string, number][] = [
    ["1 + 2 * 3", 7],
    ["(1 + 2) * 3", 9],
    ["2 ^ 3 ^ 2", 512],
    ["-days + 4", -6],
    ["1000 * days / rate", 5000],
    ["max(0, 100 - days * 15)", 0],
    ["min(days, rate, 7)", 2],
    ["round(days / 3)", 3],
  ];
  for (const [src, want] of ref) {
    const e = parse(src);
    if (!e || evaluate(e, env) !== want) throw new Error(`${src} should be ${want}`);
  }
  // The simulation reference: two parameters changed, outputs by hand.
  const silver = parse("1000 * days * armies")!;
  const left = parse("max(0, 400000 - silver)")!;
  for (const [days, armies, s, l] of [[10, 1, 10000, 390000], [30, 2, 60000, 340000], [100, 5, 500000, 0]]) {
    const v = evaluate(silver, { days, armies });
    if (v !== s || evaluate(left, { silver: v }) !== l) throw new Error(`simulation at ${days}, ${armies}`);
  }
  const bad = ["", "1 +", "(1 + 2", "alert(1)", "days; rm", "a.b", '"text"', "max(1)", "round(1, 2)", "1 2", "(".repeat(40), "1+".repeat(150),
    "constructor.constructor('alert(1)')()", "__proto__.x", "eval(1)", "import('fs')", "x => x", "`${days}`", "days[0]", "Function(1)"];
  for (const src of bad) if (parse(src) !== null) throw new Error(`${JSON.stringify(src)} should be refused`);
  if (!Number.isNaN(evaluate(parse("constructor * 1")!, {}))) throw new Error("prototype keys are not variables");
  console.log("formula ok");
}
