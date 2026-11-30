//! Shared runtime packages and glob sets used across multiple tool table files.

use crate::tools::Package;

/// The latest Node release on the day of the work. mise runs the `npm:` tools with it.
pub(super) const NODE: Package = Package {
    name: "node",
    version: "26.13.1",
};

/// The latest uv on the day of the work. The `pipx:` backend of mise needs uv to install a
/// tool.
pub(super) const UV: Package = Package {
    name: "uv",
    version: "0.13.7",
};
