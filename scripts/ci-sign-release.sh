#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
#
# Signs the update packages of a release and writes the update manifest (latest.json). Run by
# the "Sign update packages" job of .github/workflows/release.yml, in the protected `release`
# environment, on the packages the build jobs made. It is the CI counterpart of the signing
# half of scripts/release.sh, which stays for releases made by hand on a Mac.
#
#   scripts/ci-sign-release.sh DIR VERSION
#
# DIR holds the packages (Vellum_<version>_arm64.app.tar.gz, ..._x64-setup.exe,
# ..._x86_64.AppImage); any subset may be there (GitHub often has no macOS runner), at least
# one must be. For each it writes <file>.sig, then DIR/latest.json for the platforms present.
#
# Environment:
#   CARGO_PACKAGER_SIGN_PRIVATE_KEY           path of the minisign private key file
#   CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD  its password (may be empty only for a test key)
#   GITHUB_REPOSITORY or VELLUM_RELEASE_REPO  owner/name the packages are released on
#   VELLUM_UPDATE_PUBKEY                      test override of the trusted key list (as release.sh)
#   VELLUM_RELEASE_CHANGELOG                  default CHANGELOG.md
#   VELLUM_KEEP_SIGNATURES=1                  keep a package's existing .sig when it is from a
#                                             trusted key (adding one package to a release)
#
# A signature is only accepted when its minisign key ID is on the trusted list
# (crates/vellum-update/update-key.pub), the list the app embeds, so a wrong key stops the
# release before anything is published. Neither the key nor the password is ever printed.
set -euo pipefail

