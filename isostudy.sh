#!/usr/bin/env bash
# ==============================================================================
# isostudy launcher — refined interactive TUI studio & manager
#
# Usage:
#   ./isostudy.sh                 interactive TUI menu
#   ./isostudy.sh study <subject> launch desktop app for subject
#   ./isostudy.sh notes <subject> open offline 3D CAD notes in browser
#   ./isostudy.sh doctor          system & dependency diagnostics
#   ./isostudy.sh build           compile / update native app (release)
#   ./isostudy.sh help            show CLI usage
#
# Pure bash with zero mandatory dependencies. Optional: fzf, poppler, ffmpeg.
# Set NO_COLOR=1 to disable ANSI styling.
# ==============================================================================

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WS="${ISOSTUDY_WORKSPACE:-$ROOT/workspace}"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/isostudy"
mkdir -p "$CACHE"
LOG="$CACHE/launcher.log"
export RUNE_PERF_WARN=0

# ---------------------------------------------------------------- styling -----
if [[ -t 1 && -z "${NO_COLOR:-}" ]]; then
  B=$'\e[1m' D=$'\e[2m' R=$'\e[0m'
  RED=$'\e[38;5;203m' GRN=$'\e[38;5;120m' YEL=$'\e[38;5;221m'
  BLU=$'\e[38;5;75m'  MAG=$'\e[38;5;176m' CYN=$'\e[38;5;81m'
  WHT=$'\e[38;5;255m' DIM=$'\e[38;5;242m' BG_CYN=$'\e[48;5;24m'
else
  B="" D="" R="" RED="" GRN="" YEL="" BLU="" MAG="" CYN="" WHT="" DIM="" BG_CYN=""
fi
TTY=0; [[ -t 0 && -t 1 ]] && TTY=1

ok()   { printf "  %s✓%s %s\n" "$GRN" "$R" "$*"; }
bad()  { printf "  %s✗%s %s\n" "$RED" "$R" "$*"; }
warn() { printf "  %s!%s %s\n" "$YEL" "$R" "$*"; }
info() { printf "  %s›%s %s\n" "$CYN" "$R" "$*"; }
hint() { printf "    %s%s%s\n" "$DIM" "$*" "$R"; }
die()  { bad "$*"; exit 1; }

cursor_off() { [[ $TTY == 1 ]] && printf '\e[?25l'; }
cursor_on()  { [[ $TTY == 1 ]] && printf '\e[?25h'; }
trap 'cursor_on; printf "%s" "$R"' EXIT
trap 'cursor_on; echo; exit 130' INT

