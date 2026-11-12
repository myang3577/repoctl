//! Cognitive complexity, as defined by G. Ann Campbell in the Sonar white paper (2017).
//!
//! Recursion is not counted, because a call cannot be resolved from syntax alone.

use tree_sitter::Node;

use crate::lang::Syntax;

/// Fields that hold the header of a branch. They do not get the branch's nesting.
const HEADER_FIELDS: &[&str] = &[
    "condition",
    "value",
    "subject",
    "left",
    "right",
    "initializer",
    "increment",
    "pattern",
    "parameter",
];

/// Returns the cognitive complexity of a function, nested functions included.
pub(crate) fn score(function: Node<'_>, syntax: &Syntax, text: &str) -> usize {
    Scorer { syntax, text }.children(function, 0)
}

struct Scorer<'a> {
    syntax: &'a Syntax,
    text: &'a str,
}

impl Scorer<'_> {
    fn visit(&self, node: Node<'_>, nesting: usize) -> usize {
        let syntax = self.syntax;
        let kind = node.kind();
        if self.is_else_if(node) || syntax.flat_branches.contains(&kind) {
            return 1 + self.branch_children(node, nesting);
        }
        if syntax.branches.contains(&kind) {
            return 1 + nesting + self.branch_children(node, nesting);
        }
        if syntax.elses.contains(&kind) {
            if self.wraps_if(node) {
                return self.children(node, nesting);
            }
            return 1 + self.children(node, nesting + 1);
        }
        if syntax.functions.contains(&kind) || syntax.closures.contains(&kind) {
            return self.children(node, nesting + 1);
        }
        if syntax.flat.contains(&kind) {
            return 1 + self.children(node, nesting);
        }
        if syntax.jumps.contains(&kind) {
            return usize::from(has_label(node));
        }
        let logical = if self.is_logical_root(node) {
            self.operator_runs(node)
        } else {
            0
        };
        logical + self.children(node, nesting)
    }

    /// Visits all children at `nesting`. `else` blocks of guards add 1 and nest.
    fn children(&self, node: Node<'_>, nesting: usize) -> usize {
        let mut total = 0;
        let mut cursor = node.walk();
        if !cursor.goto_first_child() {
            return 0;
        }
        loop {
            let child = cursor.node();
            let field = cursor.field_name();
            let guard = field.is_some_and(|field| {
                self.syntax
                    .guard_elses
                    .iter()
                    .any(|pair| *pair == (node.kind(), field))
            });
            total += if guard {
                1 + self.visit(child, nesting + 1)
            } else {
                self.visit(child, nesting)
            };
            if !cursor.goto_next_sibling() {
                return total;
            }
        }
    }

    /// Visits header children and `else` clauses at `nesting`, others one level deeper.
    fn branch_children(&self, node: Node<'_>, nesting: usize) -> usize {
        let mut total = 0;
        let mut cursor = node.walk();
        if !cursor.goto_first_child() {
            return 0;
        }
        loop {
            let child = cursor.node();
            let header = cursor
                .field_name()
                .is_some_and(|field| HEADER_FIELDS.contains(&field));
            let field = cursor.field_name();
            let kind = child.kind();
            let alternative = self.syntax.elses.contains(&kind)
                || self.syntax.flat_branches.contains(&kind)
                || self.is_guard_else(node, field);
            let level = if header || alternative {
                nesting
            } else {
                nesting + 1
            };
            total += if self.is_guard_else(node, field) && !self.is_else_if(child) {
                1 + self.visit(child, nesting + 1)
            } else {
                self.visit(child, level)
            };
            if !cursor.goto_next_sibling() {
                return total;
            }
        }
    }

    /// Returns whether `field` of `node` holds a block of an `else` that is not an
    /// `else` clause.
    fn is_guard_else(&self, node: Node<'_>, field: Option<&str>) -> bool {
        field.is_some_and(|field| {
            self.syntax
                .guard_elses
                .iter()
                .any(|pair| *pair == (node.kind(), field))
        })
    }

    fn is_else_if(&self, node: Node<'_>) -> bool {
        self.syntax.ifs.contains(&node.kind())
            && node.parent().is_some_and(|parent| {
                self.syntax.elses.contains(&parent.kind())
                    || self.syntax.guard_elses.iter().any(|(kind, field)| {
                        *kind == parent.kind()
                            && parent
                                .child_by_field_name(field)
                                .is_some_and(|child| child.id() == node.id())
                    })
            })
    }

    fn wraps_if(&self, node: Node<'_>) -> bool {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .find(|child| !self.syntax.comments.contains(&child.kind()))
            .is_some_and(|child| self.syntax.ifs.contains(&child.kind()))
    }

    fn operator<'n>(&self, node: Node<'n>) -> Option<&'n str>
    where
        Self: 'n,
    {
        if !self.syntax.logical.contains(&node.kind()) {
            return None;
        }
        let operator = node.child_by_field_name("operator")?;
        let text = operator.utf8_text(self.text.as_bytes()).ok()?;
        self.syntax
            .logical_operators
            .contains(&text)
            .then_some(text)
    }

    fn is_logical_root(&self, node: Node<'_>) -> bool {
        if self.operator(node).is_none() {
            return false;
        }
        let mut parent = node.parent();
        while let Some(current) = parent {
            if !self.syntax.transparent.contains(&current.kind()) {
                return self.operator(current).is_none();
            }
            parent = current.parent();
        }
        true
    }

    /// Counts runs of the same logical operator: `a && b || c` has 2 runs.
    fn operator_runs(&self, node: Node<'_>) -> usize {
        let mut operators = Vec::new();
        self.collect_operators(node, &mut operators);
        let changes = operators
            .windows(2)
            .filter(|pair| pair.first() != pair.last())
            .count();
        usize::from(!operators.is_empty()) + changes
    }

    fn collect_operators<'n>(&self, node: Node<'n>, operators: &mut Vec<&'n str>)
    where
        Self: 'n,
    {
        if let Some(operator) = self.operator(node) {
            if let Some(left) = node.child_by_field_name("left") {
                self.collect_operators(left, operators);
            }
            operators.push(operator);
            if let Some(right) = node.child_by_field_name("right") {
                self.collect_operators(right, operators);
            }
        } else if self.syntax.transparent.contains(&node.kind()) {
            let mut cursor = node.walk();
            let children: Vec<Node<'n>> = node.named_children(&mut cursor).collect();
            for child in children {
                self.collect_operators(child, operators);
            }
        }
    }
}

fn has_label(node: Node<'_>) -> bool {
    if node.child_by_field_name("label").is_some() {
        return true;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|child| matches!(child.kind(), "label" | "label_name"))
}
