use super::{TestResult, complexities};

#[test]
fn loops_branches_and_comprehensions() -> TestResult {
    let text = r"
def f(xs):
    for x in xs:
        if x > 0:
            pass
        elif x < 0:
            pass
        else:
            pass
    return [y for y in xs if y]
";
    assert_eq!(complexities("a.py", text)?, [6]);
    Ok(())
}

#[test]
fn except_nests() -> TestResult {
    let text = r"
def f():
    try:
        g()
    except ValueError:
        if h():
            pass
    finally:
        pass
";
    assert_eq!(complexities("a.py", text)?, [3]);
    Ok(())
}

#[test]
fn boolean_operators_and_conditional_expressions() -> TestResult {
    let text = r"
def f(a, b, c):
    x = a and b or c
    return 1 if x else 2
";
    assert_eq!(complexities("a.py", text)?, [3]);
    Ok(())
}

#[test]
fn lambdas_add_nesting() -> TestResult {
    let text = r"
def f(xs):
    return map(lambda x: 1 if x else 2, xs)
";
    assert_eq!(complexities("a.py", text)?, [2]);
    Ok(())
}

#[test]
fn match_scores_one() -> TestResult {
    let text = r"
def f(x):
    match x:
        case 1:
            return 'one'
        case _:
            return 'other'
";
    assert_eq!(complexities("a.py", text)?, [1]);
    Ok(())
}

#[test]
fn methods_are_measured_separately() -> TestResult {
    let text = r"
class A:
    def a(self, x):
        if x:
            pass

    def b(self, xs):
        while xs:
            xs.pop()
";
    assert_eq!(complexities("a.py", text)?, [1, 1]);
    Ok(())
}
