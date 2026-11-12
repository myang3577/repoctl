use super::{TestResult, complexities};

#[test]
fn nested_loops_and_labeled_continue() -> TestResult {
    let text = r"package a

func f(xs []int) int {
	t := 0
outer:
	for _, x := range xs {
		for i := 2; i < x; i++ {
			if x%i == 0 {
				continue outer
			}
		}
		t += x
	}
	return t
}
";
    assert_eq!(complexities("a.go", text)?, [1 + 2 + 3 + 1]);
    Ok(())
}

#[test]
fn else_if_chain_and_logical_runs() -> TestResult {
    let text = r"package a

func f(a, b, c bool) int {
	if a && b || c {
		return 1
	} else if b {
		return 2
	} else {
		return 3
	}
}
";
    assert_eq!(complexities("a.go", text)?, [3 + 2]);
    Ok(())
}

#[test]
fn switch_select_and_goto() -> TestResult {
    let text = r"package a

func f(n int, c chan int) int {
	switch n {
	case 1:
		return 1
	default:
		break
	}
	select {
	case v := <-c:
		return v
	}
	goto end
end:
	return 0
}
";
    assert_eq!(complexities("a.go", text)?, [3]);
    Ok(())
}

#[test]
fn type_switch_counts_once() -> TestResult {
    let text = r"package a

func f(v any) int {
	switch v.(type) {
	case int:
		return 1
	case string:
		return 2
	}
	return 0
}
";
    assert_eq!(complexities("a.go", text)?, [1]);
    Ok(())
}

#[test]
fn closures_add_nesting_and_methods_are_measured_separately() -> TestResult {
    let text = r"package a

func f(xs []int) {
	g := func(x int) {
		if x > 0 {
			return
		}
	}
	g(xs[0])
}

type T struct{}

func (t T) m(a bool) {
	if a {
		return
	}
}
";
    assert_eq!(complexities("a.go", text)?, [2, 1]);
    Ok(())
}

#[test]
fn nested_if_in_else_block_nests() -> TestResult {
    let text = r"package a

func f(a, b bool) int {
	if a {
		return 1
	} else {
		if b {
			return 2
		}
	}
	return 0
}
";
    assert_eq!(complexities("a.go", text)?, [1 + 1 + 2]);
    Ok(())
}

#[test]
fn ifs_inside_else_if_and_else_bodies_nest_one_level() -> TestResult {
    let text = r"package a

func f(a, b, c, d bool) {
	if a {
	} else if b {
		if c {
		}
	} else {
		if d {
		}
	}
}
";
    assert_eq!(complexities("a.go", text)?, [1 + 1 + 2 + 1 + 2]);
    Ok(())
}
