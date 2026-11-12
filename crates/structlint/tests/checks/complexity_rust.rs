use super::{TestResult, complexities};

#[test]
fn sum_of_primes_example_scores_seven() -> TestResult {
    let text = r"
fn sum_of_primes(max: u32) -> u32 {
    let mut total = 0;
    'outer: for i in 1..=max {
        for j in 2..i {
            if i % j == 0 {
                continue 'outer;
            }
        }
        total += i;
    }
    total
}
";
    assert_eq!(complexities("a.rs", text)?, [7]);
    Ok(())
}

#[test]
fn match_scores_one() -> TestResult {
    let text = r#"
fn words(n: u32) -> &'static str {
    match n {
        1 => "one",
        2 => "a couple",
        _ => "lots",
    }
}
"#;
    assert_eq!(complexities("a.rs", text)?, [1]);
    Ok(())
}

#[test]
fn else_if_chain_does_not_nest() -> TestResult {
    let text = r"
fn f(xs: &[i32]) {
    for x in xs {
        if *x > 0 {
        } else if *x < 0 {
        } else {
        }
    }
}
";
    assert_eq!(complexities("a.rs", text)?, [5]);
    Ok(())
}

#[test]
fn ifs_inside_else_if_and_else_bodies_nest_one_level() -> TestResult {
    let text = r"
fn f(a: bool, b: bool, c: bool, d: bool) {
    if a {
    } else if b {
        if c {}
    } else {
        if d {}
    }
}
";
    assert_eq!(complexities("a.rs", text)?, [1 + 1 + 2 + 1 + 2]);
    Ok(())
}

#[test]
fn each_run_of_logical_operators_adds_one() -> TestResult {
    let text = r"
fn f(a: bool, b: bool, c: bool, d: bool, e: bool, g: bool) -> bool {
    if a && b && c || d || e && g {
        return true;
    }
    (a || b) && !(c || d)
}
";
    assert_eq!(complexities("a.rs", text)?, [1 + 3 + 2 + 1]);
    Ok(())
}

#[test]
fn closures_add_nesting() -> TestResult {
    let text = r"
fn f(xs: &[i32]) -> usize {
    xs.iter().filter(|x| if **x > 0 { true } else { false }).count()
}
";
    assert_eq!(complexities("a.rs", text)?, [3]);
    Ok(())
}

#[test]
fn let_else_adds_one() -> TestResult {
    let text = r"
fn f(x: Option<i32>) -> i32 {
    let Some(y) = x else {
        return 0;
    };
    y
}
";
    assert_eq!(complexities("a.rs", text)?, [1]);
    Ok(())
}

#[test]
fn nested_functions_count_toward_the_outer_function() -> TestResult {
    let text = r"
fn outer() {
    fn inner(x: bool) {
        if x {}
    }
}
";
    assert_eq!(complexities("a.rs", text)?, [2]);
    Ok(())
}

#[test]
fn methods_are_measured_separately() -> TestResult {
    let text = r"
struct S;
impl S {
    fn a(&self, x: bool) { if x {} }
    fn b(&self) { loop { break; } }
}
";
    assert_eq!(complexities("a.rs", text)?, [1, 1]);
    Ok(())
}

#[test]
fn let_chain_is_one_run_of_a_logical_operator() -> TestResult {
    let text = r"
fn f(x: Option<u8>, y: Option<u8>, c: bool) -> u8 {
    if let Some(a) = x
        && let Some(b) = y
        && c
    {
        return a + b;
    }
    0
}
";
    assert_eq!(complexities("a.rs", text)?, [2]);
    Ok(())
}
