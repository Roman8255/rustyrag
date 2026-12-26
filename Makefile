.PHONY: help run demo serve test icon screenshots bundle-macos docker-up docker-down

help:
	@echo "make run            window app"
	@echo "make demo           window app with made-up documents and stand-in models"
	@echo "make serve          web page on http://127.0.0.1:4280"
	@echo "make test           all tests and clippy"
	@echo "make icon           draw assets/icon.png again"
	@echo "make screenshots    README pictures -> shots/readme"
	@echo "make bundle-macos   macOS app -> dist/RustyRag.app (SIGN_IDENTITY to sign it)"
	@echo "make docker-up      build and start in Docker (needs RUSTYRAG_PASSWORD)"
	@echo "make docker-down    stop it (documents are kept)"

run:          ; @scripts/run.sh
demo:         ; @scripts/run.sh --demo
serve:        ; @scripts/serve.sh
test:         ; @scripts/test.sh
icon:         ; @scripts/icon.sh
screenshots:  ; @scripts/screenshots.sh
bundle-macos: ; @scripts/bundle-macos.sh
docker-up:    ; docker compose up -d --build
docker-down:  ; docker compose down
