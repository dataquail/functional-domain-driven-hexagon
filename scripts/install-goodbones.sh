#!/bin/sh
# Installs goodbones and goodbones-lsp from a GitHub release of dataquail/goodbones.
#
#   install.sh [--version <x.y.z>] [--to <dir>] [--from <dir>]
#
#   --version  the exact version; without it, the latest release
#   --to       the folder to install in, created if missing; without it, ~/.local/bin
#   --from     a folder holding a release's archives and SHA256SUMS, read instead of GitHub
#
# A repository that uses goodbones commits a copy of this file and runs it from `prepare`, or
# from whatever sets a checkout up:
#
#   sh scripts/install-goodbones.sh --version 0.2.0 --to node_modules/.bin
#
# When both bins of that exact version are already there, it does nothing and uses no network. So
# on a platform with no release, bins built there and put in that folder are left as they are.
#
# THE CONTRACT. A committed copy installs versions released long after it, so every release keeps
# to what the copies already out there expect:
#
#   - the tag is v<version>, and the version is x.y.z
#   - an archive is goodbones-<version>-<target>.tar.gz, one for each target of `target_of` below
#   - SHA256SUMS, beside them, has one line for each archive: the SHA-256 in lowercase hex, two
#     spaces, the file's name
#   - an archive holds one folder, goodbones-<version>-<target>/, with goodbones and
#     goodbones-lsp directly in it
#   - `goodbones --version` prints "goodbones <version>", and `goodbones-lsp --version` prints
#     "goodbones-lsp <version>", from any folder
#
# Exit codes: 0 installed, or already there; 1 it failed, and what was there before still is;
# 2 wrong usage; 3 no prebuilt binary for this platform, or a tool is missing.

set -eu

RELEASES=https://github.com/dataquail/goodbones/releases

say() { printf '%s\n' "$*"; }

fail() {
  code=$1
  shift
  printf 'install-goodbones: %s\n' "$@" >&2
  exit "$code"
}

usage() { say "usage: install.sh [--version <x.y.z>] [--to <dir>] [--from <dir>]"; }

misused() {
  printf 'install-goodbones: %s\n' "$1" >&2
  usage >&2
  exit 2
}

has() { command -v "$1" >/dev/null 2>&1; }

is_version() {
  case $1 in
    '' | *[!0-9.]* | .* | *. | *..* | *.*.*.*) return 1 ;;
    *.*.*) return 0 ;;
    *) return 1 ;;
  esac
}

first_bytes() { od -An -v -tx1 -N20 "$1" | tr -d ' \n'; }

# Sets `target`, and `header`: how an executable of that target begins, in hex, `?` for any digit.
# Where there is no release, `target` is empty and an executable begins as this machine's `sh` does:
# the same format, and in ELF's bytes 18 and 19 the same CPU.
target_of() {
  os=$(uname -s)
  cpu=$(uname -m)
  # A shell under Rosetta says x86_64 on an Apple silicon Mac.
  if [ "$os $cpu" = "Darwin x86_64" ] &&
    [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || :)" = 1 ]; then
    cpu=arm64
  fi
  case "$os $cpu" in
    "Darwin arm64")
      target=aarch64-apple-darwin
      header='cffaedfe0c000001*'
      ;;
    "Darwin x86_64")
      target=x86_64-apple-darwin
      header='cffaedfe07000001*'
      ;;
    "Linux aarch64" | "Linux arm64")
      target=aarch64-unknown-linux-musl
      header='7f454c46????????????????????????????b700*'
      ;;
    "Linux x86_64" | "Linux amd64")
      target=x86_64-unknown-linux-musl
      header='7f454c46????????????????????????????3e00*'
      ;;
    *)
      target=''
      ours=$(first_bytes "$(command -v sh)")
      header="${ours%"${ours#??????????????}"}??????????????????????${ours#"${ours%????}"}*"
      ;;
  esac
}

