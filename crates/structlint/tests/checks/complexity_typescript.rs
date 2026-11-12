use super::{TestResult, complexities};

#[test]
fn labeled_continue_and_ternary() -> TestResult {
    let text = r"
function f(xs: number[]): number {
  let t = 0;
  outer: for (const x of xs) {
    for (let i = 2; i < x; i++) {
      if (x % i === 0) {
        continue outer;
      }
    }
    t += x > 0 ? x : 0;
  }
  return t;
}
";
    assert_eq!(complexities("a.ts", text)?, [9]);
    Ok(())
}

#[test]
fn switch_catch_and_nullish_coalescing() -> TestResult {
    let text = r"
function f(n: number, s?: string): string {
  switch (n) {
    case 1:
      return 'one';
    default:
      break;
  }
  try {
    return s ?? 'none';
  } catch (error) {
    return 'error';
  }
}
";
    assert_eq!(complexities("a.ts", text)?, [2]);
    Ok(())
}

#[test]
fn else_if_chain_and_logical_runs() -> TestResult {
    let text = r"
function f(a: boolean, b: boolean, c: boolean): number {
  if (a && b || c) {
    return 1;
  } else if (b) {
    return 2;
  } else {
    return 3;
  }
}
";
    assert_eq!(complexities("a.ts", text)?, [3 + 2]);
    Ok(())
}

#[test]
fn nested_arrow_functions_add_nesting() -> TestResult {
    let text = r"
const f = (xs: number[]) => {
  return xs.filter((x) => {
    if (x > 0) {
      return true;
    }
    return false;
  });
};
";
    assert_eq!(complexities("a.ts", text)?, [2]);
    Ok(())
}

#[test]
fn class_methods_are_measured_separately() -> TestResult {
    let text = r"
class A {
  a(x: boolean): void {
    if (x) {}
  }
  b(xs: number[]): void {
    while (xs.length > 0) { xs.pop(); }
  }
}
";
    assert_eq!(complexities("a.ts", text)?, [1, 1]);
    Ok(())
}

#[test]
fn tsx_files_parse() -> TestResult {
    let text = r"
export function View(props: { on: boolean }) {
  return props.on ? <div>on</div> : <div>off</div>;
}
";
    assert_eq!(complexities("a.tsx", text)?, [1]);
    Ok(())
}
