# norse
Tree-walking interpreted programming language with support for norwegian words.

```sh
git clone https://gitlab.com/sjallabong/norse
cd norse
nix develop
cargo build --release

# run a file
cd examples
cargo run --release -- example.no

# debug mode
cd examples
cargo run -- --debug example.no
```

### VSC extension

There's a VSC extension with syntax highlighting and an LSP. To install it, just do:

```bash
make ext
```

### Examples
See `examples/`