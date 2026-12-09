#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
chmod +x "$REPO_ROOT/.githooks/pre-push"
git -C "$REPO_ROOT" config core.hooksPath .githooks

echo "✅ Git pre-push hook aktif (.githooks/pre-push)."
echo "   Push langsung ke branch 'main' sekarang otomatis diblokir dari terminal lokal."
