#!/usr/bin/env bash
# Labels a pull request by branch prefix and changed paths, and welcomes
# people on their first pull request. Run by .github/workflows/pr-triage.yml.
#
# Inputs (environment):
#   NUMBER   pull request number (untrusted, validated here)
#   ACTION   opened, reopened or synchronize (untrusted, validated here)
#   RUN_SHA  head commit the intake run saw; the run is skipped if it differs
#   GH_REPO  owner/name
#   DRY_RUN  if set, print what would happen instead of changing anything
#
# Try it locally: DRY_RUN=1 NUMBER=13 ACTION=opened GH_REPO=flxnsee/islet \
#   bash .github/scripts/triage-pr.sh
set -euo pipefail

[[ "${NUMBER:-}" =~ ^[0-9]{1,9}$ ]] || { echo "::error::invalid pull request number"; exit 1; }
case "${ACTION:-}" in
  opened | reopened | synchronize) ;;
  *) echo "::error::invalid action"; exit 1 ;;
esac

run() {
  if [[ -n "${DRY_RUN:-}" ]]; then
    printf 'would run:'
    printf ' %q' "$@"
    printf '\n'
  else
    "$@"
  fi
}

# One request, one value per line: head commit, branch, author, is_bot, then
# every changed path. Git refs and logins cannot contain newlines.
mapfile -t pr < <(gh pr view "$NUMBER" --json headRefName,headRefOid,files,author \
  --jq '.headRefOid, .headRefName, .author.login, (.author.is_bot | tostring), .files[].path')
((${#pr[@]} >= 4)) || { echo "::error::could not read pull request $NUMBER"; exit 1; }
head_sha=${pr[0]}
branch=${pr[1]}
author=${pr[2]}
is_bot=${pr[3]}
paths=("${pr[@]:4}")

# The artifact only names a pull request. Make sure it is the one whose
# commit triggered the run, so a pull request cannot point this at another.
if [[ -n "${RUN_SHA:-}" && "$head_sha" != "$RUN_SHA" ]]; then
  echo "::notice::pull request $NUMBER does not match the triggering commit (it may have been pushed to again); skipping"
  exit 0
fi

# Labels -------------------------------------------------------------------

labels=()
case "$branch" in
  feat/*) labels+=("type: feature") ;;
  fix/*) labels+=("type: bug") ;;
  perf/*) labels+=("type: perf") ;;
  refactor/*) labels+=("type: refactor") ;;
  docs/*) labels+=("type: docs") ;;
  chore/* | build/* | ci/* | test/*) labels+=("type: chore") ;;
esac

markdown=0 window=false themes=false build=false
for path in "${paths[@]}"; do
  case "$path" in *.md) markdown=$((markdown + 1)) ;; esac
  case "$path" in
    crates/islet-app/src/window.rs | crates/islet-app/src/hit_area.rs | \
      crates/islet-core/src/layout.rs | crates/islet-core/src/hit_area.rs | \
      crates/islet-windows/src/region.rs | crates/islet-windows/src/display.rs | \
      ui/src/hitArea.ts) window=true ;;
    themes/* | crates/islet-themes/*) themes=true ;;
    crates/islet-app/tauri.conf.json | crates/islet-app/icons/* | \
      crates/islet-app/build.rs) build=true ;;
  esac
done

if ((${#paths[@]} > 0 && ${#paths[@]} == markdown)) && [[ "$branch" != docs/* ]]; then
  labels+=("type: docs")
fi
if $window; then labels+=("area: window"); fi
if $themes; then labels+=("area: themes"); fi
if $build; then labels+=("area: build"); fi

if ((${#labels[@]} > 0)); then
  run gh pr edit "$NUMBER" --add-label "$(IFS=,; echo "${labels[*]}")"
else
  echo "no labels apply"
fi

# Welcome ------------------------------------------------------------------

[[ "$ACTION" == opened ]] || exit 0
[[ "$is_bot" == false ]] || exit 0
[[ "$author" =~ ^[A-Za-z0-9-]{1,39}$ ]] || { echo "::error::unexpected author login"; exit 1; }

# Count the author's other pull requests here. Excluding this one by number
# keeps the result right even before search has indexed the new pull request.
others=$(gh api -X GET search/issues -f q="repo:$GH_REPO is:pr author:$author" -f per_page=5 \
  --jq "[.items[] | select(.number != $NUMBER)] | length")
if ((others > 0)); then
  echo "$author has contributed before; no welcome needed"
  exit 0
fi

run gh pr comment "$NUMBER" --body "Thanks for your first pull request to Islet! 🎉

A few things that help it land quickly:

- The title follows Conventional Commits, for example \`feat(media): add now-playing widget\`. A check will tell you if not, and you can edit the title at any time.
- CI runs \`cargo fmt\`, \`cargo clippy\`, \`cargo test\` and the UI tests. If something fails, the log says what to fix, and you are welcome to ask here.
- Screenshots or a short recording help a lot for visual changes.

The maintainer will review it soon. Welcome aboard!"
