#!/usr/bin/env bash
# The self-signed code-signing identity "Halid Signing" that macOS builds are signed with
# (NFR-DIST-01, #182). No Apple account and no notarization: it's free, and the same for every
# release.
#
#   npm run signing:identity                         # create it, or check the one there
#   npm run signing:identity -- --print              # its certificate's SHA-1 (exit 1 without one)
#   npm run signing:identity -- --requirement        # the designated requirement it gives the app
#   npm run signing:identity -- --import <p12> <password file>
#                                                    # a keychain from the exported identity (CI)
#
# Why not ad hoc: macOS remembers what an app was allowed (its Documents folder, a removable drive)
# by the app's designated requirement, and an ad-hoc signature's changes with every build, so each
# update would ask again. A self-signed certificate gives one that stays:
#   identifier "io.github.halid-app.halid" and certificate root = H"<sha1>"
# install.sh pins it, so it installs only apps signed with this certificate.
#
# In ~/.halid-signing (0700; HALID_SIGNING_DIR overrides it):
#   halid-signing.key, .crt            the RSA key and its certificate (CN "Halid Signing", code signing, 10 years)
#   halid-signing.p12, p12.password    the same pair as PKCS#12: the CI secrets
#   halid-signing.keychain-db          a keychain of its own, holding only this identity
#   keychain.password                  its random password (ui/scripts/build-app.mjs unlocks it)
#
# It never prompts: the login keychain and its trust settings are never touched, and the keychain
# search list is put back as it was. The certificate isn't trusted by the system: codesign signs
# with it anyway, by its hash, while its keychain is on the search list.
#
# An existing key and certificate are never replaced: a new certificate is a new requirement, so
# every Mac would ask again for what it allowed, and install.sh would refuse the new builds. Back
# the folder up.
set -euo pipefail

NAME="Halid Signing"
dir="${HALID_SIGNING_DIR:-$HOME/.halid-signing}"
key="$dir/halid-signing.key"
crt="$dir/halid-signing.crt"
p12="$dir/halid-signing.p12"
p12pw="$dir/p12.password"
kc="$dir/halid-signing.keychain-db"
kcpw="$dir/keychain.password"
BUNDLE_ID="io.github.halid-app.halid"

# LibreSSL (/usr/bin/openssl) writes PKCS#12 that `security import` reads; OpenSSL 3 needs -legacy.
openssl=/usr/bin/openssl
legacy=()
if [[ ! -x $openssl ]]; then
  openssl="$(command -v openssl)"
  legacy=(-legacy)
fi

sha1() {
  "$openssl" x509 -in "$crt" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' | tr '[:upper:]' '[:lower:]'
}

case "${1:-}" in
  --print)
    [[ -f $crt ]] || exit 1
    sha1
    exit 0
    ;;
  --requirement)
    [[ -f $crt ]] || exit 1
    echo "identifier \"$BUNDLE_ID\" and certificate root = H\"$(sha1)\""
    exit 0
    ;;
esac

if [[ $(uname -s) != Darwin ]]; then
  echo "Code signing needs macOS." >&2
  exit 1
fi

umask 077
mkdir -p "$dir"
chmod 700 "$dir"

random_password() { "$openssl" rand -hex 24; }

if [[ ${1:-} == "--import" ]]; then
  # CI: the identity exported by the owner's Mac, with its password. No new key is ever made here,
  # and no copy of the two is kept: the keychain is made from them where they are.
  [[ -f ${2:-} && -f ${3:-} ]] || { echo "usage: $0 --import <p12> <password file>" >&2; exit 2; }
  p12="$2"
  p12pw="$3"
  "$openssl" pkcs12 ${legacy[@]+"${legacy[@]}"} -in "$p12" -nokeys -clcerts -passin "file:$p12pw" 2>/dev/null |
    "$openssl" x509 -out "$crt" 2>/dev/null || { rm -f "$crt"; echo "Can't read the certificate in $2 with that password." >&2; exit 1; }
  rm -f "$kc"
elif [[ -n ${1:-} ]]; then
  echo "Unknown option: $1" >&2
  exit 2
else
  # 1. The key and certificate, only when there are none: they make the designated requirement.
  if [[ ! -f $key || ! -f $crt ]]; then
    if [[ -f $key || -f $crt ]]; then
      echo "Only half of the identity is in $dir. Remove $key and $crt to start over." >&2
      exit 1
    fi
    conf="$(mktemp "${TMPDIR:-/tmp}/halid-cert.XXXXXX")"
    cat >"$conf" <<EOF
[req]
distinguished_name = dn
prompt = no
x509_extensions = ext
[dn]
CN = $NAME
O = halid-app
[ext]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF
    "$openssl" req -new -x509 -newkey rsa:2048 -sha256 -nodes -days 3650 \
      -config "$conf" -keyout "$key" -out "$crt" 2>/dev/null || {
      rm -f "$conf" "$key" "$crt"
      echo "openssl couldn't make the certificate." >&2
      exit 1
    }
    rm -f "$conf" "$p12" "$kc"
    echo "Made the certificate \"$NAME\"."
  fi
  chmod 600 "$key" "$crt"
  # 2. The PKCS#12, with a password of its own: what CI imports.
  if [[ ! -f $p12 || ! -s $p12pw ]]; then
    [[ -s $p12pw ]] || random_password >"$p12pw"
    "$openssl" pkcs12 -export ${legacy[@]+"${legacy[@]}"} -inkey "$key" -in "$crt" -name "$NAME" \
      -out "$p12" -passout "file:$p12pw"
    rm -f "$kc"
  fi
fi
chmod 600 "$p12" "$p12pw" "$crt"

hash="$(sha1)"

has_identity() {
  [[ -f $kc && -s $kcpw ]] || return 1
  security unlock-keychain -p "$(cat "$kcpw")" "$kc" 2>/dev/null || return 1
  security find-identity -p codesigning "$kc" 2>/dev/null | grep -qi "$hash"
}

# 3. Its own keychain, never left on the search list.
if ! has_identity; then
  security delete-keychain "$kc" 2>/dev/null || rm -f "$kc"
  random_password >"$kcpw"
  chmod 600 "$kcpw"
  pw="$(cat "$kcpw")"
  # create-keychain adds the keychain to the search list: put the list back right after.
  list=()
  while IFS= read -r line; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line#\"}"
    line="${line%\"}"
    [[ -n $line ]] && list+=("$line")
  done < <(security list-keychains -d user)
  security create-keychain -p "$pw" "$kc"
  if ((${#list[@]})); then
    security list-keychains -d user -s "${list[@]}"
  fi
  security set-keychain-settings "$kc" # no lock after a timeout
  security unlock-keychain -p "$pw" "$kc"
  security import "$p12" -k "$kc" -f pkcs12 -P "$(cat "$p12pw")" -T /usr/bin/codesign -T /usr/bin/security >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$pw" "$kc" >/dev/null
fi
chmod 600 "$kc"
has_identity || { echo "The keychain $kc doesn't hold \"$NAME\". Remove $dir to start over." >&2; exit 1; }

echo "Signing identity \"$NAME\" ready in $dir"
echo "  certificate  $hash"
echo "  requirement  identifier \"$BUNDLE_ID\" and certificate root = H\"$hash\""