unsupported() {
  case $os in
    MINGW* | MSYS* | CYGWIN* | Windows*)
      fail 3 "there is no goodbones for Windows. Run it, and this script, inside WSL."
      ;;
  esac
  fail 3 "there is no prebuilt goodbones for $os on $cpu. With Rust installed, build it (without the page of \`goodbones browse\`):" \
    "  cargo install --locked --git https://github.com/dataquail/goodbones${version:+ --tag v$version} goodbones-cli goodbones-lsp" \
    "then copy goodbones and goodbones-lsp from ~/.cargo/bin to $to. With --version, this script leaves them there."
}

# Whether the bin is this platform's and answers with this version. One of another platform (a
# macOS checkout mounted in a container) is told by its first bytes and not run: a shell takes an
# executable the kernel refuses for a script, and would run its bytes as commands.
answers() {
  [ -f "$1/$2" ] && [ -x "$1/$2" ] || return 1
  # shellcheck disable=SC2254 # `header` is a pattern.
  case $(first_bytes "$1/$2") in
    $header) ;;
    2321*) ;; # `#!`: somebody's wrapper
    *) return 1 ;;
  esac
  [ "$("$1/$2" --version 2>/dev/null </dev/null || :)" = "$2 $version" ]
}

in_place() { answers "$to" goodbones && answers "$to" goodbones-lsp; }

already() {
  say "goodbones $version is already in $to"
  exit 0
}

# Fetches a release's file into the working folder. A transfer that stalls for half a minute ends.
fetch() {
  if [ -n "$from" ]; then
    [ -f "$from/$2" ] || fail 1 "there is no $2 in $from"
    cp "$from/$2" "$work/$2" || fail 1 "could not read $from/$2"
    return
  fi
  if has curl; then
    curl -fsSL --proto '=https' --retry 2 --connect-timeout 20 --speed-limit 1000 --speed-time 30 \
      -o "$work/$2" "$RELEASES/$1/$2" && return
  else
    got=''
    wget -q -t 3 -T 30 -O "$work/$2" "$RELEASES/$1/$2" 2>"$work/said" && got=yes
    # A busybox built without a TLS library of its own says so, and takes any certificate. The
    # checksums would come over the same connection, so they would prove nothing.
    case $(cat "$work/said") in
      *"certificate validation not implemented"*)
        fail 3 "this wget does not check who it downloads from, so nothing was installed: install curl, and ca-certificates with it"
        ;;
    esac
    [ -z "$got" ] || return 0
    cat "$work/said" >&2
  fi
  if [ -n "$version" ]; then
    fail 1 "could not download $RELEASES/$1/$2" \
      "If the network is fine, there is no release $version: see $RELEASES"
  fi
  fail 1 "could not download $RELEASES/$1/$2" \
    "If the network is fine, the latest release is not one this script can install: name one with --version, from $RELEASES"
}

# Sets `version` to the one of SHA256SUMS' archive for this target.
version_listed() {
  while read -r _ name; do
    case $name in
      goodbones-*-"$target".tar.gz)
        version=${name#goodbones-}
        version=${version%-"$target".tar.gz}
        is_version "$version" && return
        ;;
    esac
  done <"$work/SHA256SUMS"
  fail 1 "SHA256SUMS lists no goodbones for $target"
}

# Prints the SHA-256 that SHA256SUMS gives a file, or nothing.
sum_listed() {
  while read -r sum name; do
    if [ "$name" = "$1" ]; then
      say "$sum"
      return
    fi
  done <"$work/SHA256SUMS"
}

sum_of() {
  if has sha256sum; then
    sum=$(sha256sum <"$1")
  elif has shasum; then
    sum=$(shasum -a 256 <"$1")
  else
    sum=$(openssl dgst -sha256 -r <"$1")
  fi
  say "${sum%% *}"
}

need_tools() {
  has sha256sum || has shasum || has openssl ||
    fail 3 "nothing here can check a SHA-256: install sha256sum, shasum or openssl"
  for tool in tar gzip mktemp; do
    has "$tool" || fail 3 "$tool is missing: install it"
  done
  [ -n "$from" ] || has curl || has wget ||
    fail 3 "nothing here can download: install curl, and ca-certificates with it"
}

