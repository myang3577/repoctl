mod batch;
mod builtin;
mod execute;
mod jobs;
mod mise;
mod pool;

type TestResult = Result<(), Box<dyn std::error::Error>>;
