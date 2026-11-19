mod batch;
mod builtin;
mod execute;
mod jobs;
mod mise;
mod pin;
mod pool;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `execute` with no observer.
fn execute(
    jobs: Vec<crate::run::Job<'_>>,
    threads: usize,
) -> crate::error::Result<Vec<crate::run::RunResult>> {
    crate::run::execute(jobs, threads, |_| {})
}
