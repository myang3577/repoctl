//! Command-line tests: the binary on temporary Git repositories. The tests that run a tool
//! use the real tool through mise, so the first run needs mise and the network.

mod all_files;
mod basic;
mod common;
mod data_files;
mod gitleaks;
mod hook;
mod knip;
mod languages;
mod policy;
mod sources;
mod uncovered;
