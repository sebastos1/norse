ext:
	@echo "🔨 Building extension"
	@echo "Generating textmate highlighting"
	cargo run --bin highlight
	@echo "Building language server"
	cargo build --release --bin lsp
	@echo "Building runner"
	cargo build --release --bin norse
	mkdir -p extension/dist
	cp target/release/lsp extension/dist/lsp
	cp target/release/norse extension/dist/norse
	cd extension && npm run compile && npm run package
	-code --uninstall-extension sebastos1.no-lang
	@echo "Installing extension"
	code --install-extension extension/dist/no-lang-*.vsix --force
	@echo "✅ Done!"