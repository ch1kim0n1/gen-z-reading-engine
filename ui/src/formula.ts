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
      return e.name in env ? env[e.name] : NaN;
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
