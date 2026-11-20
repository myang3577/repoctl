use tree_sitter::{Node, Parser, Tree};

use crate::checks::complexity;
use crate::error::Error;
use crate::lang::{Language, Syntax};

/// A comment or docstring, by 0-based row span.
pub(crate) struct Comment {
    pub(crate) start_row: usize,
    pub(crate) end_row: usize,
    pub(crate) doc: bool,
}

/// The size and complexity of one outermost function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionMeasure {
    /// The function name, or `<anonymous>`.
    pub name: String,
    /// The 1-based line where the function starts.
    pub line: usize,
    /// Lines in the function that contain code, not only blanks or comments.
    pub code_lines: usize,
    /// The cognitive complexity, which includes nested functions and closures.
    pub complexity: usize,
}

/// A parsed file with the line data that the checks share.
pub(crate) struct Source<'a> {
    pub(crate) text: &'a str,
    pub(crate) syntax: &'static Syntax,
    pub(crate) tree: Tree,
    pub(crate) lines: Vec<&'a str>,
    pub(crate) comments: Vec<Comment>,
    code_rows: Vec<bool>,
}

impl<'a> Source<'a> {
    pub(crate) fn parse(text: &'a str, language: Language) -> Result<Self, Error> {
        let mut parser = Parser::new();
        parser
            .set_language(&language.grammar())
            .map_err(Error::Grammar)?;
        let tree = parse_tolerant(&mut parser, text)?;
        let syntax = language.syntax();
        let mut comment_nodes = Vec::new();
        collect_comments(tree.root_node(), syntax, &mut comment_nodes);
        let mut docstring_nodes = Vec::new();
        (syntax.docstrings)(tree.root_node(), &mut docstring_nodes);
        let mut mask = vec![false; text.len()];
        let mut comments = Vec::new();
        for (node, doc) in comment_nodes
            .iter()
            .map(|node| (*node, is_doc(*node, text, syntax)))
            .chain(docstring_nodes.iter().map(|node| (*node, true)))
        {
            if let Some(range) = mask.get_mut(node.byte_range()) {
                range.fill(true);
            }
            if is_directive(node, text, syntax) {
                continue;
            }
            let (start_row, end_row) = rows(node);
            comments.push(Comment {
                start_row,
                end_row,
                doc,
            });
        }
        comments.sort_by_key(|comment| (comment.start_row, comment.end_row));
        let code_rows = code_rows(text, &mask);
        Ok(Self {
            text,
            syntax,
            lines: text.lines().collect(),
            comments,
            code_rows,
            tree,
        })
    }

    /// Returns the 0-based rows that have code, in order.
    pub(crate) fn code_row_numbers(&self) -> impl Iterator<Item = usize> + '_ {
        self.code_rows
            .iter()
            .enumerate()
            .filter_map(|(row, code)| code.then_some(row))
    }

    /// Returns functions that are not inside another function.
    pub(crate) fn outermost_functions(&self) -> Vec<Node<'_>> {
        let mut found = Vec::new();
        collect_functions(self.tree.root_node(), self, &mut found);
        found
    }

    pub(crate) fn measure_functions(&self) -> Vec<FunctionMeasure> {
        self.outermost_functions()
            .into_iter()
            .map(|node| self.measure(node))
            .collect()
    }

    fn measure(&self, node: Node<'_>) -> FunctionMeasure {
        let (start_row, end_row) = rows(node);
        let code_lines = self
            .code_rows
            .get(start_row..=end_row)
            .map_or(0, |range| range.iter().filter(|code| **code).count());
        FunctionMeasure {
            name: self.function_name(node),
            line: start_row + 1,
            code_lines,
            complexity: complexity::score(node, self.syntax, self.text),
        }
    }

    fn function_name(&self, node: Node<'_>) -> String {
        let named = node.child_by_field_name("name").or_else(|| {
            let parent = node.parent()?;
            (parent.kind() == "variable_declarator")
                .then(|| parent.child_by_field_name("name"))
                .flatten()
        });
        named
            .and_then(|name| name.utf8_text(self.text.as_bytes()).ok())
            .unwrap_or("<anonymous>")
            .to_owned()
    }
}

/// Returns the 0-based first and last rows of a node.
pub(crate) fn rows(node: Node<'_>) -> (usize, usize) {
    let start = node.start_position();
    let end = node.end_position();
    // Line comments can end at column 0 of the next row because they include
    // the newline. That row does not belong to the node.
    let end_row = if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    };
    (start.row, end_row)
}

fn collect_comments<'t>(node: Node<'t>, syntax: &Syntax, found: &mut Vec<Node<'t>>) {
    if syntax.comments.contains(&node.kind()) {
        found.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_comments(child, syntax, found);
    }
}

