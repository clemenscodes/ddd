# ddd

The building blocks of domain driven design as traits, and a generic repository in memory. This
repository is their one source: a project links the crates and contains no copy of them.

| Crate | Path |
|---|---|
| `stack_domain_driven_design_core` | `crates/stack/domain_driven_design/core` |
| `stack_domain_driven_design_adapter_repository_memory` | `crates/stack/domain_driven_design/adapter/repository/memory` |

## Usage

```toml
[workspace.dependencies]
stack_domain_driven_design_core = { git = "https://github.com/clemenscodes/ddd" }
stack_domain_driven_design_adapter_repository_memory = { git = "https://github.com/clemenscodes/ddd" }
```

`Cargo.lock` pins the commit, and `cargo update --package stack_domain_driven_design_core` moves it.

Each crate defines its terms in `vocabulary.toml`. The gates of the Rust harness read that file from
the linked crate, so a project speaks these terms without defining them again. The book
`docs/UBIQUITOUS_LANGUAGE.md` of each crate is printed from it with `gates book`.

A project that still inlines the crates while a dependency links them replaces the linked ones, so
that every crate of the graph names the same traits:

```toml
[patch."https://github.com/clemenscodes/ddd"]
stack_domain_driven_design_core = { path = "crates/stack/domain_driven_design/core" }
```
