# Glacier Kernel — Makefile task front-end (Fusion 1.0.0).
#
# All real logic lives in scripts/glacier.ps1; this Makefile only delegates so
# there is a single source of truth. Targets exist only when they work today.
# iso / qemu / qemu-debug remain absent: GRUB/QEMU/xorriso tooling is missing.

PS := powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1

.PHONY: help doctor check fmt fmt-check clippy test probes build verify clean

help:
	@$(PS) help

doctor:
	@$(PS) doctor

check:
	@$(PS) check

fmt:
	@$(PS) fmt

fmt-check:
	@$(PS) fmt-check

clippy:
	@$(PS) clippy

test:
	@$(PS) test

probes:
	@$(PS) probes

build:
	@$(PS) build

verify:
	@$(PS) verify

clean:
	@$(PS) clean
