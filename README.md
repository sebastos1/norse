# norse

Tree-walking interpreted programming language with support for norwegian words.

```sh
git clone https://github.com/sebastos1/no
cd norse
cargo build --release

# run a file
./target/release/norse example.no

# debug mode
./target/release/norse --debug example.no
```

### VSC extension

There's a VSC extension with syntax highlighting and an LSP. To install it, just do:

```bash
make ext
```