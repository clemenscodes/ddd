# ddd

The building blocks of domain driven design as traits, and a generic repository in memory. This
repository is their one source: a project links the crates and contains no copy of them.

| Crate | Path |
|---|---|
| `domain_driven_design_application` | `crates/domain_driven_design/application` |
| `domain_driven_design_infrastructure_repository_memory` | `crates/domain_driven_design/infrastructure/repository/memory` |

## Usage

```toml
[workspace.dependencies]
domain_driven_design_application = { git = "https://github.com/clemenscodes/ddd" }
domain_driven_design_infrastructure_repository_memory = { git = "https://github.com/clemenscodes/ddd" }
```

`Cargo.lock` pins the commit, and `cargo update --package domain_driven_design_application` moves it.

Each crate defines its terms in `vocabulary.toml`. The gates of the Rust harness read that file from
the linked crate, so a project speaks these terms without defining them again. The book
`docs/UBIQUITOUS_LANGUAGE.md` of each crate is printed from it with `gates book`.

A project that still inlines the crates while a dependency links them replaces the linked ones, so
that every crate of the graph names the same traits:

```toml
[patch."https://github.com/clemenscodes/ddd"]
domain_driven_design_application = { path = "crates/domain_driven_design/application" }
```
