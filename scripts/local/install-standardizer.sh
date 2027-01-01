#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR

# shellcheck source=../common/install-standardizer.sh
source "$(dirname "${BASH_SOURCE[0]}")/../common/install-standardizer.sh"

install_standardizer() {
  local system architecture directory

  directory="${CARGO_HOME:-$HOME/.cargo}/bin"

  case ":$PATH:" in
    *":$directory:"*) ;;
    *) export PATH="$directory:$PATH" ;;
  esac

  case "$(uname -s)" in
    Linux) system="Linux" ;;
    Darwin) system="macOS" ;;
    MINGW*|MSYS*|CYGWIN*) system="Windows" ;;
    *)
      printf 'Unsupported operating system.\n' >&2
      return 1
      ;;
  esac

  case "$(uname -m)" in
    x86_64|amd64|AMD64) architecture="X64" ;;
    aarch64|arm64|ARM64) architecture="ARM64" ;;
    *)
      printf 'Unsupported architecture.\n' >&2
      return 1
      ;;
  esac

  if ! standardizer_install_latest "$system" "$architecture" "$directory"; then
    if ! standardizer --version >/dev/null 2>&1; then
      printf 'Erreur : impossible d’installer Standardizer.\n' >&2
      return 1
    fi

    printf 'Attention : mise à jour impossible, utilisation de la version installée.\n' >&2
  fi

  standardizer --version >/dev/null
}
