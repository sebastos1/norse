ext:
	@echo "Building VSC extension"
	@echo "Generating textmate highlighting"
	cargo run --bin highlight --features highlight
	@echo "Building language server"
	cargo build --release --bin lsp --features lsp
	@echo "Building runner"
	cargo build --release --bin norse
	mkdir -p extension/dist
	cp target/release/lsp extension/dist/lsp
	cp target/release/norse extension/dist/norse
	cd extension && npm install
	cd extension && npm run compile && npm run package
	-code --uninstall-extension sebastos1.no-lang
	@echo "Installing extension"
	code --install-extension extension/dist/no-lang-*.vsix --force
	@echo "Done (you may have to restart vsc)"