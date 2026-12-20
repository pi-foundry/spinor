#!/bin/sh
# Build both websites and their docs books into one tree, ready for one
# GitHub Pages deployment:
#
#   OUT/spinor/        the spinor website      (sites/spinor/)
#   OUT/spinor/docs/   the spinor book         (sites/spinor/docs/, mdBook)
#   OUT/spine/         the Spine website       (sites/spine/)
#   OUT/spine/docs/    the Spine book          (sites/spine/docs/, mdBook)
#
# Usage: sites/build.sh [OUT]          (default OUT: _site, must be empty)
#
# Each site's base path is BASE_PATH in its site.env (/spinor/, /spine/).
# Override them for another host with SPINOR_BASE and SPINE_BASE, for
# example: SPINOR_BASE=/ SPINE_BASE=/ sites/build.sh out
# The folders in OUT keep the site names; the base paths only change the
# links inside the pages.
#
# Needs mdBook (the version is in .tool-versions) on the PATH.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
out=${1:-_site}

if [ -e "$out" ] && [ -n "$(ls -A "$out")" ]; then
    echo "build.sh: $out is not empty; remove it or name another folder" >&2
    exit 1
fi
mkdir -p "$out"
out=$(cd "$out" && pwd)

command -v mdbook >/dev/null || {
    echo "build.sh: mdbook not found; install it (see .tool-versions)" >&2
    exit 1
}

# The base path of a site: from the environment, else from its site.env.
base_of() {
    name=$1
    override=$2
    if [ -n "$override" ]; then
        base=$override
    else
        base=$(sed -n 's/^BASE_PATH=//p' "$here/$name/site.env")
    fi
    case "$base" in
        /*/ | /) ;;
        *)
            echo "build.sh: base path of $name must start and end with /, got '$base'" >&2
            exit 1
            ;;
    esac
    echo "$base"
}

spinor_base=$(base_of spinor "${SPINOR_BASE:-}")
spine_base=$(base_of spine "${SPINE_BASE:-}")

build_site() {
    name=$1
    base=$2
    dest="$out/$name"
    mkdir -p "$dest"
    cp -R "$here/$name/assets" "$dest/assets"
    cp "$here/$name/style.css" "$dest/style.css"
    # Pages are plain HTML with three placeholders: {{base}} (this site),
    # {{spinor}} and {{spine}} (the two sites, for links between them).
    for page in "$here/$name"/*.html; do
        sed -e "s|{{base}}|$base|g" \
            -e "s|{{spinor}}|$spinor_base|g" \
            -e "s|{{spine}}|$spine_base|g" \
            "$page" >"$dest/$(basename "$page")"
    done
    MDBOOK_OUTPUT__HTML__SITE_URL="${base}docs/" \
        mdbook build "$here/$name/docs" -d "$dest/docs"
    echo "built $name at $base -> $dest"
}

build_site spinor "$spinor_base"
build_site spine "$spine_base"

# Serve files as they are (no Jekyll processing on GitHub Pages).
touch "$out/.nojekyll"
