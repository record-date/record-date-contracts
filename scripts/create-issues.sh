#!/usr/bin/env bash
# Create the Wave issues described in docs/wave-issues.md on GitHub. Idempotent: an issue whose
# title already exists (open or closed) is skipped. Needs the GitHub CLI (`gh`) for real runs.
#
#   scripts/create-issues.sh --dry-run                    # print what would be created
#   scripts/create-issues.sh --repo owner/name            # create the issues
#
# Each "## N. type(scope): title (Complexity, points)" section of docs/wave-issues.md becomes one
# issue titled "type(scope): title" with the labels complexity:<level> and type:<type>. The body
# has Summary, Acceptance Criteria (checkboxes), Tech Stack and the test command.
set -euo pipefail
cd "$(dirname "$0")/.."

REPO=""
DRY_RUN=0
FILE="docs/wave-issues.md"
while [ $# -gt 0 ]; do
  case "$1" in
    --repo) REPO="${2:?--repo needs owner/name}"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    --file) FILE="${2:?--file needs a path}"; shift 2 ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[ -f "$FILE" ] || { echo "missing $FILE" >&2; exit 1; }

if [ "$DRY_RUN" -eq 0 ]; then
  command -v gh >/dev/null || { echo "gh (GitHub CLI) is required" >&2; exit 1; }
  command -v jq >/dev/null || { echo "jq is required" >&2; exit 1; }
  [ -n "$REPO" ] || REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
fi
GH_REPO_ARGS=()
[ -n "$REPO" ] && GH_REPO_ARGS=(--repo "$REPO")

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Split the backlog into one file per issue section.
awk -v dir="$WORK" '
  /^## [0-9]+\. / { n++; out = sprintf("%s/issue-%02d.md", dir, n) }
  out { print > out }
' "$FILE"

ensure_label() { # name color description
  if [ "$DRY_RUN" -eq 1 ]; then echo "  [dry-run] label $1"; return; fi
  gh label create "$1" --color "$2" --description "$3" "${GH_REPO_ARGS[@]}" --force >/dev/null
}
for level in trivial:0e8a16:"Wave 100 points" medium:fbca04:"Wave 150 points" high:d93f0b:"Wave 200 points"; do
  IFS=: read -r name color desc <<<"$level"
  ensure_label "complexity:$name" "$color" "$desc"
done
for t in feat:1d76db fix:b60205 docs:0075ca test:5319e7 chore:cfd3d7 refactor:c5def5; do
  ensure_label "type:${t%%:*}" "${t##*:}" "Kind of change: ${t%%:*}"
done

existing_titles=""
if [ "$DRY_RUN" -eq 0 ]; then
  existing_titles="$(gh issue list "${GH_REPO_ARGS[@]}" --state all --limit 500 --json title -q '.[].title')"
fi

# Default test command: the first backtick line after "Test command for every issue".
default_test="$(awk '/^Test command for every issue/ { on = 1; next } on && /^`/ { print; exit }' "$FILE")"

created=0; skipped=0
for f in "$WORK"/issue-*.md; do
  [ -e "$f" ] || continue
  heading="$(head -n 1 "$f")"
  # "## 1. feat(scope): title (High, 200)"
  full="${heading#\#\# }"; full="${full#*. }"
  complexity="$(sed -n 's/.*(\(Trivial\|Medium\|High\), [0-9]*)$/\1/p' <<<"$full" | tr 'A-Z' 'a-z')"
  title="$(sed 's/ ([A-Za-z]*, [0-9]*)$//' <<<"$full")"
  type="${title%%[(:]*}"
  [ -n "$complexity" ] || { echo "no complexity in heading: $heading" >&2; exit 1; }

  # Extract a "**Label.**" paragraph (up to the next bold label or end of file).
  section() {
    awk -v key="**$1.**" '
      index($0, key) == 1 { on = 1; sub(/^\*\*[^*]*\*\* ?/, ""); print; next }
      on && /^\*\*[A-Za-z ]+\.\*\*/ { on = 0 }
      on { print }
    ' "$f"
  }
  summary="$(section Context)"$'\n\n'"$(section Scope)"
  hints="$(section Hints)"
  criteria="$(section "Acceptance criteria")"
  stack="$(section "Tech stack")"
  testcmd="$(section "Test command")"
  [ -n "$testcmd" ] || testcmd="$default_test"

  body="$WORK/body.md"
  {
    echo "## Summary"; echo; echo "$summary"; echo
    [ -n "$hints" ] && { echo "### Implementation hints"; echo; echo "$hints"; echo; }
    echo "## Acceptance Criteria"; echo; echo "$criteria" | sed 's/^- /- [ ] /'; echo
    echo "## Tech Stack"; echo; echo "$stack"; echo
    echo "## How to verify"; echo; echo "$testcmd"; echo
    echo "Complexity: ${complexity}. Pull requests should say \`Closes #<this issue>\`."
  } >"$body"

  if grep -Fxq -- "$title" <<<"$existing_titles"; then
    echo "skip (exists): $title"; skipped=$((skipped + 1)); continue
  fi
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "[dry-run] would create: $title  [complexity:$complexity, type:$type]"
    [ "${VERBOSE:-0}" = 1 ] && cat "$body"
  else
    gh issue create "${GH_REPO_ARGS[@]}" --title "$title" --body-file "$body" \
      --label "complexity:$complexity" --label "type:$type" >/dev/null
    echo "created: $title"
  fi
  created=$((created + 1))
done
echo "done: $created to create/created, $skipped skipped"
