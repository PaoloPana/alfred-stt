# Vendored dependencies

`tinyasr`: sources of <https://github.com/dkaraush/tinyasr> at revision
`c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (Apache-2.0), unmodified except for the `include` and `readme` keys
removed from its `Cargo.toml`.

It is not taken from:
- crates.io: version 0.1.0 is older, with another API and under GPL-3.0
- git: the repository contains the models of all the languages (more than 1 GB), downloaded at every clean build

When a newer version is published on crates.io, replace the `path` in `Cargo.toml` with it and remove this folder.
