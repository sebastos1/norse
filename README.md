# norse

Tree-walking interpreted programming language with Norwegian keywords and natural language comparisons.

```sh
git clone https://github.com/sebastos1/no
cd norse
cargo build --release

# run a file
./target/release/norse program.no

# debug mode
./target/release/norse --debug program.no
```

### VSC extension

There's a VSC extension with syntax highlighting and an LSP. To install it, just do:

```bash
make ext
```