fn collect_functions<'t>(node: Node<'t>, source: &Source<'_>, found: &mut Vec<Node<'t>>) {
    if source.syntax.functions.contains(&node.kind()) && !is_suite(node, source) {
        found.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_functions(child, source, found);
    }
}

/// Returns whether `function` is the callback of a test suite call. A suite only
/// groups tests, so the functions inside it are measured, not the suite.
fn is_suite(function: Node<'_>, source: &Source<'_>) -> bool {
    let callee = function
        .parent()
        .filter(|arguments| arguments.kind() == "arguments")
        .and_then(|arguments| arguments.parent())
        .and_then(|call| call.child_by_field_name("function"))
        .and_then(|callee| callee.utf8_text(source.text.as_bytes()).ok());
    callee.is_some_and(|callee| {
        callee
            .split(|character: char| !character.is_alphanumeric() && character != '_')
            .any(|word| source.syntax.suites.contains(&word))
    })
}

fn is_doc(node: Node<'_>, text: &str, syntax: &Syntax) -> bool {
    node.utf8_text(text.as_bytes())
        .is_ok_and(|comment| syntax.is_doc_comment(comment))
        && documents(node, syntax)
}

fn is_directive(node: Node<'_>, text: &str, syntax: &Syntax) -> bool {
    node.utf8_text(text.as_bytes()).is_ok_and(|comment| {
        syntax
            .directive_prefixes
            .iter()
            .any(|prefix| comment.starts_with(prefix))
    })
}

/// Returns whether a comment is at a position where it documents code: first in the
/// file, or directly before a declaration.
fn documents(comment: Node<'_>, syntax: &Syntax) -> bool {
    if syntax.doc_targets.is_empty() {
        return true;
    }
    if syntax.doc_adjacent {
        return documents_adjacent(comment, syntax);
    }
    let first_in_file = comment.prev_sibling().is_none()
        && comment
            .parent()
            .is_some_and(|parent| parent.parent().is_none());
    first_in_file
        || comment
            .next_named_sibling()
            .is_some_and(|next| syntax.doc_targets.contains(&next.kind()))
}

/// Returns whether the comments on adjacent rows that start with `comment` end on the
/// row directly before a top-level declaration.
fn documents_adjacent(comment: Node<'_>, syntax: &Syntax) -> bool {
    if comment
        .parent()
        .is_none_or(|parent| parent.parent().is_some())
    {
        return false;
    }
    if comment
        .prev_sibling()
        .is_some_and(|previous| rows(previous).1 == rows(comment).0)
    {
        return false;
    }
    let mut last = comment;
    while let Some(next) = last.next_named_sibling() {
        let end = rows(last).1;
        if syntax.comments.contains(&next.kind()) && rows(next).0 <= end + 1 {
            last = next;
            continue;
        }
        return syntax.doc_targets.contains(&next.kind()) && next.start_position().row == end + 1;
    }
    false
}

/// Marks each row that has a character outside comments and docstrings.
fn code_rows(text: &str, mask: &[bool]) -> Vec<bool> {
    let mut offset = 0;
    let mut result = Vec::new();
    for line in text.split_inclusive('\n') {
        let has_code = line.char_indices().any(|(index, character)| {
            !character.is_whitespace() && !mask.get(offset + index).copied().unwrap_or(false)
        });
        result.push(has_code);
        offset += line.len();
    }
    result
}

/// The JSX grammar accepts `&` in an attribute string only as a character reference,
/// but TypeScript and JavaScript read a bare `&`, such as in a URL query, as text.
/// Parse again with each such `&` masked; the mask keeps every byte offset.
fn parse_tolerant(parser: &mut Parser, text: &str) -> Result<Tree, Error> {
    let mut bytes = text.as_bytes().to_vec();
    loop {
        let tree = parser.parse(&bytes, None).ok_or(Error::Parse)?;
        let mut bare = Vec::new();
        collect_bare_ampersands(tree.root_node(), &bytes, &mut bare);
        if bare.is_empty() {
            return Ok(tree);
        }
        for offset in bare {
            if let Some(byte) = bytes.get_mut(offset) {
                *byte = b'_';
            }
        }
    }
}

fn collect_bare_ampersands(node: Node<'_>, bytes: &[u8], out: &mut Vec<usize>) {
    if !node.has_error() {
        return;
    }
    let in_attribute = node.parent().is_some_and(|parent| {
        parent.kind() == "string"
            && parent
                .parent()
                .is_some_and(|grand| grand.kind() == "jsx_attribute")
    });
    let start = node.start_byte();
    if node.is_error() && in_attribute && bytes.get(start) == Some(&b'&') {
        out.push(start);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_bare_ampersands(child, bytes, out);
    }
}
