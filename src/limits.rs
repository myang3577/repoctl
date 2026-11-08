/// Every limit that a check enforces. A future configuration would fill this value.
pub(crate) struct Limits {
    pub(crate) file_lines: usize,
    pub(crate) directory_entries: usize,
    pub(crate) comment_lines: usize,
    pub(crate) doc_comment_lines: usize,
    pub(crate) comment_width: usize,
    pub(crate) function_lines: usize,
    pub(crate) cognitive_complexity: usize,
}

pub(crate) const LIMITS: Limits = Limits {
    file_lines: 500,
    directory_entries: 15,
    comment_lines: 3,
    doc_comment_lines: 10,
    comment_width: 100,
    function_lines: 100,
    cognitive_complexity: 15,
};