die() { printf 'ci-sign-release: %s\n' "$*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }

[ $# -eq 2 ] || die "usage: ci-sign-release.sh DIR VERSION"
dir="$1"
version="$2"
root="$(cd "$(dirname "$0")/.." && pwd)"
[ -d "$dir" ] || die "$dir is not a directory"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "bad version: $version"
[ -n "${CARGO_PACKAGER_SIGN_PRIVATE_KEY:-}" ] || die "CARGO_PACKAGER_SIGN_PRIVATE_KEY (the key file) is not set"
[ -f "$CARGO_PACKAGER_SIGN_PRIVATE_KEY" ] || die "the key file $CARGO_PACKAGER_SIGN_PRIVATE_KEY does not exist"
[ -n "${CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD+x}" ] || die "CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD is not set"
repo="${VELLUM_RELEASE_REPO:-${GITHUB_REPOSITORY:-}}"
[ -n "$repo" ] || die "set GITHUB_REPOSITORY or VELLUM_RELEASE_REPO"
changelog="${VELLUM_RELEASE_CHANGELOG:-$root/CHANGELOG.md}"
command -v cargo-packager >/dev/null || die "cargo-packager is not installed (cargo install --locked cargo-packager@0.11.8)"
export CARGO_PACKAGER_SIGN_PRIVATE_KEY CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD

# Checks that a signature's key ID is on the trusted list; prints which key signed.
check_signer() {  # $1 signature file
  python3 -I - "$1" "$root" <<'PY'
import base64, hashlib, os, sys
from pathlib import Path

sig_path, root = sys.argv[1], sys.argv[2]
override = os.environ.get("VELLUM_UPDATE_PUBKEY", "")
text = override if override.strip() else Path(root, "crates/vellum-update/update-key.pub").read_text()
keys = []
for line in text.splitlines():
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    keys.extend(k.strip() for k in (line.split(",") if override.strip() else [line]) if k.strip())

def raw_box(encoded):
    lines = base64.b64decode(encoded.strip(), validate=True).decode().splitlines()
    return base64.b64decode(lines[1], validate=True)

try:
    signature = raw_box(Path(sig_path).read_text())
    if len(signature) != 74:
        raise ValueError("invalid minisign signature length")
except (ValueError, IndexError, OSError):
    sys.exit("the signature could not be read")
signer_id = signature[2:10]
for index, key in enumerate(keys, 1):
    try:
        public = raw_box(key)
    except (ValueError, IndexError):
        continue
    if len(public) == 42 and public[2:10] == signer_id:
        role = "main" if index == 1 else "backup"
        print(f"signed by the trusted {role} key (ID {int.from_bytes(signer_id, 'little'):016X})")
        break
else:
    sys.exit(f"the signing key (ID {int.from_bytes(signer_id, 'little'):016X}) is not on the "
             "trusted list in crates/vellum-update/update-key.pub")
PY
}

# Safe checks of the key file and the password, so a failure says which one is wrong. They print
# sizes and yes/no answers only, never a value.
preflight() {
  python3 -I - "$CARGO_PACKAGER_SIGN_PRIVATE_KEY" <<'PY'
import base64, os, sys
raw = open(sys.argv[1], "rb").read()
text = raw.decode("utf-8", "replace")
lines = [l for l in text.splitlines() if l.strip()]
problems = []
try:
    decoded = base64.b64decode("".join(lines), validate=True).decode("utf-8", "replace")
    header_ok = decoded.startswith(("untrusted comment: minisign encrypted secret key", "untrusted comment: rsign encrypted secret key"))
except Exception:
    decoded, header_ok = "", False
if len(lines) != 1:
    problems.append(f"the key file has {len(lines)} non-empty lines (a minisign key file is one base64 line)")
if not header_ok:
    problems.append("the key file is not a base64 minisign encrypted secret key (wrong or damaged secret)")
if text != text.strip():
    problems.append("the key file ends with a newline or has extra whitespace (the packager cannot decode it that way)")
password = os.environ.get("CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD", "")
if password == "":
    problems.append("the password is empty")
if password != password.strip():
    problems.append("the password has leading or trailing whitespace or a newline (re-enter the secret)")
print(f"key file: {len(raw)} bytes, {len(lines)} line(s), header {'ok' if header_ok else 'NOT ok'}; "
      f"password: {'empty' if password == '' else 'set'}, whitespace around it: {'yes' if password != password.strip() else 'no'}")
for p in problems:
    print(f"::warning::{p}")
PY
}

say "Signing the update packages in $dir"
preflight
entries=()
signed=0
sign_one() {  # platform file format
  local platform="$1" file="$dir/$2" format="$3"
  if [ ! -f "$file" ]; then
    echo "skipped: $2 is not there"
    return 0
  fi
  local who
  if [ "${VELLUM_KEEP_SIGNATURES:-}" = 1 ] && [ -s "$file.sig" ]; then
    # Package Mac workflow: the packages of the release are already signed; only the new one is.
    who="$(check_signer "$file.sig")" || die "$2: its existing signature is not from a trusted key"
    echo "$2: kept its signature, $who"
  else
    rm -f "$file.sig"
    local err
    err="$(cargo packager signer sign "$file" 2>&1)" \
      || die "signing $2 failed: $(printf '%s' "$err" | sed -E 's/\x1b\[[0-9;]*m//g' | tail -n 1)"
    [ -s "$file.sig" ] || die "signing $2 wrote no signature"
    who="$(check_signer "$file.sig")" || die "$2: the signature is not from a trusted key"
    echo "$2: $who"
  fi
  entries+=("$platform=$2:$format")
  signed=$((signed + 1))
}
sign_one macos-aarch64 "Vellum_${version}_arm64.app.tar.gz" app
sign_one windows-x86_64 "Vellum_${version}_x64-setup.exe" nsis
sign_one linux-x86_64 "Vellum_${version}_x86_64.AppImage" appimage
[ "$signed" -gt 0 ] || die "no update package for $version in $dir"

say "Writing the update manifest for: ${entries[*]%%=*}"
python3 -I "$root/scripts/update-manifest.py" --version "$version" --repo "$repo" --dir "$dir" \
  --out "$dir/latest.json" --changelog "$changelog" "${entries[@]}" \
  || die "could not write the update manifest"
echo "wrote $dir/latest.json"