draw_box_header() {
  local title="$1" sub="${2:-}"
  local term_w; term_w=$(tput cols 2>/dev/null || echo 80)
  (( term_w > 90 )) && term_w=90

  local len1=${#title}
  local len2=${#sub}
  local inner_w=$len1
  (( len2 > inner_w )) && inner_w=$len2
  (( inner_w < 66 )) && inner_w=66

  local max_inner=$((term_w - 8))
  (( max_inner < 40 )) && max_inner=40
  if (( inner_w > max_inner )); then
    inner_w=$max_inner
  fi

  if (( ${#title} > inner_w )); then
    title="${title:0:$((inner_w - 3))}..."
  fi
  if (( ${#sub} > inner_w )); then
    sub="...${sub:$((${#sub} - inner_w + 3))}"
  fi

  local line_h="" i
  for ((i = 0; i < inner_w + 2; i++)); do line_h+="─"; done

  # Top border
  printf "  %s╭%s╮%s\n" "$CYN" "$line_h" "$R"

  # Line 1: Title
  local pad1=$((inner_w - ${#title}))
  local sp1=""
  for ((i = 0; i < pad1; i++)); do sp1+=" "; done
  printf "  %s│%s %s%s%s%s %s│%s\n" "$CYN" "$R" "$B$CYN" "$title" "$R" "$sp1" "$CYN" "$R"

  # Line 2: Subtitle
  if [[ -n "$sub" ]]; then
    local pad2=$((inner_w - ${#sub}))
    local sp2=""
    for ((i = 0; i < pad2; i++)); do sp2+=" "; done
    printf "  %s│%s %s%s%s%s %s│%s\n" "$CYN" "$R" "$DIM" "$sub" "$R" "$sp2" "$CYN" "$R"
  fi

  # Bottom border
  printf "  %s╰%s╯%s\n" "$CYN" "$line_h" "$R"
}

banner() {
  [[ $TTY == 1 ]] && clear
  local v="v0.1.0"
  if [[ -x "$(bin 2>/dev/null)" ]]; then
    v=$("$(bin)" --version 2>/dev/null | awk '{print $2}')
  fi
  echo
  draw_box_header "◆ isostudy $v · Offline Exam-Prep Studio" "Workspace: ${WS/#$HOME/~}"
  echo
}

pause() {
  [[ $TTY == 1 ]] || return 0
  printf "\n  %sPress any key to continue…%s" "$DIM" "$R"
  read -rsn1 _
  echo
}

# ---------------------------------------------------------------- menu TUI ----
menu() {
  local title=$1; shift
  local items=("$@") n=$# sel=0 key i label desc hotkey
  if [[ $TTY == 0 ]]; then
    printf "  %s%s%s\n\n" "$B" "$title" "$R"
    for i in "${!items[@]}"; do
      printf "    %d) %s\n" $((i + 1)) "${items[i]%%|*}"
    done
    local sel_in=""
    read -rp "  Select [1-$n, q]: " sel_in
    if [[ "$sel_in" == "q" || "$sel_in" == "Q" ]]; then
      CHOICE=-1
    elif [[ "$sel_in" =~ ^[0-9]+$ ]]; then
      CHOICE=$((sel_in - 1))
    else
      CHOICE=-1
    fi
    return
  fi

  cursor_off
  printf "  %s%s%s   %s↑/↓ move · enter select · number jump · q back%s\n\n" "$B$WHT" "$title" "$R" "$DIM" "$R"

  while :; do
    for i in "${!items[@]}"; do
      label=${items[i]%%|*}
      desc=""
      [[ ${items[i]} == *"|"* ]] && desc=${items[i]#*|}
      hotkey=$(( (i + 1) % 10 ))

      if (( i == sel )); then
        printf '\e[2K  %s%s ▸ [%s] %-26s%s %s%-42s%s\n' "$CYN" "$B" "$hotkey" "$label" "$R" "$CYN" "$desc" "$R"
      else
        printf '\e[2K    %s[%s]%s %-26s %s%-42s%s\n' "$DIM" "$hotkey" "$R" "$label" "$DIM" "$desc" "$R"
      fi
    done

    IFS= read -rsn1 key
    if [[ $key == $'\e' ]]; then
      read -rsn2 -t 0.05 key || key=q
    fi

    case $key in
      '[A'|k|K) (( sel = (sel - 1 + n) % n )) ;;
      '[B'|j|J) (( sel = (sel + 1) % n )) ;;
      '') CHOICE=$sel; break ;;
      q|Q) CHOICE=-1; break ;;
      [1-9])
        if (( key <= n )); then
          CHOICE=$((key - 1))
          break
        fi
        ;;
      0)
        if (( n >= 10 )); then
          CHOICE=9
          break
        fi
        ;;
    esac
    printf '\e[%dA' "$n"
  done
  cursor_on
  echo
}

# Spinner with timer and clean inline display
spin() {
  local msg=$1; shift
  echo "=== $(date '+%F %T') $*" >>"$LOG"
  if [[ $TTY == 0 ]]; then
    local t0=$SECONDS rc
    SPIN_OUT=$("$@" 2>&1); rc=$?
    printf '%s\n' "$SPIN_OUT" >>"$LOG"
    if (( rc == 0 )); then
      ok "$msg ($((SECONDS - t0))s)"
    else
      bad "$msg failed"
      printf '%s\n' "$SPIN_OUT" | tail -n 12
    fi
    return $rc
  fi

  local tmp; tmp=$(mktemp)
  "$@" >"$tmp" 2>&1 &
  local pid=$! frames='⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏' i=0 start=$SECONDS last w
  local cols_w; cols_w=$(tput cols 2>/dev/null || echo 80)
  w=$(( cols_w - ${#msg} - 20 ))
  (( w < 10 )) && w=10
  cursor_off
  while kill -0 "$pid" 2>/dev/null; do
    last=$(tail -n1 "$tmp" 2>/dev/null | tr -d '\r' | sed 's/\x1b\[[0-9;]*m//g' | cut -c1-"$w")
    printf '\r\e[2K  %s%s%s %s %s(%ds)%s %s%s%s' "$CYN" "${frames:i++%10:1}" "$R" "$msg" "$DIM" $((SECONDS - start)) "$R" "$DIM" "$last" "$R"
    sleep 0.08
  done
  wait "$pid"; local rc=$?
  cat "$tmp" >>"$LOG"; SPIN_OUT=$(cat "$tmp"); rm -f "$tmp"
  printf '\r\e[2K'; cursor_on
  if (( rc == 0 )); then
    ok "$msg ${DIM}($((SECONDS - start))s)${R}"
  else
    bad "$msg failed"
    printf '%s\n' "$SPIN_OUT" | tail -n 12 | sed "s/^/    $DIM/;s/$/$R/"
    hint "Full log saved to: $LOG"
  fi
  return $rc
}

ask() {
  local p=$1 d=${2:-}
  local a
  read -erp "  ${B}?${R} $p${d:+ ${DIM}[$d]${R}} " a
  echo "${a:-$d}"
}

confirm() {
  local a
  read -rp "  ${B}?${R} $1 ${DIM}[Y/n]${R} " a
  [[ -z $a || $a == [yY]* ]]
}

# ---------------------------------------------------------------- binary ------
bin() {
  if [[ -x "$ROOT/target/release/isostudy" ]]; then
    echo "$ROOT/target/release/isostudy"
  elif [[ -x "$ROOT/target/debug/isostudy" ]]; then
    echo "$ROOT/target/debug/isostudy"
  else
    return 1
  fi
}

app() {
  "$(bin)" --workspace "$WS" "$@"
}

stale() {
  local b; b=$(bin) || return 0
  [[ -n $(find "$ROOT/crates" "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" -newer "$b" -type f -print -quit 2>/dev/null) ]]
}

build() {
  command -v cargo >/dev/null || {
    bad "Rust toolchain is not installed."
    hint "Install via: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    return 1
  }
  info "Building isostudy (release). Initial compilation may take 2-4 minutes..."
  ( cd "$ROOT" && spin "cargo build --release" cargo build --release -p isostudy-app )
}

need_app() {
  if ! bin >/dev/null; then
    warn "The isostudy application binary is not built yet."
    confirm "Build it now?" && build || return 1
  elif stale; then
    warn "Application source has been updated since last build."
    if confirm "Recompile latest version now?"; then
      build || return 1
    fi
  fi
  return 0
}

# ---------------------------------------------------------------- subjects ----
subjects() {
  local d
  for d in "$WS"/*/; do
    [[ -d $d ]] && basename "$d"
  done
}

readiness() {
  local s=$1
  [[ -f "$WS/$s/subject.json" ]] || { echo "-|not set up"; return; }
  local line; line=$(app progress "$s" 2>/dev/null | head -n1 || true)
  local pct; pct=$(grep -oE '[0-9]+% ready' <<<"$line" | grep -oE '^[0-9]+' || echo "0")
  local n; n=$(app progress "$s" 2>/dev/null | grep -cE '^\s+(todo|drafted|scene|verified) ' || echo "0")
  echo "${pct:-0}|$n topics"
}

bar() {
  local p=$1 w=14 f i out=""
  f=$(( p * w / 100 ))
  local c=$RED
  (( p >= 40 )) && c=$YEL
  (( p >= 80 )) && c=$GRN
  for ((i = 0; i < w; i++)); do
    out+=$([[ $i -lt $f ]] && echo "█" || echo "░")
  done
  printf "%s%s%s%s%s" "$c" "${out:0:f}" "$DIM" "${out:f}" "$R"
}

pick_subject() {
  local list=() s r items=()
  mapfile -t list < <(subjects)
  if (( ${#list[@]} == 0 )); then
    warn "No subjects found in workspace. Create one with “New subject”."
    SUBJECT=""
    return 1
  fi
  for s in "${list[@]}"; do
    r=$(readiness "$s")
    if [[ ${r%%|*} == "-" ]]; then
      items+=("$s|${YEL}not configured${R}")
    else
      local pct=${r%%|*}
      local count=${r#*|}
      items+=("$s|$(bar "$pct") ${B}${pct}%${R}  ${DIM}${count}${R}")
    fi
  done
  menu "${1:-Select Subject}" "${items[@]}"
  (( CHOICE >= 0 )) || { SUBJECT=""; return 1; }
  SUBJECT=${list[CHOICE]}
}

open_path() {
  if command -v xdg-open >/dev/null; then
    setsid -f xdg-open "$1" >/dev/null 2>&1
  elif command -v open >/dev/null; then
    open "$1"
  else
    info "Open this file in your browser: $1"
  fi
}

# ---------------------------------------------------------------- actions -----
do_study() {
  local s=${1:-}
  [[ -n $s ]] || { pick_subject "Study Which Subject?" || return; s=$SUBJECT; }
  [[ -f "$WS/$s/subject.json" ]] || {
    warn "Subject “$s” is not configured. Import syllabus and run Ingest first."
    return 1
  }
  need_app || return 1
  local log="$CACHE/app-$s.log"
  setsid -f "$(bin)" --workspace "$WS" --subject "$s" >"$log" 2>&1
  sleep 0.8
  ok "Launched ${B}$s${R} workbench in a new window."
  hint "Controls: ←/→ steps · Space play · E explode · Click module to pull out · Esc dock · [ ] topics"
}

do_notes() {
  local s=${1:-}
  [[ -n $s ]] || { pick_subject "Open Offline Notes for Which Subject?" || return; s=$SUBJECT; }
  local page="$WS/$s/dist/notes.html"
  if [[ ! -f $page ]] || [[ -n $(find "$WS/$s/topics" -newer "$page" -type f -print -quit 2>/dev/null) ]]; then
    need_app || return 1
    spin "Compiling interactive notes for $s" app export web "$s" --no-wasm || return 1
  fi
  open_path "$page"
  ok "Opened offline notes: ${B}${page/#$HOME/~}${R}"
  hint "Zero dependencies. Self-contained 3D CAD notes can be viewed offline on any device."
}

do_new() {
  need_app || return 1
  local name; name=$(ask "Enter short subject ID (lowercase letters, numbers, hyphens)" "")
  [[ $name =~ ^[a-z0-9][a-z0-9-]*$ ]] || {
    bad "Invalid subject ID. Use lowercase letters, digits, and hyphens (e.g., 'os', 'sat', 'dl')."
    return 1
  }
  [[ -e "$WS/$name" ]] && {
    warn "Subject directory “$name” already exists."
    return 1
  }
  app init "$name" >/dev/null && ok "Created subject workspace: ${B}$name${R}"
  hint "Next step: Import syllabus and notes via menu option [4], then run Ingest [5]."
}

is_secret() {
  [[ ${1,,} =~ \.(pem|key|p12|pfx|ppk|kdbx)$ || ${1,,} =~ (credential|secret|password|\.env$|id_rsa|id_ed25519) ]]
}
is_material() {
  [[ ${1,,} =~ \.(pdf|pptx|png|jpe?g|webp|txt|md)$ ]]
}

do_import() {
  pick_subject "Import Files into Which Subject?" || return
  local s=$SUBJECT
  menu "Select Import Category" \
    "Syllabus Document|Official curriculum, units, and topic tree (PDF/TXT)" \
    "Study Materials|Lecture slides, notes, assignments, textbook PDFs, images"
  (( CHOICE >= 0 )) || return
  local kind=$CHOICE
  local dir; dir=$(ask "Path to source directory" "$HOME")
  dir=${dir/#\~/$HOME}
  [[ -d $dir ]] || { bad "Directory not found: $dir"; return 1; }

  local files=() f skipped=0
  while IFS= read -r -d '' f; do
    if is_secret "$f"; then skipped=$((skipped + 1)); continue; fi
    is_material "$f" && files+=("$f")
  done < <(find "$dir" -maxdepth 3 -type f -not -path '*/.*' -print0 2>/dev/null | sort -z)

  (( skipped )) && warn "Safely filtered out $skipped private key/credential file(s)."
  (( ${#files[@]} )) || { warn "No compatible PDFs, PPTX, images or text documents found."; return 1; }

  local chosen=()
  if command -v fzf >/dev/null && [[ $TTY == 1 ]]; then
    mapfile -t chosen < <(printf '%s\n' "${files[@]}" | sed "s|^$dir/||" | fzf --multi --height=60% --reverse --border \
      --prompt="files › " --header="Tab selects · Ctrl-A all · Enter imports · Esc cancels" --bind 'ctrl-a:select-all' | sed "s|^|$dir/|")
  else
    local i
    for i in "${!files[@]}"; do
      printf '    %s%3d%s %s\n' "$DIM" $((i + 1)) "$R" "${files[i]#"$dir"/}"
    done
    local pick; pick=$(ask "Numbers to import (e.g. 1 3 5-8), or “all”" "all")
    if [[ $pick == all ]]; then
      chosen=("${files[@]}")
    else
      for i in $(sed 's/,/ /g' <<<"$pick"); do
        if [[ $i =~ ^([0-9]+)-([0-9]+)$ ]]; then
          for ((k = BASH_REMATCH[1]; k <= BASH_REMATCH[2]; k++)); do chosen+=("${files[k - 1]}"); done
        elif [[ $i =~ ^[0-9]+$ ]]; then
          chosen+=("${files[i - 1]}")
        fi
      done
    fi
  fi
  (( ${#chosen[@]} )) || { info "No files selected."; return; }

  local flag=()
  (( kind == 0 )) && flag=(--syllabus)
  spin "Importing ${#chosen[@]} file(s) into $s" app import "$s" "${flag[@]}" "${chosen[@]}" || return 1
  confirm "Extract text & generate citations now (Ingest)?" && do_ingest "$s"
}

do_ingest() {
  local s=${1:-}
  [[ -n $s ]] || { pick_subject "Ingest Which Subject?" || return; s=$SUBJECT; }
  need_app || return 1
  spin "Extracting lecture slides, text & citations for $s" app ingest "$s" || return 1
  printf '%s\n' "$SPIN_OUT" | grep -vE '^rune' | sed "s/^/    $DIM/;s/$/$R/"
  [[ -f "$WS/$s/subject.json" ]] && ok "Generated topic tree: ${B}${WS/#$HOME/~}/$s/subject.json${R}"
}

do_validate() {
  pick_subject "Validate Which Subject?" || return
  local s=$SUBJECT
  need_app || return 1
  echo
  info "Auditing CAD topology, module explode states, label bounds, and citations..."
  local out rc
  out=$(app validate "$s" 2>&1); rc=$?
  echo
  while IFS= read -r l; do
    case $l in
      *error*" error(s)"*) ;;
      *": error"*|error:*) printf '  %s✗%s %s\n' "$RED" "$R" "$l" ;;
      *warn*) printf '  %s!%s %s\n' "$YEL" "$R" "$l" ;;
      rune:*) ;;
      *) [[ -n $l ]] && printf '  %s%s%s\n' "$DIM" "$l" "$R" ;;
    esac
  done <<<"$out"
  echo
  if (( rc == 0 )); then
    ok "Validation passed: $(tail -n1 <<<"$out")"
  else
    bad "Validation reported errors: $(tail -n1 <<<"$out")"
  fi
}

do_progress() {
  pick_subject "Inspect Progress for Which Subject?" || return
  local s=$SUBJECT
  need_app || return 1
  echo
  draw_box_header "Progress & Readiness Report: $s" ""
  echo
  local l t
  while IFS= read -r l; do
    t=${l#"${l%%[![:space:]]*}"}
    case $t in
      log\ *) printf '  %s%s%s\n' "$DIM" "$t" "$R" ;;
      verified\ *) printf '  %s● [VERIFIED]%s %s\n' "$GRN" "$R" "$t" ;;
      scene\ *) printf '  %s● [SCENE]   %s %s\n' "$CYN" "$R" "$t" ;;
      drafted\ *) printf '  %s● [DRAFTED] %s %s\n' "$YEL" "$R" "$t" ;;
      todo\ *) printf '  %s○ [TODO]    %s %s\n' "$DIM" "$R" "$t" ;;
      *"% ready"*) printf '\n  %s%s%s\n\n' "$B$GRN" "$t" "$R" ;;
    esac
  done < <(app progress "$s" 2>/dev/null)
}

do_export() {
  pick_subject "Export Offline Bundle for Which Subject?" || return
  local s=$SUBJECT
  need_app || return 1
  spin "Exporting standalone web bundle for $s" app export web "$s" --no-wasm || return 1
  local page="$WS/$s/dist/notes.html"
  ok "Compiled offline notes: ${B}${page/#$HOME/~}${R} ${DIM}($(du -h "$page" | cut -f1))${R}"
  confirm "Launch notes in default browser now?" && open_path "$page"
}

doctor() {
  echo
  draw_box_header "isostudy System Diagnostics" "Checking dependencies, compilers and libraries"
  echo
  local problems=0

  # Rust toolchain
  if command -v cargo >/dev/null; then
    ok "Rust Toolchain: $(rustc --version 2>/dev/null | awk '{print $2}') (cargo ready)"
  else
    bad "Rust Toolchain is missing."
    hint "Install via: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    problems=$((problems + 1))
  fi

  # Linux GUI libraries
  if [[ $(uname) == Linux ]]; then
    local miss=()
    for lib in xkbcommon wayland-client; do
      if command -v pkg-config >/dev/null; then
        pkg-config --exists "$lib" || miss+=("$lib")
      else
        ls /usr/lib*/lib"$lib".so /usr/lib/*/lib"$lib".so >/dev/null 2>&1 || miss+=("$lib")
      fi
    done
    if (( ${#miss[@]} == 0 )); then
      ok "Linux GUI Libraries: libxkbcommon & libwayland-client present."
    else
      bad "Missing GUI development libraries: ${miss[*]}"
      hint "Debian/Ubuntu: sudo apt install libxkbcommon-dev libwayland-dev"
      hint "Fedora:        sudo dnf install libxkbcommon-devel wayland-devel"
      problems=$((problems + 1))
    fi
  fi

  # App binary build status
  if bin >/dev/null; then
    if stale; then
      warn "App is built, but source files have changed."
      hint "Select [8] Build / update app to recompile."
    else
      ok "Application Binary: compiled & ready ${DIM}($(basename "$(dirname "$(bin)")"))${R}"
    fi
  else
    bad "Application Binary: not built yet."
    hint "Select [8] Build / update app (takes 2-4 minutes on initial compile)"
    problems=$((problems + 1))
  fi

  # Workspace directory
  if [[ -d $WS ]]; then
    ok "Workspace: active at ${DIM}${WS/#$HOME/~}${R} ($(subjects | wc -l) subjects configured)"
  else
    warn "Workspace directory not created yet. Created automatically on first subject."
  fi

  # Upstream Skills Check
  if [[ -d "$ROOT/.agents/skills/anatomy" ]]; then
    ok "Upstream Skills: Anatomy skill present."
  else
    warn "Anatomy skill not present. Run ./setup.sh --skills to clone."
  fi

  # Optional utilities
  command -v python3 >/dev/null && ok "Python 3: $(python3 --version 2>/dev/null | awk '{print $2}')" || warn "Python 3 not installed (recommended for tools/isokit.py)"
  command -v pdftotext >/dev/null && ok "Poppler Utilities: pdftotext & pdfimages present." || {
    warn "poppler-utils not installed (optional, improves PDF figure extraction)"
    hint "Install via: sudo apt install poppler-utils"
  }
  command -v fzf >/dev/null && ok "Fuzzy Finder (fzf): interactive file selector active." || {
    warn "fzf not installed (optional, enhances file import experience)"
    hint "Install via: sudo apt install fzf"
  }
  command -v ffmpeg >/dev/null && ok "FFmpeg: video rendering support ready." || {
    warn "ffmpeg not installed (only required for MP4 walkthrough exports)"
  }

  echo
  if (( problems == 0 )); then
    ok "${B}${GRN}All core components are healthy and ready.${R}"
  else
    warn "${B}${YEL}$problems issue(s) detected above. See hints to resolve.${R}"
  fi
  echo
  return $problems
}

usage() {
  sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

# ---------------------------------------------------------------- main --------
main_menu() {
  local first=1
  while :; do
    banner
    if (( first )); then
      first=0
      if ! bin >/dev/null || ! command -v cargo >/dev/null; then
        doctor
        if ! bin >/dev/null && command -v cargo >/dev/null && confirm "Build application binary now?"; then
          build
        fi
        pause
        continue
      elif stale; then
        warn "Application source changed. Recommended: select [8] to update."
      fi
    fi

    menu "Studio Control Dashboard" \
      "Study Subject|Open interactive GPU-accelerated workbench" \
      "Offline Notes|Open self-contained 3D CAD notes in browser" \
      "Inspect Progress|View topic readiness, verification & mastery" \
      "New Subject|Initialize a new curriculum subject workspace" \
      "Import Files|Add syllabus, lecture slides, notes or PDFs" \
      "Ingest Materials|Extract structured text & deterministic citations" \
      "Validate CAD|Audit 3D geometry, pin overlaps & scene schema" \
      "Export Notes|Rebuild offline 3D CAD notes bundle" \
      "Build / Update|Compile the latest native Rust application" \
      "Doctor Check|Inspect system libraries and dependencies"

    case $CHOICE in
      0) do_study ;;
      1) do_notes ;;
      2) do_progress ;;
      3) do_new ;;
      4) do_import ;;
      5) do_ingest ;;
      6) do_validate ;;
      7) do_export ;;
      8) build ;;
      9) doctor ;;
      -1)
        printf "  %sGood luck with your exam preparations!%s\n\n" "$DIM" "$R"
        exit 0
        ;;
    esac
    pause
  done
}

case "${1:-}" in
  "") main_menu ;;
  study) need_app && do_study "${2:-}" ;;
  notes) do_notes "${2:-}" ;;
  doctor|check) doctor ;;
  build) build ;;
  -h|--help|help) usage ;;
  *) bad "Unknown command: $1"; usage; exit 2 ;;
esac
