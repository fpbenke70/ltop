#!/bin/sh
# Build a Debian package of ltop with dpkg-deb, without debhelper.
#
#   packaging/deb/build-deb.sh [--no-build] [--no-tls] [--features F] [OUTDIR]
#
# Needs cargo (unless --no-build), dpkg-deb and dpkg-shlibdeps (dpkg >= 1.19,
# no fakeroot: dpkg-deb --root-owner-group). The package is written to OUTDIR
# (default: target/debian) as ltop_<version>_<arch>.deb. Set DEB_MAINTAINER to
# put your own name and address into the control file. File times come from
# SOURCE_DATE_EPOCH (default: last commit), so rebuilds give the same package.
set -eu

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"

build=1
features=""
notls=0
outdir=""
while [ $# -gt 0 ]; do
    case "$1" in
        --no-build) build=0 ;;
        --features) features="$2"; shift ;;
        --no-tls) notls=1 ;;
        -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
        -*) echo "unknown option $1" >&2; exit 2 ;;
        *) outdir="$1" ;;
    esac
    shift
done
outdir=${outdir:-target/debian}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
arch=$(dpkg --print-architecture)
maintainer=${DEB_MAINTAINER:-"ltop maintainers <ltop@users.noreply.invalid>"}
if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then
    SOURCE_DATE_EPOCH=$(git log -1 --format=%ct 2>/dev/null || date +%s)
fi
export SOURCE_DATE_EPOCH

if [ "$build" = 1 ]; then
    set -- --release --locked
    [ "$notls" = 1 ] && set -- "$@" --no-default-features
    [ -n "$features" ] && set -- "$@" --features "$features"
    cargo build "$@"
fi
bin=target/release/ltop
[ -x "$bin" ] || { echo "missing $bin (build first or drop --no-build)" >&2; exit 1; }
"$bin" --version | grep -q " $version\$" || { echo "$bin is not version $version" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
pkg="$work/pkg"
doc="$pkg/usr/share/doc/ltop"
install -d -m 0755 "$pkg/DEBIAN" "$pkg/usr/bin" "$doc/examples" "$pkg/usr/share/man/man1"
install -m 0755 "$bin" "$pkg/usr/bin/ltop"
install -m 0644 packaging/deb/copyright "$doc/copyright"
install -m 0644 README.md NOTICE "$doc/"
install -m 0644 examples/ltop.toml "$doc/examples/ltop.toml"
gzip -9n < CHANGELOG.md > "$doc/changelog.gz"
gzip -9n < docs/ltop.1 > "$pkg/usr/share/man/man1/ltop.1.gz"
chmod 0644 "$doc/changelog.gz" "$pkg/usr/share/man/man1/ltop.1.gz"

# Shared library dependencies, as debhelper would compute them
mkdir -p "$work/src/debian"
printf 'Source: ltop\n\nPackage: ltop\nArchitecture: any\n' > "$work/src/debian/control"
depends=$(cd "$work/src" && dpkg-shlibdeps -O -e "$pkg/usr/bin/ltop" 2>/dev/null \
    | sed -n 's/^shlibs:Depends=//p')
[ -n "$depends" ] || { echo "dpkg-shlibdeps found no dependencies" >&2; exit 1; }

size=$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)
cat > "$pkg/DEBIAN/control" <<CONTROL
Package: ltop
Version: $version
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $size
Depends: $depends
Recommends: ca-certificates
Section: admin
Priority: optional
Description: resource monitor for a landscape of hosts, in the style of btop
 ltop shows CPU, memory, disks, network, GPUs and power of many hosts on
 one terminal page. It looks and handles like btop, but takes every value
 from Prometheus (node_exporter and any PromQL source, e.g. SNMP), so it
 runs anywhere Prometheus is reachable. It only reads; it never acts on
 the hosts it shows.
CONTROL
(cd "$pkg" && find usr -type f | LC_ALL=C sort | xargs md5sum) > "$pkg/DEBIAN/md5sums"
chmod 0644 "$pkg/DEBIAN/control" "$pkg/DEBIAN/md5sums"
find "$pkg" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +

mkdir -p "$outdir"
deb="$outdir/ltop_${version}_${arch}.deb"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$deb" >/dev/null
echo "$deb"
