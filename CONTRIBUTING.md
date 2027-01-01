# Contributing

Thank you for being here! First pull requests are very welcome.

## Add a pet

Follow [Make a pet](docs/MAKE_A_PET.md). One new file in `pets/` is all it takes.

## Change the code

| File | What it does |
| --- | --- |
| `src/pet.rs` | Reads `.pet` files |
| `src/brain.rs` | Decides what pets do and how they move |
| `src/render.rs` | Turns a picture into pixels |
| `src/main.rs` | Everything that talks to Windows |

Before opening a pull request, run:

```
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

If you added or changed a pet, `cargo run --example preview` redraws `docs/pets.png`. If you can't
run it, leave that to a maintainer.

For anything big, open an issue first so nobody's work is wasted. Ledge Pets should stay small:
think twice before adding a dependency, and it should never go online.

## Be kind

People of every age and skill level join in here. Be patient, and criticise work, not people.
