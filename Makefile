.PHONY: help leptos-setup leptos-serve leptos-build run docker-up docker-down docker-rebuild docker-logs

help:
	@echo "Targets:"
	@echo "  leptos-setup   Install cargo-leptos"
	@echo "  leptos-serve   Run cargo leptos serve"
	@echo "  leptos-build   Build Leptos assets"
	@echo "  run            Build Leptos assets then run server"
	@echo "  docker-up      Build and start the Docker Compose stack"
	@echo "  docker-down    Stop the stack (keeps data volumes)"
	@echo "  docker-rebuild Rebuild the image and restart"
	@echo "  docker-logs    Follow application logs"

leptos-setup:
	cargo install cargo-leptos

leptos-serve:
	cargo leptos serve

leptos-build:
	cargo leptos build

run:
	cargo leptos build
	cargo run

docker-up:
	docker compose up --build -d

docker-down:
	docker compose down

docker-rebuild:
	docker compose up --build -d --force-recreate

docker-logs:
	docker compose logs -f app
