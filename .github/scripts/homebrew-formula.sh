#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 <radarr|radarr-mcp> <version> <checksum-dir>" >&2
  exit 1
fi

bin="$1"
version="${2#v}"
checksum_dir="$3"

case "$bin" in
  radarr)
    class_name="Radarr"
    desc="Radarr from the terminal"
    ;;
  radarr-mcp)
    class_name="RadarrMcp"
    desc="MCP server exposing the Radarr API"
    ;;
  *)
    echo "Unknown binary: $bin (expected radarr or radarr-mcp)" >&2
    exit 1
    ;;
esac

read_sha() {
  local target="$1"
  local file="${checksum_dir}/${bin}-${target}.sha256"
  if [[ ! -f "$file" ]]; then
    echo "Missing checksum file: $file" >&2
    exit 1
  fi
  local sha
  sha="$(awk '{print $1; exit}' "$file")"
  if [[ ! "$sha" =~ ^[0-9a-fA-F]{64}$ ]]; then
    echo "Invalid sha256 in $file: $sha" >&2
    exit 1
  fi
  printf '%s' "$sha"
}

sha_macos_arm="$(read_sha aarch64-apple-darwin)"
sha_macos_intel="$(read_sha x86_64-apple-darwin)"
sha_linux_arm="$(read_sha aarch64-unknown-linux-gnu)"
sha_linux_intel="$(read_sha x86_64-unknown-linux-gnu)"

base_url="https://github.com/seferino-fernandez/radarr-rs/releases/download/v${version}"

cat <<EOF
class ${class_name} < Formula
  desc "${desc}"
  homepage "https://github.com/seferino-fernandez/radarr-rs"
  version "${version}"
  license "MIT"

  on_macos do
    on_arm do
      url "${base_url}/${bin}-aarch64-apple-darwin.tar.gz"
      sha256 "${sha_macos_arm}"
    end

    on_intel do
      url "${base_url}/${bin}-x86_64-apple-darwin.tar.gz"
      sha256 "${sha_macos_intel}"
    end
  end

  on_linux do
    on_arm do
      url "${base_url}/${bin}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${sha_linux_arm}"
    end

    on_intel do
      url "${base_url}/${bin}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "${sha_linux_intel}"
    end
  end

  def install
    bin.install "${bin}"
    generate_completions_from_executable(bin/"${bin}", "completions")
    system bin/"${bin}", "man", buildpath/"man"
    man1.install buildpath.glob("man/*.1")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/${bin} --version")
  end
end
EOF
