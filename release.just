# The recipes for a release, which the root justfile has as a module: `just release`

set positional-arguments

# Tag and push a release from main, using the version in crates/bl/Cargo.toml
tag:
    #!/usr/bin/env bash
    set -euo pipefail

    fail() {
        echo "error: $1" >&2
        exit 1
    }

    # Releases are cut from an up-to-date, clean main.
    branch="$(git rev-parse --abbrev-ref HEAD)"
    if [ "$branch" != "main" ]; then
        fail "releases are cut from main (on '$branch')"
    fi
    if [ -n "$(git status --porcelain)" ]; then
        fail "the working tree is not clean"
    fi
    git fetch origin main --tags --quiet
    if [ "$(git rev-parse HEAD)" != "$(git rev-parse origin/main)" ]; then
        fail "main is not in sync with origin/main"
    fi

    # The version comes from the binary's crate, and must not be tagged yet.
    version="$(sed -n 's/^version = "\(.*\)"/\1/p' crates/bl/Cargo.toml | head -1)"
    tag="v$version"
    if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then
        fail "tag $tag already exists, bump the version first"
    fi

    # dist takes the release's notes from its section of the changelog.
    if ! grep -q "^## \[$version\]" CHANGELOG.md; then
        fail "CHANGELOG.md has no section for $version: run 'just release changelog $version' and merge it"
    fi

    read -r -p "Release $tag? [y/N] " answer
    case "$answer" in
        y | Y) ;;
        *)
            echo "aborted"
            exit 1
            ;;
    esac

    git tag -a "$tag" -m "Release $tag"
    git push origin "$tag"
    echo "Once the release workflow has run, approve the npm packages on npmjs.com, under Staged Packages."

# Add a section to CHANGELOG.md for the release `version`, e.g. `just release changelog 0.5.0`: the pull requests merged since the last tag, by their titles. The sections of earlier releases are kept as they are, since they can be edited by hand
changelog version:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v git-cliff >/dev/null || { echo "git-cliff not found, install it with 'brew install git-cliff' or 'cargo install git-cliff'"; exit 1; }
    if grep -qF "## [{{version}}]" CHANGELOG.md; then
        echo "error: CHANGELOG.md already has a section for {{version}}, remove it to write it again" >&2
        exit 1
    fi
    git cliff --unreleased --tag "v{{version}}" --prepend CHANGELOG.md

# Commit the Homebrew formula of each release in $PLAN, dist's plan, to the tap checked out at `tap`, and push it (run by the release workflow)
[no-cd]
publish-formula tap:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{tap}}"
    git config user.name "github-actions[bot]"
    git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
    export PATH="/home/linuxbrew/.linuxbrew/bin:$PATH"
    brew update

    # Each release with a formula, as a line of JSON. Its formula may be named
    # other than the app.
    releases="$(jq --compact-output '.releases[] | select(any(.artifacts[]; endswith(".rb")))' <<<"$PLAN")"
    while IFS= read -r release; do
        [ -n "$release" ] || continue
        formula="$(jq --raw-output '.artifacts[] | select(endswith(".rb"))' <<<"$release")"
        version="$(jq --raw-output '.app_version' <<<"$release")"

        # Fix the formula's style, without reformatting its description or homepage.
        brew style --except-cops FormulaAudit/Homepage,FormulaAudit/Desc,FormulaAuditStrict \
            --fix "Formula/$formula" || true

        git add "Formula/$formula"
        git commit --message "${formula%.rb} $version"
    done <<<"$releases"

    git push