# Removes what a killed run left: only a folder that a run of this script marked, and that nothing
# has touched for a day.
sweep() {
  for old in "$to"/.goodbones.??????; do
    [ -d "$old" ] && [ ! -L "$old" ] && [ -f "$old/of-install-goodbones" ] || continue
    [ -n "$(find "$old" -prune -mtime +0 2>/dev/null)" ] || continue
    rm -rf "$old" || :
  done
}

main() {
  version='' to='' from='' work=''
  while [ $# -gt 0 ]; do
    case $1 in
      --version | --to | --from)
        case ${2:-} in
          '' | --*) misused "$1 needs a value" ;;
        esac
        case $1 in
          --version) version=${2#v} ;;
          --to) to=$2 ;;
          --from) from=$2 ;;
        esac
        [ "$1" != --version ] || is_version "$version" ||
          misused "--version takes an exact version, as in 0.2.0, not $2"
        shift 2
        ;;
      -h | --help)
        usage
        exit 0
        ;;
      *) misused "unknown argument: $1" ;;
    esac
  done
  defaulted=''
  if [ -z "$to" ]; then
    [ -n "${HOME:-}" ] || misused "HOME is not set: say where to install with --to"
    to=$HOME/.local/bin
    defaulted=yes
  fi
  # A relative folder may begin with a dash.
  case $to in /* | ./* | ../*) ;; *) to=./$to ;; esac
  case $from in '' | /* | ./* | ../*) ;; *) from=./$from ;; esac

  target_of
  if [ -n "$version" ] && in_place; then already; fi
  [ -n "$target" ] || unsupported

  need_tools
  for bin in goodbones goodbones-lsp; do
    [ ! -d "$to/$bin" ] || fail 1 "$to/$bin is a folder, where the bin would go"
  done
  mkdir -p "$to" || fail 1 "could not create $to"

  # Inside `to`, so that moving the bins into place is a rename and never a copy.
  trap '[ -z "$work" ] || rm -rf "$work"' EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
  work=$(mktemp -d "$to/.goodbones.XXXXXX") || fail 1 "could not write in $to"
  : >"$work/of-install-goodbones"
  sweep

  if [ -n "$version" ]; then
    fetch "download/v$version" SHA256SUMS
  else
    fetch latest/download SHA256SUMS
    version_listed
    if in_place; then already; fi
  fi

  folder=goodbones-$version-$target
  archive=$folder.tar.gz
  expected=$(sum_listed "$archive")
  [ -n "$expected" ] || fail 1 "SHA256SUMS lists no $archive"
  fetch "download/v$version" "$archive"
  actual=$(sum_of "$work/$archive")
  [ "$actual" = "$expected" ] || fail 1 "the checksum of $archive is wrong, so nothing was installed" \
    "  expected $expected" "  got      $actual"

  # `o`: as whoever runs this, even root, and not as whoever made the archive.
  tar -xzof "$work/$archive" -C "$work" "$folder/goodbones" "$folder/goodbones-lsp" ||
    fail 1 "could not unpack $archive"
  for bin in goodbones goodbones-lsp; do
    chmod 755 "$work/$folder/$bin"
    answers "$work/$folder" "$bin" ||
      fail 1 "the $bin of $archive does not run here as $bin $version, so nothing was installed"
  done

  # Both or neither, as far as a shell can: a signal now waits. `goodbones` goes last.
  trap '' HUP INT TERM
  for bin in goodbones-lsp goodbones; do
    mv -f "$work/$folder/$bin" "$to/$bin" || fail 1 "could not move $bin into $to: run this again"
  done
  # Another run may have put another version there meanwhile. The last of them to move a bin sees
  # what both made of it, so a mixed pair never goes unsaid.
  in_place || fail 1 "another run was installing into $to at the same time, and what is there is not goodbones $version: run this again"
  say "installed goodbones $version in $to"
  if [ -n "$defaulted" ]; then
    case :$PATH: in
      *:"$to":*) ;;
      *) say "$to is not on your PATH: add it to run goodbones by name" ;;
    esac
  fi
}

# Last, so that a download cut short runs nothing.
main "$@"
